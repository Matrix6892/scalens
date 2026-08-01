import { BridgeError } from "./errors.js";

export const EFFORT_LEVELS = ["low", "medium", "high", "xhigh", "max"] as const;
export const EFFORT_INPUTS = ["auto", ...EFFORT_LEVELS] as const;
export const CLAUDE_WORKFLOWS = [
  "none",
  "code-review",
  "security-review",
  "simplify",
  "verify",
  "dataviz",
  "deep-research",
] as const;
export const FANOUT_MODES = ["none", "small"] as const;
export const FILESYSTEM_ACCESS_MODES = [
  "none",
  "read-only",
  "isolated-worktree",
] as const;
export const ALLOWED_SLASH_COMMANDS = [
  "/code-review",
  "/security-review",
  "/simplify",
  "/verify",
  "/dataviz",
  "/deep-research",
] as const;
export const OPUS_PASS_TAGS = [
  "opus-produce",
  "opus-challenge",
  "independent-opinion",
] as const;
export const COLLABORATION_CONTROL_TAGS = [
  ...OPUS_PASS_TAGS,
  "sol-opus-fuse",
] as const;

const ADAPTIVE_EXECUTION_TAGS = new Set([
  "public-web",
  "web-research",
  "external-sources",
  "current-sources",
  "independent-sources",
  "gate-first",
  "isolated-worktree",
]);

export type EffortLevel = (typeof EFFORT_LEVELS)[number];
export type EffortInput = (typeof EFFORT_INPUTS)[number];
export type ClaudeWorkflow = (typeof CLAUDE_WORKFLOWS)[number];
export type FanoutMode = (typeof FANOUT_MODES)[number];
export type FilesystemAccess = (typeof FILESYSTEM_ACCESS_MODES)[number];

function normalizeTaskTag(tag: string): string {
  return tag.trim().toLowerCase().replace(/\s+/g, "-").slice(0, 80);
}

function normalizedTaskTags(tags: string[] = []): string[] {
  return [...new Set(tags.map(normalizeTaskTag).filter(Boolean))].slice(0, 12);
}

function selectedPass(tags: string[]): string | undefined {
  return tags.find((tag) =>
    (OPUS_PASS_TAGS as readonly string[]).includes(tag),
  );
}

/**
 * Keeps collaboration semantics observable without adding a new MCP enum.
 * Old calls with no pass tag remain valid. Contradictory new tags fail fast,
 * and a resumed session cannot silently change its epistemic boundary.
 */
export function resolveCollaborationTags(
  requestedTags: string[] = [],
  previousTags: string[] = [],
): string[] {
  const requested = normalizedTaskTags(requestedTags);
  const previous = normalizedTaskTags(previousTags);
  const requestedPasses = requested.filter((tag) =>
    (OPUS_PASS_TAGS as readonly string[]).includes(tag),
  );
  if (requestedPasses.length > 1) {
    throw new BridgeError(
      "collaboration_tag_conflict",
      "An Opus delegation cannot use multiple pass types at once.",
      "Choose exactly one of opus-produce, opus-challenge, or independent-opinion.",
    );
  }

  const previousPass = selectedPass(previous);
  const requestedPass = selectedPass(requested);
  if (
    previousPass !== undefined &&
    requestedPass !== undefined &&
    previousPass !== requestedPass
  ) {
    throw new BridgeError(
      "session_collaboration_mismatch",
      `A resumed session cannot change its Opus pass from ${previousPass} to ${requestedPass}.`,
      "Resume with the original pass tag or start a fresh session for a different information boundary.",
    );
  }

  const inheritedControlTags = previous.filter((tag) =>
    (COLLABORATION_CONTROL_TAGS as readonly string[]).includes(tag),
  );
  // Put inherited control tags first so a maximum-length corrected domain-tag
  // list cannot truncate the session's epistemic boundary.
  const resolved = normalizedTaskTags([...inheritedControlTags, ...requested]);
  const resolvedPasses = resolved.filter((tag) =>
    (OPUS_PASS_TAGS as readonly string[]).includes(tag),
  );
  if (resolvedPasses.length > 1) {
    throw new BridgeError(
      "session_collaboration_mismatch",
      "A resumed session cannot combine different Opus pass types.",
      "Keep the original pass tag or start a fresh session.",
    );
  }
  if (
    resolved.includes("sol-opus-fuse") &&
    !resolved.includes("independent-opinion")
  ) {
    throw new BridgeError(
      "collaboration_tag_conflict",
      "sol-opus-fuse requires an epistemically independent Opus pass.",
      "Add independent-opinion and withhold Sol's candidate, or remove sol-opus-fuse.",
    );
  }
  return resolved;
}

/**
 * Collaboration and execution tags are useful telemetry but too generic to
 * inject domain-specific strengths and weaknesses into a new brief. Prefer
 * the remaining task tags; fall back to all tags only when none were supplied.
 */
export function adaptiveEvidenceTags(tags: string[] = []): string[] {
  const normalized = normalizedTaskTags(tags);
  const control = new Set<string>(COLLABORATION_CONTROL_TAGS);
  const domain = normalized.filter(
    (tag) => !control.has(tag) && !ADAPTIVE_EXECUTION_TAGS.has(tag),
  );
  return domain.length ? domain : normalized;
}

export interface EffortContext {
  task: string;
  context?: string;
  acceptanceCriteria?: string[];
  taskTags?: string[];
  workflow: ClaudeWorkflow;
  fanout: FanoutMode;
  isRevision: boolean;
  previousEffort?: EffortLevel;
  profileSampleSize?: number;
  profileRecommendation?: string;
}

const MECHANICAL_HINT =
  /(?:\b(?:format|formatting|typo|proofread|extract|extraction|rename|mechanical|whitespace)\b|опечат|формат|извлеч|механическ)/i;
const ROUTINE_HINT =
  /(?:\b(?:short|brief|bounded|rewrite|summary|outline)\b|перепиш|кратк|резюме|структур)/i;
const COMPLEX_HINT =
  /(?:\b(?:architecture|security|critical|high[- ]stakes|migration|root cause|adversarial|design system|complex|long synthesis)\b|архитект|безопасност|критич|миграц|первопричин|сложн|длинн.*синтез)/i;
const PUBLIC_WEB_TAG =
  /^(public-web|web-research|external-sources|current-sources|independent-sources)$/;

function raiseEffort(level: EffortLevel, allowMax: boolean): EffortLevel {
  if (level === "low") return "medium";
  if (level === "medium") return "high";
  if (level === "high") return "xhigh";
  if (level === "xhigh" && allowMax) return "max";
  return level;
}

function effortRank(level: EffortLevel): number {
  return EFFORT_LEVELS.indexOf(level);
}

function higherEffort(
  requested: EffortLevel,
  minimum: EffortLevel,
): EffortLevel {
  return effortRank(requested) >= effortRank(minimum)
    ? requested
    : minimum;
}

export function resolveEffort(
  requested: EffortInput,
  context: EffortContext,
): EffortLevel {
  const combined = [
    context.task,
    context.taskTags?.join(" ") ?? "",
    context.acceptanceCriteria?.join(" ") ?? "",
  ].join("\n");
  const sourceSize = context.context?.length ?? 0;
  const criterionCount = context.acceptanceCriteria?.length ?? 0;

  let selected: EffortLevel = "high";
  const isMechanical =
    MECHANICAL_HINT.test(combined) &&
    context.task.length <= 400 &&
    sourceSize <= 2_000 &&
    criterionCount <= 3 &&
    context.workflow === "none" &&
    context.fanout === "none";
  const isRoutine =
    ROUTINE_HINT.test(combined) &&
    context.task.length <= 2_000 &&
    sourceSize <= 12_000 &&
    criterionCount <= 6 &&
    context.workflow === "none" &&
    context.fanout === "none";

  if (isMechanical) selected = "low";
  else if (isRoutine) selected = "medium";

  const complexWorkflow = new Set<ClaudeWorkflow>([
    "code-review",
    "security-review",
    "simplify",
    "deep-research",
  ]).has(context.workflow);
  if (
    complexWorkflow ||
    context.fanout === "small" ||
    COMPLEX_HINT.test(combined) ||
    sourceSize > 40_000 ||
    context.task.length > 6_000 ||
    criterionCount > 10
  ) {
    selected = "xhigh";
  }

  if (
    context.isRevision &&
    (context.previousEffort === "xhigh" ||
      context.previousEffort === "max")
  ) {
    selected = "max";
  }

  if (requested !== "auto") {
    selected = higherEffort(requested, selected);
  }

  if (
    (context.profileSampleSize ?? 0) >= 3 &&
    context.profileRecommendation ===
      "prefer_sol_unless_independent_view_is_valuable"
  ) {
    selected = raiseEffort(
      selected,
      context.isRevision && context.previousEffort === "xhigh",
    );
  }

  return selected;
}

export function workflowNeedsProject(workflow: ClaudeWorkflow): boolean {
  return new Set<ClaudeWorkflow>([
    "code-review",
    "security-review",
    "simplify",
    "verify",
  ]).has(workflow);
}

export function workflowMayWrite(
  workflow: ClaudeWorkflow,
  applyWorkflowFixes: boolean,
): boolean {
  return (
    workflow === "simplify" ||
    workflow === "verify" ||
    (workflow === "code-review" && applyWorkflowFixes)
  );
}

export function workflowNeedsWeb(workflow: ClaudeWorkflow): boolean {
  return workflow === "deep-research";
}

export function workflowNeedsFanout(workflow: ClaudeWorkflow): boolean {
  return workflow === "code-review" || workflow === "deep-research";
}

export function resolveFanout(
  requested: FanoutMode,
  workflow: ClaudeWorkflow,
): FanoutMode {
  return workflowNeedsFanout(workflow) ? "small" : requested;
}

export function shouldEnableWeb(
  workflow: ClaudeWorkflow,
  taskTags: string[] = [],
): boolean {
  if (workflowNeedsWeb(workflow)) return true;
  return taskTags.some((tag) =>
    PUBLIC_WEB_TAG.test(tag.trim().toLowerCase().replace(/\s+/g, "-")),
  );
}

export function isHeavyExecution(
  workflow: ClaudeWorkflow,
  fanout: FanoutMode,
): boolean {
  return fanout === "small" || workflowNeedsFanout(workflow);
}

export function commandForWorkflow(
  workflow: ClaudeWorkflow,
  applyWorkflowFixes: boolean,
): string | undefined {
  switch (workflow) {
    case "none":
      return undefined;
    case "code-review":
      return `/code-review${applyWorkflowFixes ? " --fix" : ""}`;
    case "security-review":
      return "/security-review";
    case "simplify":
      return "/simplify";
    case "verify":
      return "/verify";
    case "dataviz":
      return "/dataviz";
    case "deep-research":
      return "/deep-research";
  }
}

export function promptForWorkflow(
  prompt: string,
  workflow: ClaudeWorkflow,
  applyWorkflowFixes: boolean,
): string {
  const command = commandForWorkflow(workflow, applyWorkflowFixes);
  return command ? `${command}\n\n${prompt}` : prompt;
}
