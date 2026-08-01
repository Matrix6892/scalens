import { createHash, randomUUID } from "node:crypto";
import {
  chmod,
  mkdir,
  open,
  readFile,
  rename,
  stat,
  writeFile,
} from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { BridgeError } from "./errors.js";
import type {
  ClaudeWorkflow,
  EffortInput,
  EffortLevel,
  FanoutMode,
  FilesystemAccess,
} from "./policy.js";

export type Outcome = "accepted" | "revised" | "rejected";

export interface StoredUsageSnapshot {
  checkedAt: string;
  fiveHourPercent: number;
  sevenDayPercent: number;
  sevenDayOpusPercent: number | null;
  maximumRelevantPercent: number;
  extraUsageEnabled: false;
}

export interface StoredWorktreeSnapshot {
  ownerDelegationId: string;
  path: string;
  cwd: string;
  sourceRoot: string;
  sourceCwd: string;
  baselineCommit: string;
  changedFiles: string[];
  diffStat: string;
  diffSha256: string;
}

export interface DelegationEvent {
  event: "delegation";
  delegationId: string;
  timestamp: string;
  sessionId: string;
  taskFingerprint: string;
  taskTags: string[];
  cwd: string;
  sourceCwd?: string;
  filesystemAccess: FilesystemAccess | string;
  effort?: string;
  requestedEffort?: EffortInput | string;
  effectiveEffort?: EffortLevel | string;
  workflow?: ClaudeWorkflow | string;
  fanout?: FanoutMode | string;
  webEnabled?: boolean;
  webRequests?: number;
  subagentCount?: number;
  maxConcurrentSubagents?: number;
  features?: string[];
  actualModels: string[];
  durationMs: number | null;
  subscriptionUsage?: StoredUsageSnapshot;
  worktreeOwnerDelegationId?: string;
  worktree?: StoredWorktreeSnapshot;
}

export interface FeedbackEvent {
  event: "feedback";
  feedbackId: string;
  delegationId: string;
  timestamp: string;
  outcome: Outcome;
  score: number;
  taskTags: string[];
  revisionCount: number;
  strengths: string[];
  weaknesses: string[];
  promptLessons: string[];
  notes?: string;
}

export interface WorktreeCreatedEvent {
  event: "worktree_created";
  delegationId: string;
  sessionId: string;
  timestamp: string;
  path: string;
  cwd: string;
  sourceRoot: string;
  sourceCwd: string;
  baselineCommit: string;
  gitCommonDir: string;
  taskTags?: string[];
  filesystemAccess?: FilesystemAccess | string;
  requestedEffort?: EffortInput | string;
  effectiveEffort?: EffortLevel | string;
  workflow?: ClaudeWorkflow | string;
  fanout?: FanoutMode | string;
  webEnabled?: boolean;
}

export interface WorktreeFinalizedEvent {
  event: "worktree_finalized";
  delegationId: string;
  timestamp: string;
  reviewedDiffSha256: string;
}

export type StoredEvent =
  | DelegationEvent
  | FeedbackEvent
  | WorktreeCreatedEvent
  | WorktreeFinalizedEvent;

export interface DelegationInput
  extends Omit<DelegationEvent, "event" | "timestamp" | "delegationId"> {
  delegationId?: string;
}

export interface FeedbackInput {
  delegationId: string;
  outcome: Outcome;
  score: number;
  taskTags?: string[];
  revisionCount?: number;
  strengths?: string[];
  weaknesses?: string[];
  promptLessons?: string[];
  notes?: string;
}

export interface WorktreeCreatedInput
  extends Omit<WorktreeCreatedEvent, "event" | "timestamp"> {}

interface RankedObservation {
  text: string;
  count: number;
  confidence: "tentative" | "emerging" | "established";
  lastSeen: string;
}

export interface EvidenceStats {
  samples: number;
  accepted: number;
  revised: number;
  rejected: number;
  averageScore: number;
  averageRevisions: number;
}

export interface ProfileSnapshot {
  generatedAt: string;
  filters: { taskTags: string[] };
  sampleSize: number;
  comparableSampleSize: number;
  outcomes: { accepted: number; revised: number; rejected: number };
  averageScore: number | null;
  recommendation:
    | "insufficient_evidence"
    | "delegate_confidently"
    | "delegate_with_strict_criteria"
    | "prefer_sol_unless_independent_view_is_valuable";
  byTag: Record<string, EvidenceStats>;
  byWorkflow: Record<string, EvidenceStats>;
  byEffort: Record<string, EvidenceStats>;
  byCombination: Record<string, EvidenceStats>;
  observedStrengths: RankedObservation[];
  observedWeaknesses: RankedObservation[];
  promptLessons: RankedObservation[];
  evidenceRule: string;
}

export interface CombinationEvidence {
  keys: string[];
  sampleSize: number;
  comparableSampleSize: number;
  recommendation: ProfileSnapshot["recommendation"];
}

export interface SessionContext {
  delegation?: DelegationEvent;
  worktree?: WorktreeCreatedEvent;
}

const MAX_EVENTS = 2_000;
const COMPACT_AT_BYTES = 2_000_000;

/**
 * Behavioural evidence ages out: profile statistics look at the most recent
 * events only, so stale feedback stops steering current routing decisions.
 * Lifecycle and id lookups deliberately read the whole journal instead.
 */
function recentEvents(events: StoredEvent[]): StoredEvent[] {
  return events.slice(-MAX_EVENTS);
}

function finalizedWorktreeIds(events: StoredEvent[]): Set<string> {
  const finalized = new Set<string>();
  for (const event of events) {
    if (event.event === "worktree_finalized") {
      finalized.add(event.delegationId);
    }
  }
  return finalized;
}

function activeWorktreeOwnerIds(events: StoredEvent[]): Set<string> {
  const finalized = finalizedWorktreeIds(events);
  const owners = new Set<string>();
  for (const event of events) {
    if (
      event.event === "worktree_created" &&
      !finalized.has(event.delegationId)
    ) {
      owners.add(event.delegationId);
    }
  }
  return owners;
}

/**
 * Records outside the recent window that lookups still need: every unfinalized
 * worktree, the delegations that resolve to one, and the feedback already
 * recorded against them, so compaction cannot reopen a delegation to duplicate
 * evidence. Retained feedback stays outside the recent window and therefore
 * out of profile statistics. Everything else ages out, so a journal without
 * active work stays bounded by MAX_EVENTS.
 */
function retainedOlderEvents(events: StoredEvent[]): StoredEvent[] {
  const older = events.slice(0, Math.max(0, events.length - MAX_EVENTS));
  if (!older.length) return [];
  const owners = activeWorktreeOwnerIds(events);
  if (!owners.size) return [];

  const ownedDelegationIds = new Set(owners);
  for (const event of events) {
    if (event.event !== "delegation") continue;
    const ownerId =
      event.worktreeOwnerDelegationId ?? event.worktree?.ownerDelegationId;
    if (ownerId !== undefined && owners.has(ownerId)) {
      ownedDelegationIds.add(event.delegationId);
    }
  }

  return older.filter((event) =>
    event.event === "worktree_created"
      ? owners.has(event.delegationId)
      : (event.event === "delegation" || event.event === "feedback") &&
        ownedDelegationIds.has(event.delegationId),
  );
}

function normalizeTag(tag: string): string {
  return tag.trim().toLowerCase().replace(/\s+/g, "-").slice(0, 80);
}

function normalizeTags(tags: string[] = []): string[] {
  return [...new Set(tags.map(normalizeTag).filter(Boolean))].slice(0, 12);
}

function normalizeNotes(values: string[] = []): string[] {
  return [...new Set(values.map((value) => value.trim()).filter(Boolean))].slice(
    0,
    12,
  );
}

function confidence(count: number): RankedObservation["confidence"] {
  if (count >= 3) return "established";
  if (count === 2) return "emerging";
  return "tentative";
}

function rankObservations(
  events: FeedbackEvent[],
  select: (event: FeedbackEvent) => string[],
): RankedObservation[] {
  const grouped = new Map<
    string,
    { text: string; count: number; lastSeen: string }
  >();

  for (const event of events) {
    for (const raw of select(event)) {
      const text = raw.trim();
      const key = text.toLocaleLowerCase();
      if (!text || !key) continue;
      const current = grouped.get(key);
      grouped.set(key, {
        text: current?.text ?? text,
        count: (current?.count ?? 0) + 1,
        lastSeen:
          !current || event.timestamp > current.lastSeen
            ? event.timestamp
            : current.lastSeen,
      });
    }
  }

  return [...grouped.values()]
    .sort((a, b) => b.count - a.count || b.lastSeen.localeCompare(a.lastSeen))
    .slice(0, 10)
    .map((item) => ({ ...item, confidence: confidence(item.count) }));
}

function statsFor(events: FeedbackEvent[]): EvidenceStats {
  const samples = events.length;
  return {
    samples,
    accepted: events.filter((event) => event.outcome === "accepted").length,
    revised: events.filter((event) => event.outcome === "revised").length,
    rejected: events.filter((event) => event.outcome === "rejected").length,
    averageScore: samples
      ? Number(
          (
            events.reduce((sum, event) => sum + event.score, 0) / samples
          ).toFixed(2),
        )
      : 0,
    averageRevisions: samples
      ? Number(
          (
            events.reduce((sum, event) => sum + event.revisionCount, 0) /
            samples
          ).toFixed(2),
        )
      : 0,
  };
}

function recommendationForStats(
  stats: EvidenceStats,
): ProfileSnapshot["recommendation"] {
  if (stats.samples < 3) return "insufficient_evidence";
  const acceptedRate = stats.accepted / stats.samples;
  const rejectedRate = stats.rejected / stats.samples;
  if (stats.averageScore >= 4 && acceptedRate >= 0.6) {
    return "delegate_confidently";
  }
  if (stats.averageScore < 2.75 || rejectedRate >= 0.4) {
    return "prefer_sol_unless_independent_view_is_valuable";
  }
  return "delegate_with_strict_criteria";
}

const RECOMMENDATION_SEVERITY: Record<
  ProfileSnapshot["recommendation"],
  number
> = {
  insufficient_evidence: 0,
  delegate_confidently: 1,
  delegate_with_strict_criteria: 2,
  prefer_sol_unless_independent_view_is_valuable: 3,
};

function effectiveEffort(event?: DelegationEvent): string {
  return event?.effectiveEffort ?? event?.effort ?? "high";
}

function workflow(event?: DelegationEvent): string {
  return event?.workflow ?? "none";
}

function combinationKey(
  tag: string,
  delegation?: DelegationEvent,
): string {
  return `${tag}|${workflow(delegation)}|${effectiveEffort(delegation)}`;
}

function safeFeatures(values: string[] = []): string[] {
  return [...new Set(values.map((value) => value.trim()).filter(Boolean))].slice(
    0,
    20,
  );
}

export class ProfileStore {
  readonly stateDir: string;
  readonly eventsPath: string;
  readonly snapshotPath: string;

  constructor(stateDir?: string) {
    this.stateDir =
      stateDir ??
      path.join(os.homedir(), ".codex", "state", "delegate-to-opus");
    this.eventsPath = path.join(this.stateDir, "events.jsonl");
    this.snapshotPath = path.join(this.stateDir, "profile.json");
  }

  async initialize(): Promise<void> {
    await mkdir(this.stateDir, { recursive: true, mode: 0o700 });
    await chmod(this.stateDir, 0o700);
  }

  fingerprint(task: string): string {
    return createHash("sha256").update(task, "utf8").digest("hex");
  }

  async appendDelegation(input: DelegationInput): Promise<DelegationEvent> {
    const event: DelegationEvent = {
      event: "delegation",
      ...input,
      delegationId: input.delegationId ?? randomUUID(),
      timestamp: new Date().toISOString(),
      taskTags: normalizeTags(input.taskTags),
      features: safeFeatures(input.features),
    };
    await this.appendEvent(event);
    return event;
  }

  async appendWorktreeCreated(
    input: WorktreeCreatedInput,
  ): Promise<WorktreeCreatedEvent> {
    const events = await this.readEvents();
    if (
      events.some(
        (event) =>
          event.event === "worktree_created" &&
          event.delegationId === input.delegationId,
      )
    ) {
      throw new BridgeError(
        "worktree_already_recorded",
        `A managed worktree already exists for delegation ${input.delegationId}.`,
        "Resume the existing session instead of creating another worktree.",
      );
    }
    const event: WorktreeCreatedEvent = {
      event: "worktree_created",
      timestamp: new Date().toISOString(),
      ...input,
      taskTags: normalizeTags(input.taskTags),
    };
    await this.appendEvent(event);
    return event;
  }

  async appendWorktreeFinalized(
    delegationId: string,
    reviewedDiffSha256: string,
  ): Promise<WorktreeFinalizedEvent> {
    const ownership = await this.findWorktreeForDelegation(delegationId);
    if (!ownership) {
      throw new BridgeError(
        "managed_worktree_not_found",
        `No active managed worktree belongs to delegation ${delegationId}.`,
        "Use a delegation_id returned for an isolated-worktree session.",
      );
    }
    const event: WorktreeFinalizedEvent = {
      event: "worktree_finalized",
      delegationId: ownership.delegationId,
      timestamp: new Date().toISOString(),
      reviewedDiffSha256,
    };
    await this.appendEvent(event);
    return event;
  }

  async appendFeedback(input: FeedbackInput): Promise<FeedbackEvent> {
    const events = await this.readEvents();
    const delegation = [...events]
      .reverse()
      .find(
        (event): event is DelegationEvent =>
          event.event === "delegation" &&
          event.delegationId === input.delegationId,
      );
    if (!delegation) {
      throw new BridgeError(
        "delegation_not_found",
        `Unknown delegation_id ${input.delegationId}; record feedback using an ID returned by delegate_to_opus.`,
        "Use the delegation_id from a successful delegate_to_opus call.",
      );
    }
    const existing = events.find(
      (event): event is FeedbackEvent =>
        event.event === "feedback" &&
        event.delegationId === input.delegationId,
    );
    if (existing) {
      throw new BridgeError(
        "feedback_already_recorded",
        `Feedback ${existing.feedbackId} is already recorded for delegation ${input.delegationId}.`,
        "Do not duplicate evidence. Use the existing profile entry for future decisions.",
      );
    }

    const event: FeedbackEvent = {
      event: "feedback",
      feedbackId: randomUUID(),
      delegationId: input.delegationId,
      timestamp: new Date().toISOString(),
      outcome: input.outcome,
      score: input.score,
      taskTags: normalizeTags(
        input.taskTags?.length ? input.taskTags : delegation.taskTags,
      ),
      revisionCount: input.revisionCount ?? 0,
      strengths: normalizeNotes(input.strengths),
      weaknesses: normalizeNotes(input.weaknesses),
      promptLessons: normalizeNotes(input.promptLessons),
      ...(input.notes?.trim() ? { notes: input.notes.trim() } : {}),
    };

    await this.appendEvent(event);
    const snapshot = await this.buildProfile([]);
    await this.writeSnapshot(snapshot);
    return event;
  }

  async findCwdForSession(sessionId: string): Promise<string | undefined> {
    return (await this.findSessionContext(sessionId)).delegation?.cwd;
  }

  async findSessionContext(sessionId: string): Promise<SessionContext> {
    const events = await this.readEvents();
    const delegation = [...events]
      .reverse()
      .find(
        (event): event is DelegationEvent =>
          event.event === "delegation" && event.sessionId === sessionId,
      );
    let ownerId = delegation?.worktreeOwnerDelegationId;
    if (!ownerId && delegation?.worktree) {
      ownerId = delegation.worktree.ownerDelegationId;
    }
    const directWorktree = [...events]
      .reverse()
      .find(
        (event): event is WorktreeCreatedEvent =>
          event.event === "worktree_created" &&
          (event.sessionId === sessionId ||
            (ownerId !== undefined && event.delegationId === ownerId)),
      );
    const finalized = directWorktree
      ? finalizedWorktreeIds(events).has(directWorktree.delegationId)
      : false;
    return {
      ...(delegation ? { delegation } : {}),
      ...(directWorktree && !finalized ? { worktree: directWorktree } : {}),
    };
  }

  async findWorktreeForDelegation(
    delegationId: string,
  ): Promise<WorktreeCreatedEvent | undefined> {
    const events = await this.readEvents();
    const delegation = [...events]
      .reverse()
      .find(
        (event): event is DelegationEvent =>
          event.event === "delegation" &&
          event.delegationId === delegationId,
      );
    const ownerId =
      delegation?.worktreeOwnerDelegationId ??
      delegation?.worktree?.ownerDelegationId ??
      delegationId;
    const worktree = [...events]
      .reverse()
      .find(
        (event): event is WorktreeCreatedEvent =>
          event.event === "worktree_created" &&
          event.delegationId === ownerId,
      );
    if (!worktree) return undefined;
    return finalizedWorktreeIds(events).has(ownerId) ? undefined : worktree;
  }

  async previousEffectiveEffort(
    sessionId: string,
  ): Promise<EffortLevel | undefined> {
    const context = await this.findSessionContext(sessionId);
    const candidate =
      context.delegation?.effectiveEffort ??
      context.delegation?.effort ??
      context.worktree?.effectiveEffort;
    return ["low", "medium", "high", "xhigh", "max"].includes(
      String(candidate),
    )
      ? (candidate as EffortLevel)
      : undefined;
  }

  async buildProfile(taskTags: string[] = []): Promise<ProfileSnapshot> {
    const filters = normalizeTags(taskTags);
    const events = recentEvents(await this.readEvents());
    const delegations = new Map(
      events
        .filter(
          (event): event is DelegationEvent => event.event === "delegation",
        )
        .map((event) => [event.delegationId, event]),
    );
    const allFeedback = events.filter(
      (event): event is FeedbackEvent => event.event === "feedback",
    );
    const selected = filters.length
      ? allFeedback.filter((event) =>
          event.taskTags.some((tag) => filters.includes(tag)),
        )
      : allFeedback;

    const outcomes = {
      accepted: selected.filter((event) => event.outcome === "accepted").length,
      revised: selected.filter((event) => event.outcome === "revised").length,
      rejected: selected.filter((event) => event.outcome === "rejected").length,
    };
    const averageScore = selected.length
      ? Number(
          (
            selected.reduce((sum, event) => sum + event.score, 0) /
            selected.length
          ).toFixed(2),
        )
      : null;

    const tagGroups = new Map<string, FeedbackEvent[]>();
    const workflowGroups = new Map<string, FeedbackEvent[]>();
    const effortGroups = new Map<string, FeedbackEvent[]>();
    const combinationGroups = new Map<string, FeedbackEvent[]>();
    for (const feedback of selected) {
      const delegation = delegations.get(feedback.delegationId);
      const workflowName = workflow(delegation);
      const effortName = effectiveEffort(delegation);
      workflowGroups.set(workflowName, [
        ...(workflowGroups.get(workflowName) ?? []),
        feedback,
      ]);
      effortGroups.set(effortName, [
        ...(effortGroups.get(effortName) ?? []),
        feedback,
      ]);
      for (const tag of feedback.taskTags) {
        tagGroups.set(tag, [...(tagGroups.get(tag) ?? []), feedback]);
        const key = combinationKey(tag, delegation);
        combinationGroups.set(key, [
          ...(combinationGroups.get(key) ?? []),
          feedback,
        ]);
      }
    }

    const mapStats = (
      groups: Map<string, FeedbackEvent[]>,
    ): Record<string, EvidenceStats> =>
      Object.fromEntries(
        [...groups.entries()]
          .sort(([left], [right]) => left.localeCompare(right))
          .map(([key, values]) => [key, statsFor(values)]),
      );
    const byTag = mapStats(tagGroups);
    const byWorkflow = mapStats(workflowGroups);
    const byEffort = mapStats(effortGroups);
    const byCombination = mapStats(combinationGroups);

    const comparable = Object.values(byCombination)
      .filter((stats) => stats.samples >= 3)
      .sort(
        (left, right) =>
          right.samples - left.samples ||
          left.averageScore - right.averageScore,
      );
    let recommendation: ProfileSnapshot["recommendation"] =
      "insufficient_evidence";
    for (const stats of comparable) {
      const candidate = recommendationForStats(stats);
      if (
        RECOMMENDATION_SEVERITY[candidate] >
        RECOMMENDATION_SEVERITY[recommendation]
      ) {
        recommendation = candidate;
      }
    }

    return {
      generatedAt: new Date().toISOString(),
      filters: { taskTags: filters },
      sampleSize: selected.length,
      comparableSampleSize: comparable[0]?.samples ?? 0,
      outcomes,
      averageScore,
      recommendation,
      byTag,
      byWorkflow,
      byEffort,
      byCombination,
      observedStrengths: rankObservations(
        selected,
        (event) => event.strengths,
      ),
      observedWeaknesses: rankObservations(
        selected,
        (event) => event.weaknesses,
      ),
      promptLessons: rankObservations(
        selected,
        (event) => event.promptLessons,
      ),
      evidenceRule:
        "Workflow/effort recommendations change only after 3 comparable observations for the same task tag × workflow × effective effort. Sol still reviews every result.",
    };
  }

  combinationEvidence(
    profile: ProfileSnapshot,
    taskTags: string[],
    workflowName: ClaudeWorkflow,
    effortName: EffortLevel,
  ): CombinationEvidence {
    const keys = normalizeTags(taskTags).map(
      (tag) => `${tag}|${workflowName}|${effortName}`,
    );
    const observed = keys.flatMap((key) => {
      const stats = profile.byCombination[key];
      return stats ? [{ key, stats }] : [];
    });
    const comparable = observed.filter(({ stats }) => stats.samples >= 3);
    let recommendation: ProfileSnapshot["recommendation"] =
      "insufficient_evidence";
    for (const { stats } of comparable) {
      const candidate = recommendationForStats(stats);
      if (
        RECOMMENDATION_SEVERITY[candidate] >
        RECOMMENDATION_SEVERITY[recommendation]
      ) {
        recommendation = candidate;
      }
    }
    return {
      keys,
      sampleSize: Math.max(
        0,
        ...observed.map(({ stats }) => stats.samples),
      ),
      comparableSampleSize: Math.max(
        0,
        ...comparable.map(({ stats }) => stats.samples),
      ),
      recommendation,
    };
  }

  adaptivePromptNotes(profile: ProfileSnapshot): string[] {
    if (!profile.sampleSize) return [];

    const notes: string[] = [];
    for (const item of profile.observedStrengths.slice(0, 3)) {
      notes.push(
        `Leverage observed strength (${item.confidence}): ${item.text}`,
      );
    }
    for (const item of profile.observedWeaknesses.slice(0, 4)) {
      notes.push(`Control observed risk (${item.confidence}): ${item.text}`);
    }
    for (const item of profile.promptLessons.slice(0, 4)) {
      notes.push(`Apply Sol's prompt lesson (${item.confidence}): ${item.text}`);
    }
    return notes;
  }

  /** Every readable record. Lifecycle and id lookups must not miss old state. */
  async readEvents(): Promise<StoredEvent[]> {
    await this.initialize();
    let raw: string;
    try {
      raw = await readFile(this.eventsPath, "utf8");
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") return [];
      throw error;
    }

    return raw
      .split("\n")
      .filter(Boolean)
      .flatMap((line) => {
        try {
          const event = JSON.parse(line) as StoredEvent;
          return event && typeof event === "object" && "event" in event
            ? [event]
            : [];
        } catch {
          return [];
        }
      });
  }

  private async appendEvent(event: StoredEvent): Promise<void> {
    await this.initialize();
    const file = await open(this.eventsPath, "a", 0o600);
    try {
      await file.appendFile(`${JSON.stringify(event)}\n`, "utf8");
    } finally {
      await file.close();
    }
    await chmod(this.eventsPath, 0o600);
    await this.compactIfNeeded();
  }

  private async compactIfNeeded(): Promise<void> {
    const info = await stat(this.eventsPath);
    if (info.size <= COMPACT_AT_BYTES) return;

    const events = await this.readEvents();
    const kept = [...retainedOlderEvents(events), ...recentEvents(events)];
    const temporaryPath = `${this.eventsPath}.${randomUUID()}.tmp`;
    await writeFile(
      temporaryPath,
      `${kept.map((event) => JSON.stringify(event)).join("\n")}\n`,
      { encoding: "utf8", mode: 0o600 },
    );
    await rename(temporaryPath, this.eventsPath);
    await chmod(this.eventsPath, 0o600);
  }

  private async writeSnapshot(snapshot: ProfileSnapshot): Promise<void> {
    await this.initialize();
    const temporaryPath = `${this.snapshotPath}.${randomUUID()}.tmp`;
    await writeFile(temporaryPath, `${JSON.stringify(snapshot, null, 2)}\n`, {
      encoding: "utf8",
      mode: 0o600,
    });
    await rename(temporaryPath, this.snapshotPath);
    await chmod(this.snapshotPath, 0o600);
  }
}
