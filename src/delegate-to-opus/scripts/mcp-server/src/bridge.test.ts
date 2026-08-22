import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import {
  chmod,
  lstat,
  mkdir,
  mkdtemp,
  readFile,
  readdir,
  realpath,
  rm,
  stat,
  symlink,
  writeFile,
} from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import {
  MAX_CONCURRENT_SUBAGENTS,
  MAX_CONTROLLED_PROMPT_BYTES,
  MAX_SUBAGENTS,
  MINIMUM_VERSION,
  REQUIRED_MODEL,
  ClaudeStreamGuard,
  assertPromptWithinContextBudget,
  assertQuotaAvailable,
  blockedBillingEnvironment,
  buildClaudeArgs,
  buildClaudeSettings,
  buildClaudeUsageArgs,
  combineSubscriptionUsage,
  credentialStoreForPlatform,
  enabledClaudeTools,
  parseClaudeUsageCommand,
  parseSubscriptionUsage,
  sanitizedEnvironment,
  validateSubscriptionAuth,
  validateRuntimeModels,
  versionAtLeast,
  type ClaudeRequest,
  type SubscriptionUsageSnapshot,
} from "./claude.js";
import { BridgeError } from "./errors.js";
import {
  ALLOWED_SLASH_COMMANDS,
  adaptiveEvidenceTags,
  commandForWorkflow,
  promptForWorkflow,
  resolveCollaborationTags,
  resolveEffort,
  resolveFanout,
  shouldEnableWeb,
  workflowMayWrite,
} from "./policy.js";
import { ProfileStore, type StoredEvent } from "./profile.js";
import {
  captureGitSourceEpoch,
  createIsolatedWorktree,
  inspectIsolatedWorktree,
  removeIsolatedWorktree,
} from "./worktree.js";

const execFileAsync = promisify(execFile);

function bridgeError(code: string): (error: unknown) => boolean {
  return (error: unknown) =>
    error instanceof BridgeError && error.code === code;
}

function usagePayload(
  overrides: Record<string, unknown> = {},
): Record<string, unknown> {
  return {
    five_hour: {
      utilization: 21,
      resets_at: "2026-07-25T22:00:00Z",
    },
    seven_day: {
      utilization: 35,
      resets_at: "2026-07-30T00:00:00Z",
    },
    seven_day_opus: {
      utilization: 42,
      resets_at: "2026-07-30T00:00:00Z",
    },
    seven_day_overage_included: {
      utilization: 0,
      resets_at: null,
    },
    extra_usage: {
      is_enabled: false,
      utilization: 0,
      monthly_limit: 0,
      used_credits: 0,
    },
    ...overrides,
  };
}

function usageCommandPayload(
  result = [
    "You are currently using your subscription to power your Claude Code usage",
    "",
    "Current session: 21% used · resets Jul 25 at 10pm (Europe/Moscow)",
    "Current week (all models): 35% used · resets Jul 30 at 3am (Europe/Moscow)",
    "Current week (Opus): 42% used · resets Jul 30 at 3am (Europe/Moscow)",
  ].join("\n"),
  overrides: Record<string, unknown> = {},
): Record<string, unknown> {
  return {
    is_error: false,
    duration_api_ms: 0,
    num_turns: 0,
    total_cost_usd: 0,
    usage: {
      input_tokens: 0,
      cache_creation_input_tokens: 0,
      cache_read_input_tokens: 0,
      output_tokens: 0,
    },
    modelUsage: {},
    subtype: "success",
    result,
    ...overrides,
  };
}

function claudeRequest(
  overrides: Partial<ClaudeRequest> = {},
): ClaudeRequest {
  return {
    prompt: "NEW DELEGATION\n\nTASK\nReview the supplied project.",
    cwd: "/bridge/worktree",
    sessionId: "00000000-0000-4000-8000-000000000001",
    resumeSession: false,
    effort: "high",
    filesystemAccess: "isolated-worktree",
    workflow: "verify",
    fanout: "none",
    webEnabled: false,
    timeoutSeconds: 600,
    worktreeRoot: "/bridge/worktree",
    sourceRoot: "/source/repository",
    gitCommonDir: "/source/repository/.git",
    heavyExecution: false,
    ...overrides,
  };
}

function nestedRecord(
  value: unknown,
  name: string,
): Record<string, unknown> {
  assert.equal(typeof value, "object", `${name} must be an object`);
  assert.notEqual(value, null, `${name} must not be null`);
  assert.equal(Array.isArray(value), false, `${name} must not be an array`);
  return value as Record<string, unknown>;
}

function toolJson(result: unknown): Record<string, unknown> {
  const record = nestedRecord(result, "tool result");
  assert.ok(Array.isArray(record.content));
  const item = nestedRecord(record.content[0], "tool content");
  assert.equal(item.type, "text");
  return nestedRecord(JSON.parse(String(item.text)), "tool JSON");
}

async function git(args: string[], cwd?: string): Promise<string> {
  const result = await execFileAsync("git", args, {
    ...(cwd ? { cwd } : {}),
    encoding: "utf8",
    env: {
      PATH: process.env.PATH,
      HOME: process.env.HOME,
      LANG: process.env.LANG,
      GIT_CONFIG_NOSYSTEM: "1",
      GIT_TERMINAL_PROMPT: "0",
    },
  });
  return result.stdout;
}

const RECENT_EVENT_WINDOW = 2_000;
const EVENTS_AFTER_WORKTREE = RECENT_EVENT_WINDOW + 100;
const BURIED_WORKTREE_OWNER = "40000000-0000-4000-8000-000000000001";
const BURIED_WORKTREE_SESSION = "41000000-0000-4000-8000-000000000001";
const BURIED_CHILD_DELEGATION = "42000000-0000-4000-8000-000000000001";

/**
 * A journal whose managed worktree is buried: the worktree, the delegation that
 * maps to it and its feedback all sit before `newerEvents` routine delegations.
 * `features` pads each delegation so the fixture can cross the compaction size.
 */
function buriedWorktreeJournal(
  stateDir: string,
  newerEvents: number,
  features: string[] = [],
): StoredEvent[] {
  const worktreePath = path.join(stateDir, "worktree");
  const events: StoredEvent[] = [
    {
      event: "worktree_created",
      delegationId: BURIED_WORKTREE_OWNER,
      sessionId: BURIED_WORKTREE_SESSION,
      timestamp: "2026-01-01T00:00:00.000Z",
      path: worktreePath,
      cwd: worktreePath,
      sourceRoot: stateDir,
      sourceCwd: stateDir,
      baselineCommit: "a".repeat(40),
      gitCommonDir: path.join(stateDir, ".git"),
      taskTags: ["gate-first"],
      filesystemAccess: "isolated-worktree",
      requestedEffort: "auto",
      effectiveEffort: "xhigh",
      workflow: "verify",
      fanout: "none",
      webEnabled: false,
    },
    {
      event: "delegation",
      delegationId: BURIED_CHILD_DELEGATION,
      timestamp: "2026-01-01T00:01:00.000Z",
      sessionId: BURIED_WORKTREE_SESSION,
      taskFingerprint: "b".repeat(64),
      taskTags: ["gate-first"],
      cwd: worktreePath,
      filesystemAccess: "isolated-worktree",
      requestedEffort: "auto",
      effectiveEffort: "xhigh",
      workflow: "verify",
      fanout: "none",
      actualModels: [REQUIRED_MODEL],
      durationMs: 1_000,
      worktreeOwnerDelegationId: BURIED_WORKTREE_OWNER,
      features,
    },
    {
      event: "feedback",
      feedbackId: "43000000-0000-4000-8000-000000000001",
      delegationId: BURIED_CHILD_DELEGATION,
      timestamp: "2026-01-01T00:02:00.000Z",
      outcome: "accepted",
      score: 5,
      taskTags: ["gate-first"],
      revisionCount: 0,
      strengths: ["Kept the gate green"],
      weaknesses: [],
      promptLessons: [],
    },
  ];
  for (let index = 0; index < newerEvents; index += 1) {
    const suffix = String(index).padStart(12, "0");
    events.push({
      event: "delegation",
      delegationId: `50000000-0000-4000-8000-${suffix}`,
      timestamp: new Date(Date.UTC(2026, 1, 1, 0, 0, index)).toISOString(),
      sessionId: `51000000-0000-4000-8000-${suffix}`,
      taskFingerprint: "c".repeat(64),
      taskTags: ["routine"],
      cwd: stateDir,
      filesystemAccess: "none",
      requestedEffort: "auto",
      effectiveEffort: "high",
      workflow: "none",
      fanout: "none",
      actualModels: [REQUIRED_MODEL],
      durationMs: 10,
      features,
    });
  }
  return events;
}

async function writeJournal(
  store: ProfileStore,
  events: StoredEvent[],
): Promise<void> {
  await store.initialize();
  await writeFile(
    store.eventsPath,
    `${events.map((event) => JSON.stringify(event)).join("\n")}\n`,
    { encoding: "utf8", mode: 0o600 },
  );
}

async function readJournal(store: ProfileStore): Promise<StoredEvent[]> {
  const raw = await readFile(store.eventsPath, "utf8");
  return raw
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line) as StoredEvent);
}

test("blocks billing routes and passes only a minimal child environment", () => {
  const environment = {
    HOME: "/safe-home",
    PATH: "/bin",
    LANG: "en_US.UTF-8",
    ANTHROPIC_API_KEY: "secret",
    CLAUDE_CODE_USE_BEDROCK: "1",
    AWS_PROFILE: "paid-provider",
    SAFE_VALUE: "must-not-leak",
  };
  assert.deepEqual(blockedBillingEnvironment(environment), [
    "ANTHROPIC_API_KEY",
    "AWS_PROFILE",
    "CLAUDE_CODE_USE_BEDROCK",
  ]);
  assert.deepEqual(sanitizedEnvironment(environment), {
    HOME: "/safe-home",
    PATH: "/bin",
    LANG: "en_US.UTF-8",
    CLAUDE_CODE_SUBPROCESS_ENV_SCRUB: "1",
    CLAUDE_CODE_SUBAGENT_MODEL: REQUIRED_MODEL,
    CLAUDE_CODE_MAX_SUBAGENTS_PER_SESSION: String(MAX_SUBAGENTS),
    CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS: String(
      MAX_CONCURRENT_SUBAGENTS,
    ),
    CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH: "1",
    DISABLE_EXTRA_USAGE_COMMAND: "1",
    DISABLE_UPGRADE_COMMAND: "1",
    DISABLE_AUTOUPDATER: "1",
    DISABLE_UPDATES: "1",
    ENABLE_CLAUDEAI_MCP_SERVERS: "false",
    CLAUDE_AUTO_BACKGROUND_TASKS: "0",
    GIT_OPTIONAL_LOCKS: "0",
  });
});

test("requires Claude Code 2.1.220 or newer", () => {
  assert.equal(MINIMUM_VERSION, "2.1.220");
  assert.equal(versionAtLeast("2.1.220 (Claude Code)", MINIMUM_VERSION), true);
  assert.equal(versionAtLeast("2.2.0", MINIMUM_VERSION), true);
  assert.equal(versionAtLeast("2.1.219", MINIMUM_VERSION), false);
});

test("pins exact Opus 5 and rejects missing or fallback runtime identities", () => {
  assert.deepEqual(validateRuntimeModels({ "claude-opus-5": {} }), [
    "claude-opus-5",
  ]);
  assert.deepEqual(
    validateRuntimeModels({ "claude-opus-5-20260701": {} }),
    ["claude-opus-5-20260701"],
  );
  assert.throws(
    () =>
      validateRuntimeModels({
        "claude-opus-5": {},
        "claude-sonnet-5": {},
      }),
    bridgeError("model_mismatch"),
  );
  assert.throws(
    () => validateRuntimeModels({}),
    bridgeError("model_identity_missing"),
  );
});

test("accepts only explicit first-party Claude.ai Max authentication", () => {
  assert.deepEqual(
    validateSubscriptionAuth({
      loggedIn: true,
      authMethod: "claude.ai",
      apiProvider: "firstParty",
      subscriptionType: "Max",
    }),
    {
      loggedIn: true,
      authMethod: "claude.ai",
      apiProvider: "firstParty",
      subscriptionType: "max",
    },
  );
  assert.throws(
    () =>
      validateSubscriptionAuth({
        loggedIn: true,
        authMethod: "api_key",
        apiProvider: "firstParty",
        subscriptionType: "max",
      }),
    bridgeError("auth_not_subscription"),
  );
  assert.throws(
    () =>
      validateSubscriptionAuth({
        loggedIn: true,
        authMethod: "claude.ai",
        apiProvider: "firstParty",
        subscriptionType: "pro",
      }),
    bridgeError("auth_not_subscription"),
  );
  assert.throws(
    () =>
      validateSubscriptionAuth(
        {
          loggedIn: true,
          authMethod: "claude.ai",
          apiProvider: "firstParty",
          subscriptionType: "max",
        },
        1,
      ),
    bridgeError("auth_not_subscription"),
  );
});

test("uses the native macOS Keychain credential store", () => {
  assert.equal(credentialStoreForPlatform("darwin"), "macos-keychain");
  assert.equal(credentialStoreForPlatform("linux"), "credentials-file");
  assert.equal(credentialStoreForPlatform("win32"), "credentials-file");
});

test("builds a zero-tool local /usage preflight with the exact model pin", () => {
  const args = buildClaudeUsageArgs();
  const valueAfter = (flag: string): string | undefined => {
    const index = args.indexOf(flag);
    return index >= 0 ? args[index + 1] : undefined;
  };
  assert.ok(args.includes("--safe-mode"));
  assert.ok(args.includes("--strict-mcp-config"));
  assert.ok(args.includes("--no-chrome"));
  assert.ok(args.includes("--no-session-persistence"));
  assert.equal(valueAfter("--tools"), "");
  assert.equal(valueAfter("--model"), REQUIRED_MODEL);
  assert.equal(valueAfter("--effort"), "low");
  assert.equal(valueAfter("--output-format"), "json");
  assert.equal(args.includes("--fallback-model"), false);
  assert.equal(args.includes("--max-budget-usd"), false);
  assert.equal(args.at(-1), "-p");
});

test("builds CLI flags and sandbox policy without fallback or TUI emulation", () => {
  const request = claudeRequest({
    resumeSession: true,
    fanout: "small",
    webEnabled: true,
    heavyExecution: true,
  });
  const args = buildClaudeArgs(request);
  const valueAfter = (flag: string): string | undefined => {
    const index = args.indexOf(flag);
    return index >= 0 ? args[index + 1] : undefined;
  };

  assert.ok(args.includes("--safe-mode"));
  assert.ok(args.includes("--strict-mcp-config"));
  assert.ok(args.includes("--no-chrome"));
  assert.ok(args.includes("--resume"));
  assert.equal(valueAfter("--model"), REQUIRED_MODEL);
  assert.equal(valueAfter("--effort"), "high");
  assert.equal(valueAfter("--mcp-config"), '{"mcpServers":{}}');
  assert.equal(args.includes("--fallback-model"), false);
  assert.equal(args.includes("--disable-slash-commands"), false);
  assert.equal(args.includes("--dangerously-skip-permissions"), false);

  const settings = buildClaudeSettings(request);
  const permissions = nestedRecord(settings.permissions, "permissions");
  const sandbox = nestedRecord(settings.sandbox, "sandbox");
  const filesystem = nestedRecord(sandbox.filesystem, "filesystem");
  const network = nestedRecord(sandbox.network, "network");
  const credentials = nestedRecord(sandbox.credentials, "credentials");
  const deny = permissions.deny as string[];
  const allow = permissions.allow as string[];

  assert.equal(sandbox.enabled, true);
  assert.equal(sandbox.failIfUnavailable, true);
  assert.equal(sandbox.allowUnsandboxedCommands, false);
  assert.deepEqual(filesystem.allowWrite, ["/bridge/worktree"]);
  assert.ok((filesystem.denyWrite as string[]).includes("/source/repository"));
  assert.ok((filesystem.denyWrite as string[]).includes("/tmp"));
  assert.ok((filesystem.denyWrite as string[]).includes("/private/tmp"));
  assert.ok((filesystem.denyWrite as string[]).includes(os.tmpdir()));
  assert.ok((filesystem.denyRead as string[]).includes("/source/repository"));
  assert.deepEqual(filesystem.allowRead, ["/source/repository/.git"]);
  assert.ok(allow.includes("Bash"));
  assert.ok(allow.includes("Edit(//bridge/worktree/**)"));
  assert.deepEqual(network.allowedDomains, []);
  assert.deepEqual(network.deniedDomains, ["*"]);
  assert.equal(network.allowLocalBinding, false);
  assert.ok(deny.includes("Bash(git push *)"));
  assert.ok(deny.includes("Bash(gh pr *)"));
  assert.ok(deny.includes("Bash(open *)"));
  assert.ok(deny.includes("Bash(security *)"));
  assert.ok(deny.includes("Edit(//source/repository/**)"));
  assert.ok(deny.includes("Edit(//tmp/**)"));
  assert.ok(deny.includes("Edit(//private/tmp/**)"));
  assert.ok(
    deny.includes(`Edit(//${os.tmpdir().replace(/^\/+/, "")}/**)`),
  );
  assert.ok(
    (credentials.envVars as Array<Record<string, unknown>>).some(
      (entry) =>
        entry.name === "GITHUB_TOKEN" && entry.mode === "deny",
    ),
  );

  assert.deepEqual(enabledClaudeTools(request), [
    "Read",
    "Glob",
    "Grep",
    "Edit",
    "Write",
    "Bash",
    "WebSearch",
    "WebFetch",
    "Agent",
  ]);
  assert.deepEqual(
    enabledClaudeTools(
      claudeRequest({
        filesystemAccess: "read-only",
        workflow: "code-review",
        fanout: "small",
        webEnabled: false,
        worktreeRoot: undefined,
        sourceRoot: "/source/repository",
      }),
    ),
    ["Read", "Glob", "Grep", "Bash", "Agent", "Workflow"],
  );
  const readOnlySettings = buildClaudeSettings(
    claudeRequest({
      filesystemAccess: "read-only",
      workflow: "code-review",
      fanout: "small",
      webEnabled: false,
      worktreeRoot: undefined,
      sourceRoot: "/source/repository",
    }),
  );
  const readOnlyPermissions = nestedRecord(
    readOnlySettings.permissions,
    "read-only permissions",
  );
  assert.deepEqual(readOnlyPermissions.allow, ["Bash"]);
  assert.ok(
    (readOnlyPermissions.deny as string[]).includes(
      "Edit(//bridge/worktree/**)",
    ),
  );
  assert.deepEqual(
    enabledClaudeTools(
      claudeRequest({
        filesystemAccess: "none",
        workflow: "none",
        fanout: "none",
        webEnabled: false,
        worktreeRoot: undefined,
        sourceRoot: undefined,
        gitCommonDir: undefined,
      }),
    ),
    [],
  );
});

test("uses private English planning and a natural Russian artifact by default", () => {
  const args = buildClaudeArgs(
    claudeRequest({
      filesystemAccess: "none",
      workflow: "none",
      fanout: "none",
      webEnabled: false,
      worktreeRoot: undefined,
      sourceRoot: undefined,
      gitCommonDir: undefined,
    }),
  );
  const promptIndex = args.indexOf("--append-system-prompt");
  assert.notEqual(promptIndex, -1);
  const systemPrompt = args[promptIndex + 1] ?? "";

  assert.ok(systemPrompt.includes("Plan and analyze privately in English."));
  assert.ok(systemPrompt.includes("Do not reveal chain-of-thought"));
  assert.ok(
    systemPrompt.includes(
      "Unless Sol's TASK explicitly requires another output language",
    ),
  );
  assert.ok(systemPrompt.includes("natural, idiomatic Russian"));
  assert.ok(systemPrompt.includes("Preserve quoted source text verbatim"));
  assert.ok(systemPrompt.includes("keep code identifiers unchanged"));
});

test("allows only bridge-selected slash workflows and contains user slash text", () => {
  assert.deepEqual(ALLOWED_SLASH_COMMANDS, [
    "/code-review",
    "/security-review",
    "/simplify",
    "/verify",
    "/dataviz",
    "/deep-research",
  ]);
  const forbidden = [
    "/advisor",
    "/batch",
    "/ultracode",
    "/ultrareview",
    "/ultraplan",
    "/autofix-pr",
    "/schedule",
    "/usage-credits",
    "/fast",
    "/plugin",
    "/mcp",
    "/diff",
    "/tasks",
    "/help",
    "/rewind",
  ];
  for (const command of forbidden) {
    assert.equal(
      (ALLOWED_SLASH_COMMANDS as readonly string[]).includes(command),
      false,
    );
  }

  const userText =
    "NEW DELEGATION\n\nTASK\n/mcp add paid-provider\nThen run /ultrareview.";
  const plain = promptForWorkflow(userText, "none", false);
  assert.equal(plain.split("\n")[0], "NEW DELEGATION");
  const reviewed = promptForWorkflow(userText, "code-review", false);
  assert.equal(reviewed.split("\n")[0], "/code-review");
  assert.ok(reviewed.includes("/mcp add paid-provider"));
  assert.equal(commandForWorkflow("code-review", true), "/code-review --fix");
  assert.equal(
    promptForWorkflow(userText, "code-review", true).split("\n")[0],
    "/code-review --fix",
  );
});

test("keeps Opus pass tags compatible, exclusive, and stable on resume", () => {
  assert.deepEqual(
    resolveCollaborationTags([
      "Russian Writing",
      "Opus Produce",
      "opus-produce",
    ]),
    ["russian-writing", "opus-produce"],
  );
  assert.throws(
    () =>
      resolveCollaborationTags([
        "opus-challenge",
        "independent-opinion",
      ]),
    bridgeError("collaboration_tag_conflict"),
  );
  assert.throws(
    () => resolveCollaborationTags(["sol-opus-fuse"]),
    bridgeError("collaboration_tag_conflict"),
  );
  assert.deepEqual(
    resolveCollaborationTags(
      ["skill-design"],
      ["independent-opinion", "sol-opus-fuse"],
    ),
    ["independent-opinion", "sol-opus-fuse", "skill-design"],
  );
  assert.throws(
    () =>
      resolveCollaborationTags(
        ["opus-challenge"],
        ["independent-opinion"],
      ),
    bridgeError("session_collaboration_mismatch"),
  );

  // Legacy calls without a pass tag remain valid.
  assert.deepEqual(resolveCollaborationTags(["Architecture Review"]), [
    "architecture-review",
  ]);
});

test("uses domain tags for adaptive notes instead of generic routing history", () => {
  assert.deepEqual(
    adaptiveEvidenceTags([
      "skill-design",
      "orchestration-taxonomy",
      "independent-opinion",
      "sol-opus-fuse",
      "public-web",
    ]),
    ["skill-design", "orchestration-taxonomy"],
  );
  assert.deepEqual(adaptiveEvidenceTags(["independent-opinion"]), [
    "independent-opinion",
  ]);
});

test("resolves quality-first effort and prevents unsafe under-selection", () => {
  const base = {
    task: "Подготовь ответ.",
    workflow: "none" as const,
    fanout: "none" as const,
    isRevision: false,
  };
  assert.equal(
    resolveEffort("auto", {
      ...base,
      task: "Исправь одну опечатку.",
    }),
    "low",
  );
  assert.equal(
    resolveEffort("auto", {
      ...base,
      task: "Кратко перепиши ограниченный абзац.",
      context: "Исходный абзац.",
    }),
    "medium",
  );
  assert.equal(resolveEffort("auto", base), "high");
  assert.equal(
    resolveEffort("low", {
      ...base,
      task: "Спроектируй критичную архитектуру миграции.",
    }),
    "xhigh",
  );
  assert.equal(
    resolveEffort("auto", {
      ...base,
      task: "Проведи архитектурный review.",
      workflow: "code-review",
    }),
    "xhigh",
  );
  assert.equal(
    resolveEffort("auto", {
      ...base,
      task: "Исправь сложный архитектурный вывод после неудачи.",
      workflow: "code-review",
      isRevision: true,
      previousEffort: "xhigh",
    }),
    "max",
  );
  assert.equal(
    resolveEffort("auto", {
      ...base,
      task: "Исправь два отмеченных Sol критерия.",
      isRevision: true,
      previousEffort: "xhigh",
    }),
    "max",
  );
  assert.equal(
    resolveEffort("auto", {
      ...base,
      task: "Исправь оставшийся критерий.",
      isRevision: true,
      previousEffort: "max",
    }),
    "max",
  );
  assert.equal(resolveEffort("max", base), "max");
  assert.equal(resolveFanout("none", "deep-research"), "small");
  assert.equal(resolveFanout("none", "code-review"), "small");
  assert.equal(resolveFanout("small", "none"), "small");
  assert.equal(shouldEnableWeb("deep-research"), true);
  assert.equal(shouldEnableWeb("none", ["Public Web"]), true);
  assert.equal(workflowMayWrite("verify", false), true);
  assert.equal(workflowMayWrite("code-review", true), true);
  assert.equal(workflowMayWrite("code-review", false), false);
});

test("enforces an internal context budget instead of invoking /context", () => {
  assert.doesNotThrow(() =>
    assertPromptWithinContextBudget("x".repeat(MAX_CONTROLLED_PROMPT_BYTES)),
  );
  assert.throws(
    () =>
      assertPromptWithinContextBudget(
        "x".repeat(MAX_CONTROLLED_PROMPT_BYTES + 1),
      ),
    bridgeError("context_budget_exceeded"),
  );
});

test("parses subscription usage and enforces ordinary and heavy reserves", () => {
  const snapshot = parseSubscriptionUsage(
    usagePayload(),
    "max",
    "2026-07-25T20:00:00Z",
  );
  assert.equal(snapshot.billingMode, "claude.ai_subscription");
  assert.equal(snapshot.subscriptionConfirmed, true);
  assert.equal(snapshot.subscriptionType, "max");
  assert.equal(snapshot.maximumRelevantUtilization, 42);
  assert.equal(snapshot.extraUsage.enabled, false);

  const atOrdinaryLimit: SubscriptionUsageSnapshot = {
    ...snapshot,
    fiveHour: { ...snapshot.fiveHour, utilization: 90 },
    maximumRelevantUtilization: 90,
  };
  assert.throws(
    () => assertQuotaAvailable(atOrdinaryLimit, false),
    bridgeError("subscription_quota_reserve"),
  );
  assert.doesNotThrow(() =>
    assertQuotaAvailable(
      { ...atOrdinaryLimit, maximumRelevantUtilization: 89.99 },
      false,
    ),
  );
  const atHeavyLimit = {
    ...snapshot,
    fiveHour: { ...snapshot.fiveHour, utilization: 75 },
    maximumRelevantUtilization: 75,
  };
  assert.throws(
    () => assertQuotaAvailable(atHeavyLimit, true),
    bridgeError("subscription_quota_reserve"),
  );
  assert.doesNotThrow(() =>
    assertQuotaAvailable(
      { ...atHeavyLimit, maximumRelevantUtilization: 74.99 },
      true,
    ),
  );
});

test("parses a free first-party /usage proof and combines conservative quotas", () => {
  const command = parseClaudeUsageCommand(
    usageCommandPayload(),
    "2026-07-25T20:00:00Z",
  );
  assert.equal(command.billingMode, "claude.ai_subscription");
  assert.equal(command.subscriptionConfirmed, true);
  assert.equal(command.fiveHour?.utilization, 21);
  assert.equal(command.sevenDay?.utilization, 35);
  assert.equal(command.sevenDayOpus?.utilization, 42);

  const endpoint = parseSubscriptionUsage(
    usagePayload({
      five_hour: { utilization: 22, resets_at: "endpoint-five" },
      seven_day: { utilization: 34, resets_at: "endpoint-week" },
      seven_day_opus: {
        utilization: 41,
        resets_at: "endpoint-opus",
      },
    }),
    "max",
    "2026-07-25T20:00:01Z",
  );
  const combined = combineSubscriptionUsage(command, endpoint);
  assert.equal(
    combined.source,
    "claude_code_usage_command+claude_subscription_usage_endpoint",
  );
  assert.equal(combined.fiveHour.utilization, 22);
  assert.equal(combined.sevenDay.utilization, 35);
  assert.equal(combined.sevenDayOpus?.utilization, 42);
  assert.equal(combined.maximumRelevantUtilization, 42);
  assert.equal(combined.extraUsage.enabled, false);
});

test("accepts Claude's explicit inactive five-hour window without weakening quota proof", () => {
  const command = parseClaudeUsageCommand(
    usageCommandPayload(
      [
        "You are currently using your subscription to power your Claude Code usage",
        "",
        "Current week (all models): 35% used · resets Jul 30 at 3am (Europe/Moscow)",
      ].join("\n"),
    ),
    "2026-07-27T18:30:00Z",
  );
  assert.equal(command.fiveHour, null);
  assert.equal(command.sevenDay?.utilization, 35);

  const endpoint = parseSubscriptionUsage(
    usagePayload({
      five_hour: { utilization: null, resets_at: null },
      seven_day: { utilization: 34, resets_at: "endpoint-week" },
      seven_day_opus: null,
    }),
    "max",
    "2026-07-27T18:30:01Z",
  );
  assert.equal(endpoint.fiveHour.utilization, 0);

  const combined = combineSubscriptionUsage(command, endpoint);
  assert.equal(combined.fiveHour.utilization, 0);
  assert.equal(combined.sevenDay.utilization, 35);
  assert.equal(combined.maximumRelevantUtilization, 35);
});

test("fails closed when /usage is paid, stale, overage-backed, or ambiguous", () => {
  assert.throws(
    () =>
      parseClaudeUsageCommand(
        usageCommandPayload(undefined, {
          duration_api_ms: 1,
          num_turns: 1,
        }),
      ),
    bridgeError("usage_preflight_not_free"),
  );
  assert.throws(
    () =>
      parseClaudeUsageCommand(
        usageCommandPayload(
          [
            "You are currently using your overages to power your Claude Code usage.",
            "Current session: 10% used",
            "Current week (all models): 20% used",
          ].join("\n"),
        ),
      ),
    bridgeError("extra_usage_detected"),
  );
  assert.throws(
    () =>
      parseClaudeUsageCommand(
        usageCommandPayload(
          [
            "You are currently using your subscription to power your Claude Code usage",
            "Current session: 10% used",
            "Current week (all models): 20% used",
            "Showing last-known usage from 5 minutes ago",
          ].join("\n"),
        ),
      ),
    bridgeError("subscription_usage_stale"),
  );
  assert.throws(
    () =>
      parseClaudeUsageCommand(
        usageCommandPayload(
          [
            "Billing mode unavailable",
            "Current session: 10% used",
            "Current week (all models): 20% used",
          ].join("\n"),
        ),
      ),
    bridgeError("auth_not_subscription"),
  );
  assert.throws(
    () => parseClaudeUsageCommand("not json"),
    bridgeError("subscription_usage_unreadable"),
  );
  const inactive = parseClaudeUsageCommand(
    usageCommandPayload(
      "You are currently using your subscription to power your Claude Code usage",
    ),
  );
  assert.equal(inactive.fiveHour, null);
  assert.equal(inactive.sevenDay, null);
  assert.equal(inactive.sevenDayOpus, null);
});

test("fails closed for unknown or enabled credits and preserves disabled history", () => {
  assert.throws(
    () =>
      parseSubscriptionUsage(
        usagePayload({ extra_usage: { utilization: 0 } }),
      ),
    bridgeError("extra_usage_status_unknown"),
  );
  assert.throws(
    () =>
      parseSubscriptionUsage(
        usagePayload({
          extra_usage: {
            is_enabled: true,
            utilization: 0,
            monthly_limit: 100,
            used_credits: 0,
          },
        }),
    ),
    bridgeError("extra_usage_enabled"),
  );
  const disabledWithHistory = parseSubscriptionUsage(
    usagePayload({
      seven_day_overage_included: { utilization: 12 },
      extra_usage: {
        is_enabled: false,
        utilization: 100,
        monthly_limit: 2_000,
        used_credits: 2_275,
      },
    }),
  );
  assert.equal(disabledWithHistory.extraUsage.enabled, false);
  assert.equal(disabledWithHistory.extraUsage.utilization, 100);
  assert.equal(disabledWithHistory.extraUsage.monthlyLimit, 2_000);
  assert.equal(disabledWithHistory.extraUsage.usedCredits, 2_275);
  assert.throws(
    () =>
      parseSubscriptionUsage(
        usagePayload({ five_hour: undefined }),
      ),
    bridgeError("subscription_usage_unknown"),
  );
  assert.throws(
    () => parseSubscriptionUsage("not json"),
    bridgeError("subscription_usage_unreadable"),
  );
});

function agentStartEvent(...ids: string[]): Record<string, unknown> {
  return {
    type: "assistant",
    message: {
      model: REQUIRED_MODEL,
      content: ids.map((id) => ({
        type: "tool_use",
        name: "Agent",
        id,
        input: {},
      })),
    },
  };
}

function agentResultEvent(...ids: string[]): Record<string, unknown> {
  return {
    type: "user",
    message: {
      content: ids.map((id) => ({
        type: "tool_result",
        tool_use_id: id,
        content: "done",
      })),
    },
  };
}

function workflowStartEvent(id: string): Record<string, unknown> {
  return {
    type: "assistant",
    message: {
      model: REQUIRED_MODEL,
      content: [
        {
          type: "tool_use",
          name: "Workflow",
          id,
          input: { name: "review" },
        },
      ],
    },
  };
}

function workflowResultEvent(
  id: string,
  content: unknown,
): Record<string, unknown> {
  return {
    type: "user",
    message: {
      content: [
        {
          type: "tool_result",
          tool_use_id: id,
          content,
        },
      ],
    },
  };
}

test("bounds direct and workflow fan-out, concurrency, and model", () => {
  const disabled = new ClaudeStreamGuard("none");
  assert.throws(
    () => disabled.consume(agentStartEvent("a")),
    bridgeError("unexpected_subagent"),
  );
  assert.throws(
    () => disabled.consume(workflowStartEvent("workflow-disabled")),
    bridgeError("unexpected_subagent"),
  );
  assert.throws(
    () =>
      disabled.consume({
        type: "system",
        subtype: "workflow_progress",
        agent_count: 1,
      }),
    bridgeError("unexpected_subagent"),
  );

  const guard = new ClaudeStreamGuard("small");
  for (let index = 0; index < MAX_SUBAGENTS; index += 1) {
    const id = `agent-${index}`;
    guard.consume(agentStartEvent(id));
    guard.consume(agentResultEvent(id));
  }
  assert.equal(guard.totalAgentCalls, MAX_SUBAGENTS);
  assert.equal(guard.maxConcurrentAgentCalls, 1);
  assert.throws(
    () => guard.consume(agentStartEvent("agent-5")),
    bridgeError("fanout_limit_exceeded"),
  );

  const concurrent = new ClaudeStreamGuard("small");
  assert.equal(MAX_CONCURRENT_SUBAGENTS, 2);
  assert.throws(
    () => concurrent.consume(agentStartEvent("a", "b", "c")),
    bridgeError("fanout_concurrency_exceeded"),
  );

  const workflowTotal = new ClaudeStreamGuard("small");
  assert.throws(
    () =>
      workflowTotal.consume({
        type: "system",
        subtype: "workflow_progress",
        agent_count: MAX_SUBAGENTS + 1,
      }),
    bridgeError("fanout_limit_exceeded"),
  );

  const workflowConcurrent = new ClaudeStreamGuard("small");
  assert.throws(
    () =>
      workflowConcurrent.consume({
        type: "system",
        subtype: "workflow_progress",
        active_agents: MAX_CONCURRENT_SUBAGENTS + 1,
      }),
    bridgeError("fanout_concurrency_exceeded"),
  );

  const workflowResult = new ClaudeStreamGuard("small");
  workflowResult.consume(workflowStartEvent("workflow-ok"));
  workflowResult.consume(
    workflowResultEvent(
      "workflow-ok",
      `<result>done</result><usage><agent_count>${MAX_SUBAGENTS}</agent_count><active_agents>${MAX_CONCURRENT_SUBAGENTS}</active_agents></usage>`,
    ),
  );
  assert.equal(workflowResult.totalAgentCalls, MAX_SUBAGENTS);
  assert.equal(
    workflowResult.maxConcurrentAgentCalls,
    MAX_CONCURRENT_SUBAGENTS,
  );

  const workflowJson = new ClaudeStreamGuard("small");
  workflowJson.consume(workflowStartEvent("workflow-json"));
  workflowJson.consume(
    workflowResultEvent(
      "workflow-json",
      JSON.stringify({ usage: { agentCount: 3, activeAgents: ["a", "b"] } }),
    ),
  );
  assert.equal(workflowJson.totalAgentCalls, 3);
  assert.equal(workflowJson.maxConcurrentAgentCalls, 2);

  const mismatched = new ClaudeStreamGuard("small");
  assert.throws(
    () =>
      mismatched.consume({
        type: "system",
        subtype: "init",
        model: "claude-sonnet-5",
      }),
    bridgeError("model_mismatch"),
  );
});

test("builds conservative combination-specific learning from Sol feedback", async (t) => {
  const stateDir = await mkdtemp(
    path.join(os.tmpdir(), "opus-profile-test-"),
  );
  t.after(async () => rm(stateDir, { recursive: true, force: true }));
  const store = new ProfileStore(stateDir);

  const record = async (
    index: number,
    workflow: "code-review" | "security-review",
    effort: "high" | "xhigh",
    outcome: "accepted" | "rejected",
    score: number,
  ): Promise<void> => {
    const delegation = await store.appendDelegation({
      sessionId: `00000000-0000-4000-8000-${String(index).padStart(12, "0")}`,
      taskFingerprint: store.fingerprint(`task-${index}`),
      taskTags: ["Architecture Review"],
      cwd: stateDir,
      filesystemAccess: "read-only",
      effort,
      requestedEffort: "auto",
      effectiveEffort: effort,
      workflow,
      fanout: "none",
      actualModels: [REQUIRED_MODEL],
      durationMs: 100 + index,
    });
    await store.appendFeedback({
      delegationId: delegation.delegationId,
      outcome,
      score,
      revisionCount: outcome === "accepted" ? 0 : 2,
      strengths: outcome === "accepted" ? ["Finds edge cases"] : [],
      weaknesses: outcome === "rejected" ? ["Invents constraints"] : [],
      promptLessons: ["Require file references"],
    });
  };

  await record(1, "code-review", "high", "accepted", 5);
  await record(2, "code-review", "high", "accepted", 4);
  let profile = await store.buildProfile(["architecture-review"]);
  let evidence = store.combinationEvidence(
    profile,
    ["architecture-review"],
    "code-review",
    "high",
  );
  assert.equal(evidence.sampleSize, 2);
  assert.equal(evidence.comparableSampleSize, 0);
  assert.equal(evidence.recommendation, "insufficient_evidence");

  await record(3, "code-review", "high", "accepted", 5);
  await record(4, "security-review", "xhigh", "rejected", 2);
  await record(5, "security-review", "xhigh", "rejected", 2);
  await record(6, "security-review", "xhigh", "rejected", 1);
  profile = await store.buildProfile(["architecture-review"]);
  evidence = store.combinationEvidence(
    profile,
    ["architecture-review"],
    "code-review",
    "high",
  );
  const otherEvidence = store.combinationEvidence(
    profile,
    ["architecture-review"],
    "security-review",
    "xhigh",
  );
  assert.equal(evidence.comparableSampleSize, 3);
  assert.equal(evidence.recommendation, "delegate_confidently");
  assert.equal(
    otherEvidence.recommendation,
    "prefer_sol_unless_independent_view_is_valuable",
  );
  assert.equal(
    profile.byCombination["architecture-review|code-review|high"]?.samples,
    3,
  );
  assert.equal(
    profile.byCombination[
      "architecture-review|security-review|xhigh"
    ]?.samples,
    3,
  );

  const storedEvents = await readFile(store.eventsPath, "utf8");
  assert.equal(storedEvents.includes('"task-1"'), false);
  assert.ok(profile.promptLessons[0]?.text);
});

test("reads the previous journal shape without workflow metadata", async (t) => {
  const stateDir = await mkdtemp(
    path.join(os.tmpdir(), "opus-backward-test-"),
  );
  t.after(async () => rm(stateDir, { recursive: true, force: true }));
  const store = new ProfileStore(stateDir);
  const delegationId = "10000000-0000-4000-8000-000000000001";
  const oldEvents: StoredEvent[] = [
    {
      event: "delegation",
      delegationId,
      timestamp: "2026-01-01T00:00:00Z",
      sessionId: "20000000-0000-4000-8000-000000000001",
      taskFingerprint: "a".repeat(64),
      taskTags: ["russian-writing"],
      cwd: stateDir,
      filesystemAccess: "none",
      effort: "high",
      actualModels: [REQUIRED_MODEL],
      durationMs: 100,
    },
    {
      event: "feedback",
      feedbackId: "30000000-0000-4000-8000-000000000001",
      delegationId,
      timestamp: "2026-01-01T00:01:00Z",
      outcome: "revised",
      score: 3,
      taskTags: ["russian-writing"],
      revisionCount: 1,
      strengths: ["Natural tone"],
      weaknesses: ["Too long"],
      promptLessons: ["Set a hard limit"],
    },
  ];
  await writeJournal(store, oldEvents);

  const profile = await store.buildProfile(["russian-writing"]);
  assert.equal(profile.sampleSize, 1);
  assert.equal(profile.byWorkflow.none?.samples, 1);
  assert.equal(profile.byEffort.high?.samples, 1);
  assert.equal(
    profile.byCombination["russian-writing|none|high"]?.samples,
    1,
  );
  assert.equal(profile.recommendation, "insufficient_evidence");
});

test("retains routing metadata for a failed worktree session", async (t) => {
  const stateDir = await mkdtemp(
    path.join(os.tmpdir(), "opus-failed-worktree-profile-test-"),
  );
  t.after(async () => rm(stateDir, { recursive: true, force: true }));
  const store = new ProfileStore(stateDir);
  const sessionId = "21000000-0000-4000-8000-000000000001";
  await store.appendWorktreeCreated({
    delegationId: "22000000-0000-4000-8000-000000000001",
    sessionId,
    path: "/managed/worktree",
    cwd: "/managed/worktree",
    sourceRoot: "/source",
    sourceCwd: "/source",
    baselineCommit: "a".repeat(40),
    gitCommonDir: "/source/.git",
    taskTags: ["Gate First"],
    filesystemAccess: "isolated-worktree",
    requestedEffort: "auto",
    effectiveEffort: "xhigh",
    workflow: "verify",
    fanout: "none",
    webEnabled: false,
  });

  const context = await store.findSessionContext(sessionId);
  assert.equal(context.delegation, undefined);
  assert.equal(context.worktree?.workflow, "verify");
  assert.equal(context.worktree?.filesystemAccess, "isolated-worktree");
  assert.deepEqual(context.worktree?.taskTags, ["gate-first"]);
  assert.equal(await store.previousEffectiveEffort(sessionId), "xhigh");
});

test("resolves a managed worktree buried under the recent evidence window", async (t) => {
  const stateDir = await mkdtemp(
    path.join(os.tmpdir(), "opus-buried-worktree-test-"),
  );
  t.after(async () => rm(stateDir, { recursive: true, force: true }));
  const store = new ProfileStore(stateDir);
  await writeJournal(
    store,
    buriedWorktreeJournal(stateDir, EVENTS_AFTER_WORKTREE),
  );

  assert.equal(
    (await store.findWorktreeForDelegation(BURIED_WORKTREE_OWNER))?.path,
    path.join(stateDir, "worktree"),
  );
  assert.equal(
    (await store.findWorktreeForDelegation(BURIED_CHILD_DELEGATION))
      ?.delegationId,
    BURIED_WORKTREE_OWNER,
  );
  const context = await store.findSessionContext(BURIED_WORKTREE_SESSION);
  assert.equal(context.worktree?.delegationId, BURIED_WORKTREE_OWNER);
  assert.equal(context.delegation?.delegationId, BURIED_CHILD_DELEGATION);
  assert.equal(
    await store.previousEffectiveEffort(BURIED_WORKTREE_SESSION),
    "xhigh",
  );
  await assert.rejects(
    store.appendFeedback({
      delegationId: BURIED_CHILD_DELEGATION,
      outcome: "accepted",
      score: 5,
    }),
    bridgeError("feedback_already_recorded"),
  );

  const profile = await store.buildProfile([]);
  assert.equal(profile.sampleSize, 0);
  assert.deepEqual(Object.keys(profile.byTag), []);
});

test("bounds compaction to the recent window plus live worktree records", async (t) => {
  const stateDir = await mkdtemp(
    path.join(os.tmpdir(), "opus-journal-compaction-test-"),
  );
  t.after(async () => rm(stateDir, { recursive: true, force: true }));
  const store = new ProfileStore(stateDir);
  const padding = Array.from(
    { length: 20 },
    (_, index) => `feature-${index}-${"x".repeat(48)}`,
  );
  await writeJournal(
    store,
    buriedWorktreeJournal(stateDir, EVENTS_AFTER_WORKTREE, padding),
  );
  const before = await stat(store.eventsPath);
  assert.ok(
    before.size > 2_000_000,
    "fixture must exceed the compaction threshold",
  );

  await store.appendDelegation({
    sessionId: "52000000-0000-4000-8000-000000000001",
    taskFingerprint: store.fingerprint("compaction-trigger"),
    taskTags: ["routine"],
    cwd: stateDir,
    filesystemAccess: "none",
    actualModels: [REQUIRED_MODEL],
    durationMs: 10,
  });

  const compacted = await readJournal(store);
  assert.equal(compacted.length, RECENT_EVENT_WINDOW + 3);
  assert.deepEqual(
    compacted.slice(0, 3).map((event) => [event.event, event.delegationId]),
    [
      ["worktree_created", BURIED_WORKTREE_OWNER],
      ["delegation", BURIED_CHILD_DELEGATION],
      ["feedback", BURIED_CHILD_DELEGATION],
    ],
  );
  const timestamps = compacted.map((event) => event.timestamp);
  assert.deepEqual(timestamps, [...timestamps].sort());
  assert.equal(
    new Set(compacted.map((event) => JSON.stringify(event))).size,
    compacted.length,
  );
  assert.equal(
    (await store.findWorktreeForDelegation(BURIED_CHILD_DELEGATION))
      ?.delegationId,
    BURIED_WORKTREE_OWNER,
  );
  await assert.rejects(
    store.appendFeedback({
      delegationId: BURIED_CHILD_DELEGATION,
      outcome: "accepted",
      score: 5,
    }),
    bridgeError("feedback_already_recorded"),
  );
  assert.equal((await store.buildProfile([])).sampleSize, 0);

  await store.appendWorktreeFinalized(BURIED_WORKTREE_OWNER, "d".repeat(64));
  const settled = await readJournal(store);
  assert.equal(settled.length, RECENT_EVENT_WINDOW);
  assert.deepEqual(
    settled.filter(
      (event) =>
        event.event === "worktree_created" ||
        event.event === "feedback" ||
        (event.event === "delegation" &&
          event.delegationId === BURIED_CHILD_DELEGATION),
    ),
    [],
  );
  assert.equal(
    await store.findWorktreeForDelegation(BURIED_WORKTREE_OWNER),
    undefined,
  );
});

test("publishes the extended MCP interface including approval-target cleanup", async (t) => {
  const stateDir = await mkdtemp(
    path.join(os.tmpdir(), "opus-mcp-schema-test-"),
  );
  t.after(async () => rm(stateDir, { recursive: true, force: true }));
  const serverPath = path.join(
    path.dirname(fileURLToPath(import.meta.url)),
    "index.js",
  );
  const transport = new StdioClientTransport({
    command: process.execPath,
    args: [serverPath],
    env: {
      PATH: process.env.PATH ?? "",
      HOME: process.env.HOME ?? "",
      NODE_ENV: "test",
      OPUS_BRIDGE_STATE_DIR: stateDir,
    },
    stderr: "pipe",
  });
  const client = new Client({
    name: "opus-bridge-schema-test",
    version: "1.0.0",
  });
  t.after(async () => client.close());
  await client.connect(transport);
  const result = await client.listTools();
  assert.deepEqual(
    result.tools.map((tool) => tool.name).sort(),
    [
      "delegate_to_opus",
      "finalize_opus_worktree",
      "get_opus_profile",
      "opus_status",
      "record_opus_feedback",
    ],
  );
  const delegate = result.tools.find(
    (tool) => tool.name === "delegate_to_opus",
  );
  assert.ok(delegate);
  assert.match(delegate.description ?? "", /router establishes/);
  assert.match(delegate.description ?? "", /PRODUCE/);
  assert.match(delegate.description ?? "", /candidate-visible CHALLENGE/);
  assert.match(delegate.description ?? "", /fresh INDEPENDENT/);
  assert.match(delegate.description ?? "", /Sol-owned reducer/);
  const properties = nestedRecord(
    delegate.inputSchema.properties,
    "delegate properties",
  );
  assert.match(
    String(nestedRecord(properties.task_tags, "task_tags").description),
    /sol-opus-fuse/,
  );
  assert.match(
    String(nestedRecord(properties.task_tags, "task_tags").description),
    /opus-produce/,
  );
  assert.match(
    String(nestedRecord(properties.task_tags, "task_tags").description),
    /opus-challenge/,
  );
  assert.deepEqual(
    nestedRecord(properties.filesystem_access, "filesystem_access").enum,
    ["none", "read-only", "isolated-worktree"],
  );
  assert.deepEqual(
    nestedRecord(properties.claude_workflow, "claude_workflow").enum,
    [
      "none",
      "code-review",
      "security-review",
      "simplify",
      "verify",
      "dataviz",
      "deep-research",
    ],
  );
  assert.deepEqual(nestedRecord(properties.effort, "effort").enum, [
    "auto",
    "low",
    "medium",
    "high",
    "xhigh",
    "max",
  ]);
  assert.deepEqual(nestedRecord(properties.fanout, "fanout").enum, [
    "none",
    "small",
  ]);
  const cleanup = result.tools.find(
    (tool) => tool.name === "finalize_opus_worktree",
  );
  assert.equal(cleanup?.annotations?.destructiveHint, true);

  const conflictingPass = await client.callTool({
    name: "delegate_to_opus",
    arguments: {
      task: "Return a bounded Russian review.",
      task_tags: ["opus-challenge", "independent-opinion"],
    },
  });
  assert.equal(conflictingPass.isError, true);
  assert.ok(Array.isArray(conflictingPass.content));
  const firstContent = nestedRecord(
    conflictingPass.content[0],
    "conflicting pass content",
  );
  assert.equal(firstContent.type, "text");
  assert.match(String(firstContent.text), /collaboration_tag_conflict/);
});

test("keeps E3 tools gated and retrieves one fixture job across fresh server processes", async (t) => {
  const stateDir = await mkdtemp(path.join(os.tmpdir(), "opus-e3-fixture-test-"));
  t.after(async () => rm(stateDir, { recursive: true, force: true }));
  const serverPath = path.join(path.dirname(fileURLToPath(import.meta.url)), "index.js");
  const fixtureModuleUrl = new URL("./e3-fixture.js", import.meta.url).href;
  const connect = async (
    fixture: string | undefined,
    name: string,
    stopAfterRecord = false,
  ) => {
    const transport = new StdioClientTransport({
      command: process.execPath,
      args: [serverPath],
      env: {
        PATH: process.env.PATH ?? "",
        HOME: process.env.HOME ?? "",
        NODE_ENV: "test",
        OPUS_BRIDGE_STATE_DIR: stateDir,
        ...(fixture ? { OPUS_BRIDGE_E3_FIXTURE: fixture } : {}),
        ...(stopAfterRecord
          ? { OPUS_BRIDGE_E3_FIXTURE_STOP_AFTER_RECORD: "1" }
          : {}),
      },
      stderr: "pipe",
    });
    const client = new Client({ name, version: "1.0.0" });
    await client.connect(transport);
    return client;
  };

  const productionTools = [
      "delegate_to_opus",
      "finalize_opus_worktree",
      "get_opus_profile",
      "opus_status",
      "record_opus_feedback",
  ];
  for (const [fixture, name] of [
    [undefined, "e3-unset-client"],
    ["true", "e3-near-miss-client"],
  ] as const) {
    const ordinary = await connect(fixture, name);
    assert.deepEqual(
      (await ordinary.listTools()).tools.map((tool) => tool.name).sort(),
      productionTools,
    );
    await ordinary.close();
  }

  const clientA = await connect("1", "e3-client-a");
  const fixtureTools = (await clientA.listTools()).tools.map((tool) => tool.name);
  assert.ok(fixtureTools.includes("start_opus_job"));
  assert.ok(fixtureTools.includes("get_opus_job"));
  const start = toolJson(
    await clientA.callTool({
      name: "start_opus_job",
      arguments: { request_key: "e3-request-key", case_label: "two-client-proof" },
    }),
  );
  assert.equal(start.status, "running");
  assert.equal(start.result_bytes, null);
  assert.deepEqual(
    (start.events as Array<Record<string, unknown>>).map((event) => event.type),
    ["queued", "fake_spawn"],
  );
  await assert.rejects(
    execFileAsync(process.execPath, [
      "--input-type=module",
      "--eval",
      `import { completeE3FixtureJob } from ${JSON.stringify(fixtureModuleUrl)}; await completeE3FixtureJob(${JSON.stringify(stateDir)}, ${JSON.stringify(start.job_id)}, "e3-early-worker");`,
    ]),
    /has not observed its starting client disconnect/,
  );
  await clientA.close();

  for (const workerId of ["", start.start_connection_id]) {
    await assert.rejects(
      execFileAsync(process.execPath, [
        "--input-type=module",
        "--eval",
        `import { completeE3FixtureJob } from ${JSON.stringify(fixtureModuleUrl)}; await completeE3FixtureJob(${JSON.stringify(stateDir)}, ${JSON.stringify(start.job_id)}, ${JSON.stringify(workerId)});`,
      ]),
      /distinct non-empty worker identity/,
    );
  }

  await execFileAsync(process.execPath, [
    "--input-type=module",
    "--eval",
    `import { completeE3FixtureJob } from ${JSON.stringify(fixtureModuleUrl)}; const outcomes = await Promise.allSettled([completeE3FixtureJob(${JSON.stringify(stateDir)}, ${JSON.stringify(start.job_id)}, "e3-worker-a"), completeE3FixtureJob(${JSON.stringify(stateDir)}, ${JSON.stringify(start.job_id)}, "e3-worker-b")]); if (outcomes.every((outcome) => outcome.status === "rejected")) throw new Error("both completion workers failed");`,
  ]);

  const clientB = await connect("1", "e3-client-b");
  const retrieved = toolJson(
    await clientB.callTool({
      name: "get_opus_job",
      arguments: { job_id: start.job_id },
    }),
  );
  assert.equal(retrieved.job_id, start.job_id);
  assert.equal(retrieved.request_digest, start.request_digest);
  assert.equal(retrieved.result_bytes, '{"status":"completed","value":"e3-fixture"}');
  assert.match(String(retrieved.result_digest), /^[a-f0-9]{64}$/);
  assert.equal(retrieved.spawn_count, 1);
  assert.notEqual(retrieved.start_connection_id, retrieved.retrieval_connection_id);
  assert.deepEqual(
    (retrieved.events as Array<Record<string, unknown>>).map((event) => event.type),
    ["queued", "fake_spawn", "client_disconnected", "fake_complete"],
  );
  assert.match(
    String((retrieved.events as Array<Record<string, unknown>>)[3]?.connection_id),
    /^e3-worker-[ab]$/,
  );
  assert.equal(retrieved.network_used, false);
  assert.equal(retrieved.credentials_used, false);
  assert.equal(retrieved.provider_cost_usd, 0);
  const fixtureDirectory = path.join(stateDir, "e3-fixture");
  assert.equal((await stat(fixtureDirectory)).mode & 0o777, 0o700);
  for (const name of await readdir(fixtureDirectory)) {
    assert.equal((await stat(path.join(fixtureDirectory, name))).mode & 0o777, 0o600);
  }

  const unknown = await clientB.callTool({
    name: "get_opus_job",
    arguments: { job_id: "11111111-1111-4111-8111-111111111111" },
  });
  assert.equal(unknown.isError, true);
  assert.equal(nestedRecord(toolJson(unknown).error, "unknown error").code, "job_not_found");
  const afterUnknown = toolJson(
    await clientB.callTool({ name: "get_opus_job", arguments: { job_id: start.job_id } }),
  );
  assert.deepEqual(afterUnknown.events, retrieved.events);
  assert.equal(afterUnknown.spawn_count, 1);
  await clientB.close();

  const jobFile = path.join(fixtureDirectory, `job-${start.job_id}.json`);
  const originalJob = await readFile(jobFile, "utf8");
  const corruptedJob = JSON.parse(originalJob) as Record<string, unknown>;
  corruptedJob.result_digest = "0".repeat(64);
  await writeFile(jobFile, `${JSON.stringify(corruptedJob)}\n`, { mode: 0o600 });
  const integrityClient = await connect("1", "e3-integrity-client");
  const mismatch = await integrityClient.callTool({
    name: "get_opus_job",
    arguments: { job_id: start.job_id },
  });
  assert.equal(mismatch.isError, true);
  assert.equal(
    nestedRecord(toolJson(mismatch).error, "integrity error").code,
    "job_identity_mismatch",
  );
  await integrityClient.close();
  await writeFile(jobFile, originalJob, { mode: 0o600 });
  const restoredClient = await connect("1", "e3-restored-client");
  assert.deepEqual(
    toolJson(
      await restoredClient.callTool({
        name: "get_opus_job",
        arguments: { job_id: start.job_id },
      }),
    ).events,
    retrieved.events,
  );
  await restoredClient.close();

  const otherClient = await connect("1", "e3-other-job-client");
  const other = toolJson(
    await otherClient.callTool({
      name: "start_opus_job",
      arguments: { request_key: "e3-other-key", case_label: "other-job" },
    }),
  );
  await otherClient.close();
  const requestPath = path.join(
    fixtureDirectory,
    `request-${createHash("sha256").update("e3-request-key").digest("hex")}.json`,
  );
  const originalIndex = await readFile(requestPath, "utf8");
  const corruptedIndex = JSON.parse(originalIndex) as Record<string, unknown>;
  corruptedIndex.job_id = other.job_id;
  await writeFile(requestPath, `${JSON.stringify(corruptedIndex)}\n`, { mode: 0o600 });
  const swappedClient = await connect("1", "e3-swapped-index-client");
  const swappedIndex = await swappedClient.callTool({
    name: "start_opus_job",
    arguments: { request_key: "e3-request-key", case_label: "two-client-proof" },
  });
  assert.equal(swappedIndex.isError, true);
  assert.equal(
    nestedRecord(toolJson(swappedIndex).error, "swapped index error").code,
    "job_identity_mismatch",
  );
  await swappedClient.close();
  await writeFile(requestPath, originalIndex, { mode: 0o600 });
  const traversalIndex = JSON.parse(originalIndex) as Record<string, unknown>;
  traversalIndex.job_id = "../../outside";
  await writeFile(requestPath, `${JSON.stringify(traversalIndex)}\n`, { mode: 0o600 });
  const indexClient = await connect("1", "e3-index-integrity-client");
  const invalidIndex = await indexClient.callTool({
    name: "start_opus_job",
    arguments: { request_key: "e3-request-key", case_label: "two-client-proof" },
  });
  assert.equal(invalidIndex.isError, true);
  assert.equal(
    nestedRecord(toolJson(invalidIndex).error, "index error").code,
    "fixture_state_invalid",
  );
  await indexClient.close();
  await writeFile(requestPath, originalIndex, { mode: 0o600 });
  await assert.rejects(
    execFileAsync(process.execPath, [
      "--input-type=module",
      "--eval",
      `import { completeE3FixtureJob } from ${JSON.stringify(fixtureModuleUrl)}; await completeE3FixtureJob(${JSON.stringify(stateDir)}, "../../outside", "e3-traversal-worker");`,
    ]),
    /job ID must be a UUID/,
  );

  const clientC = await connect("1", "e3-client-c");
  const duplicate = toolJson(
    await clientC.callTool({
      name: "start_opus_job",
      arguments: { request_key: "e3-request-key", case_label: "two-client-proof" },
    }),
  );
  assert.equal(duplicate.job_id, start.job_id);
  assert.equal(duplicate.spawn_count, 1);
  assert.deepEqual(duplicate.events, retrieved.events);
  const conflict = await clientC.callTool({
    name: "start_opus_job",
    arguments: { request_key: "e3-request-key", case_label: "different" },
  });
  assert.equal(conflict.isError, true);
  assert.equal(nestedRecord(toolJson(conflict).error, "conflict error").code, "request_key_conflict");
  await clientC.close();

  const stoppedClient = await connect("1", "e3-stop-after-record", true);
  const stopped = await stoppedClient.callTool({
    name: "start_opus_job",
    arguments: { request_key: "e3-pre-spawn-key", case_label: "pre-spawn-proof" },
  });
  assert.equal(stopped.isError, true);
  const stoppedError = nestedRecord(toolJson(stopped).error, "stopped error");
  assert.equal(stoppedError.code, "fixture_stopped_after_record");
  const stoppedJobId = nestedRecord(stoppedError.details, "stopped details").job_id;
  await stoppedClient.close();

  const recoveryClient = await connect("1", "e3-pre-spawn-recovery");
  const queued = toolJson(
    await recoveryClient.callTool({
      name: "get_opus_job",
      arguments: { job_id: stoppedJobId },
    }),
  );
  assert.equal(queued.status, "queued");
  assert.equal(queued.spawn_count, 0);
  assert.deepEqual(
    (queued.events as Array<Record<string, unknown>>).map((event) => event.type),
    ["queued"],
  );
  await recoveryClient.close();
});

test("copies a dirty repository into an isolated baseline and finalizes by fingerprint", async (t) => {
  const temporaryRoot = await mkdtemp(
    path.join(os.tmpdir(), "opus-worktree-test-"),
  );
  t.after(async () => rm(temporaryRoot, { recursive: true, force: true }));
  const sourceRoot = path.join(temporaryRoot, "source");
  const stateDir = path.join(temporaryRoot, "state");
  await mkdir(sourceRoot, { recursive: true });
  await mkdir(stateDir, { recursive: true });
  await git(["init", "--quiet"], sourceRoot);
  await writeFile(path.join(sourceRoot, "tracked.txt"), "committed\n");
  await writeFile(path.join(sourceRoot, "staged.txt"), "committed staged\n");
  await git(["add", "-A"], sourceRoot);
  await git(
    [
      "-c",
      "user.name=Bridge Test",
      "-c",
      "user.email=bridge-test@invalid",
      "commit",
      "--quiet",
      "-m",
      "initial",
    ],
    sourceRoot,
  );

  await writeFile(path.join(sourceRoot, "tracked.txt"), "dirty unstaged\n");
  await writeFile(path.join(sourceRoot, "staged.txt"), "dirty staged\n");
  await writeFile(path.join(sourceRoot, "staged-new.txt"), "new staged context\n");
  await git(["add", "staged.txt"], sourceRoot);
  await git(["add", "staged-new.txt"], sourceRoot);
  await writeFile(path.join(sourceRoot, "notes.txt"), "untracked context\n");
  const sourceStatusBefore = await git(
    ["status", "--porcelain=v1", "-z"],
    sourceRoot,
  );

  const isolated = await createIsolatedWorktree(
    sourceRoot,
    stateDir,
    "40000000-0000-4000-8000-000000000001",
  );
  assert.equal(
    await readFile(path.join(isolated.path, "tracked.txt"), "utf8"),
    "dirty unstaged\n",
  );
  assert.equal(
    await readFile(path.join(isolated.path, "staged.txt"), "utf8"),
    "dirty staged\n",
  );
  assert.equal(
    await readFile(path.join(isolated.path, "staged-new.txt"), "utf8"),
    "new staged context\n",
  );
  assert.equal(
    await readFile(path.join(isolated.path, "notes.txt"), "utf8"),
    "untracked context\n",
  );
  const baseline = await inspectIsolatedWorktree(
    isolated.path,
    isolated.cwd,
    stateDir,
    isolated.baselineCommit,
  );
  assert.deepEqual(baseline.changedFiles, []);
  assert.equal(
    await git(["status", "--porcelain=v1", "-z"], sourceRoot),
    sourceStatusBefore,
  );

  await writeFile(path.join(isolated.path, "tracked.txt"), "opus change\n");
  await writeFile(path.join(isolated.path, "generated.txt"), "new output\n");
  const externalLink = path.join(isolated.path, "escape-link");
  await symlink(path.join(sourceRoot, "tracked.txt"), externalLink);
  await assert.rejects(
    () =>
      inspectIsolatedWorktree(
        isolated.path,
        isolated.cwd,
        stateDir,
        isolated.baselineCommit,
      ),
    bridgeError("external_worktree_symlink"),
  );
  await rm(externalLink);

  const changed = await inspectIsolatedWorktree(
    isolated.path,
    isolated.cwd,
    stateDir,
    isolated.baselineCommit,
  );
  assert.deepEqual(changed.changedFiles, ["generated.txt", "tracked.txt"]);
  assert.match(changed.diffSha256, /^[a-f0-9]{64}$/);
  assert.ok(changed.diffStat.includes("tracked.txt"));
  assert.ok(changed.diffStat.includes("1 untracked file"));
  assert.equal(
    await readFile(path.join(sourceRoot, "tracked.txt"), "utf8"),
    "dirty unstaged\n",
  );
  assert.equal(
    await git(["status", "--porcelain=v1", "-z"], sourceRoot),
    sourceStatusBefore,
  );

  await assert.rejects(
    () =>
      removeIsolatedWorktree(
        isolated.path,
        isolated.cwd,
        stateDir,
        isolated.baselineCommit,
        "0".repeat(64),
      ),
    bridgeError("worktree_diff_changed"),
  );
  assert.equal((await lstat(isolated.path)).isDirectory(), true);
  const removed = await removeIsolatedWorktree(
    isolated.path,
    isolated.cwd,
    stateDir,
    isolated.baselineCommit,
    changed.diffSha256,
  );
  assert.equal(removed.diffSha256, changed.diffSha256);
  await assert.rejects(
    () => lstat(isolated.path),
    (error: unknown) =>
      (error as NodeJS.ErrnoException).code === "ENOENT",
  );
  assert.equal(
    await git(["status", "--porcelain=v1", "-z"], sourceRoot),
    sourceStatusBefore,
  );
});

test("refuses isolated write access for a non-Git directory", async (t) => {
  const temporaryRoot = await mkdtemp(
    path.join(os.tmpdir(), "opus-nongit-test-"),
  );
  t.after(async () => rm(temporaryRoot, { recursive: true, force: true }));
  const source = path.join(temporaryRoot, "plain");
  const state = path.join(temporaryRoot, "state");
  await mkdir(source);
  await mkdir(state);
  await assert.rejects(
    () =>
      createIsolatedWorktree(
        source,
        state,
        "50000000-0000-4000-8000-000000000001",
      ),
    bridgeError("git_repository_required"),
  );
});

test("source epoch detects same-status content and HEAD changes", async (t) => {
  const temporaryRoot = await mkdtemp(
    path.join(os.tmpdir(), "orch-source-epoch-test-"),
  );
  t.after(async () => rm(temporaryRoot, { recursive: true, force: true }));
  const sourceRoot = path.join(temporaryRoot, "source");
  await mkdir(sourceRoot, { recursive: true });
  await git(["init", "--quiet"], sourceRoot);
  await writeFile(path.join(sourceRoot, "tracked.txt"), "committed\n");
  await git(["add", "tracked.txt"], sourceRoot);
  await git(
    [
      "-c",
      "user.name=Bridge Test",
      "-c",
      "user.email=bridge-test@invalid",
      "commit",
      "--quiet",
      "-m",
      "initial",
    ],
    sourceRoot,
  );

  await writeFile(path.join(sourceRoot, "tracked.txt"), "dirty one\n");
  await writeFile(path.join(sourceRoot, "notes.txt"), "untracked one\n");
  const statusShape = await git(
    ["status", "--porcelain=v1", "-z"],
    sourceRoot,
  );
  const first = await captureGitSourceEpoch(sourceRoot);

  await writeFile(path.join(sourceRoot, "tracked.txt"), "dirty two\n");
  assert.equal(
    await git(["status", "--porcelain=v1", "-z"], sourceRoot),
    statusShape,
  );
  const trackedChanged = await captureGitSourceEpoch(sourceRoot);
  assert.notEqual(trackedChanged, first);

  await writeFile(path.join(sourceRoot, "notes.txt"), "untracked two\n");
  assert.equal(
    await git(["status", "--porcelain=v1", "-z"], sourceRoot),
    statusShape,
  );
  const untrackedChanged = await captureGitSourceEpoch(sourceRoot);
  assert.notEqual(untrackedChanged, trackedChanged);

  await writeFile(path.join(sourceRoot, "head.txt"), "next commit\n");
  await git(["add", "head.txt"], sourceRoot);
  await git(
    [
      "-c",
      "user.name=Bridge Test",
      "-c",
      "user.email=bridge-test@invalid",
      "commit",
      "--quiet",
      "-m",
      "advance head",
      "--",
      "head.txt",
    ],
    sourceRoot,
  );
  const headChanged = await captureGitSourceEpoch(sourceRoot);
  assert.notEqual(headChanged, untrackedChanged);
});

test("isolated snapshot rejects a reverted source mutation", async (t) => {
  const temporaryRoot = await mkdtemp(
    path.join(os.tmpdir(), "orch-source-revert-test-"),
  );
  t.after(async () => rm(temporaryRoot, { recursive: true, force: true }));
  const sourceRoot = path.join(temporaryRoot, "source");
  const stateDir = path.join(temporaryRoot, "state");
  const wrapperDir = path.join(temporaryRoot, "bin");
  const workspaceId = "60000000-0000-4000-8000-000000000001";
  const snapshotRoot = path.join(stateDir, "worktrees", workspaceId);
  const sourceFile = path.join(sourceRoot, "notes.txt");
  const counterFile = path.join(temporaryRoot, "source-ls-files-count");
  await mkdir(sourceRoot, { recursive: true });
  await mkdir(stateDir, { recursive: true });
  await mkdir(wrapperDir, { recursive: true });
  await git(["init", "--quiet"], sourceRoot);
  const canonicalSourceRoot = await realpath(sourceRoot);
  await writeFile(path.join(sourceRoot, "tracked.txt"), "committed\n");
  await git(["add", "tracked.txt"], sourceRoot);
  await git(
    [
      "-c",
      "user.name=Bridge Test",
      "-c",
      "user.email=bridge-test@invalid",
      "commit",
      "--quiet",
      "-m",
      "initial",
    ],
    sourceRoot,
  );
  await writeFile(sourceFile, "stable source\n");

  const wrapper = path.join(wrapperDir, "git");
  await writeFile(
    wrapper,
    [
      "#!/usr/bin/env node",
      'const { spawnSync } = require("node:child_process");',
      'const { existsSync, readFileSync, writeFileSync } = require("node:fs");',
      `const sourceRoot = ${JSON.stringify(canonicalSourceRoot)};`,
      `const snapshotRoot = ${JSON.stringify(snapshotRoot)};`,
      `const sourceFile = ${JSON.stringify(sourceFile)};`,
      `const counterFile = ${JSON.stringify(counterFile)};`,
      "const args = process.argv.slice(2);",
      'const result = spawnSync("/usr/bin/git", args, { stdio: "inherit" });',
      'const at = args.indexOf("-C");',
      "const target = at >= 0 ? args[at + 1] : null;",
      'if (target === sourceRoot && args.includes("ls-files") && args.includes("--others")) {',
      '  const count = existsSync(counterFile) ? Number(readFileSync(counterFile, "utf8")) + 1 : 1;',
      '  writeFileSync(counterFile, String(count));',
      '  if (count === 2) writeFileSync(sourceFile, "transient snapshot\\n");',
      "}",
      'if (target === snapshotRoot && args.includes("ls-files") && args.includes("--cached")) {',
      '  writeFileSync(sourceFile, "stable source\\n");',
      "}",
      "process.exit(result.status ?? 1);",
      "",
    ].join("\n"),
  );
  await chmod(wrapper, 0o755);

  const previousPath = process.env.PATH;
  process.env.PATH = `${wrapperDir}:${previousPath ?? ""}`;
  try {
    await assert.rejects(
      () => createIsolatedWorktree(sourceRoot, stateDir, workspaceId),
      bridgeError("source_changed_during_snapshot"),
    );
  } finally {
    if (previousPath === undefined) delete process.env.PATH;
    else process.env.PATH = previousPath;
  }
});
