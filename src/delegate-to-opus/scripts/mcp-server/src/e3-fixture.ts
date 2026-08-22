import { createHash, randomUUID } from "node:crypto";
import {
  chmod,
  lstat,
  mkdir,
  open,
  readdir,
  readFile,
  rename,
  rm,
  writeFile,
} from "node:fs/promises";
import path from "node:path";
import type { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { actionableError, BridgeError } from "./errors.js";

const FIXED_RESULT = '{"status":"completed","value":"e3-fixture"}';
const SHA256 = /^[a-f0-9]{64}$/;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;

interface FixtureEvent {
  sequence: number;
  type: "queued" | "fake_spawn" | "client_disconnected" | "fake_complete";
  connection_id: string;
}

interface FixtureJob {
  schema: "delegate-opus.e3-fixture-job.v1";
  job_id: string;
  request_key_digest: string;
  request_digest: string;
  status: "queued" | "running" | "completed";
  spawn_count: number;
  result_bytes: string | null;
  result_digest: string | null;
  result_job_id: string | null;
  result_request_digest: string | null;
  start_connection_id: string;
  events: FixtureEvent[];
}

interface RequestIndex {
  request_digest: string;
  job_id: string;
}

function invalidState(message: string): BridgeError {
  return new BridgeError(
    "fixture_state_invalid",
    message,
    "Discard this fixture evidence and inspect the local state directory.",
  );
}

function validateIndex(value: unknown): RequestIndex {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw invalidState("The fixture request index is not an object.");
  }
  const index = value as Record<string, unknown>;
  if (!SHA256.test(String(index.request_digest)) || !UUID.test(String(index.job_id))) {
    throw invalidState("The fixture request index has invalid identity fields.");
  }
  return index as unknown as RequestIndex;
}

function validateJob(value: unknown, expectedJobId: string): FixtureJob {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw invalidState("The fixture job is not an object.");
  }
  const job = value as unknown as FixtureJob;
  if (
    job.schema !== "delegate-opus.e3-fixture-job.v1" ||
    !UUID.test(job.job_id) ||
    job.job_id !== expectedJobId ||
    !SHA256.test(job.request_key_digest) ||
    !SHA256.test(job.request_digest) ||
    !["queued", "running", "completed"].includes(job.status) ||
    ![0, 1].includes(job.spawn_count) ||
    typeof job.start_connection_id !== "string" ||
    !job.start_connection_id
  ) {
    throw invalidState(`Fixture job ${expectedJobId} has invalid identity or state fields.`);
  }
  if (!Array.isArray(job.events)) {
    throw invalidState(`Fixture job ${expectedJobId} has no event sequence.`);
  }
  const eventTypes = job.events.map((event, sequence) => {
    if (
      typeof event !== "object" ||
      event === null ||
      event.sequence !== sequence ||
      typeof event.connection_id !== "string" ||
      !event.connection_id ||
      !["queued", "fake_spawn", "client_disconnected", "fake_complete"].includes(event.type)
    ) {
      throw invalidState(`Fixture job ${expectedJobId} has an invalid event.`);
    }
    return event.type;
  });
  const expectedEvents =
    job.status === "queued"
      ? ["queued"]
      : job.status === "completed"
        ? ["queued", "fake_spawn", "client_disconnected", "fake_complete"]
        : eventTypes.includes("client_disconnected")
          ? ["queued", "fake_spawn", "client_disconnected"]
          : ["queued", "fake_spawn"];
  if (
    JSON.stringify(eventTypes) !== JSON.stringify(expectedEvents) ||
    job.events
      .filter((event) => event.type !== "fake_complete")
      .some((event) => event.connection_id !== job.start_connection_id) ||
    (job.status === "queued" ? job.spawn_count !== 0 : job.spawn_count !== 1)
  ) {
    throw invalidState(`Fixture job ${expectedJobId} has an impossible transition sequence.`);
  }
  if (job.status === "completed") {
    if (
      job.result_bytes !== FIXED_RESULT ||
      job.result_digest !== sha256(FIXED_RESULT) ||
      job.result_job_id !== job.job_id ||
      job.result_request_digest !== job.request_digest
    ) {
      throw new BridgeError(
        "job_identity_mismatch",
        `Fixture job ${expectedJobId} has inconsistent result identity.`,
        "Discard this fixture evidence and inspect the local state file.",
      );
    }
  } else if (
    job.result_bytes !== null ||
    job.result_digest !== null ||
    job.result_job_id !== null ||
    job.result_request_digest !== null
  ) {
    throw invalidState(`Incomplete fixture job ${expectedJobId} contains a result.`);
  }
  return job;
}

function jsonResult(data: Record<string, unknown>) {
  return {
    content: [{ type: "text" as const, text: JSON.stringify(data, null, 2) }],
  };
}

function toolError(error: unknown) {
  return {
    isError: true,
    content: [
      {
        type: "text" as const,
        text: JSON.stringify(actionableError(error), null, 2),
      },
    ],
  };
}

function sha256(value: string): string {
  return createHash("sha256").update(value, "utf8").digest("hex");
}

async function readJson(file: string): Promise<unknown | undefined> {
  try {
    const info = await lstat(file);
    if (!info.isFile() || info.isSymbolicLink()) {
      throw invalidState(`Fixture state path ${path.basename(file)} is not a regular file.`);
    }
    return JSON.parse(await readFile(file, "utf8")) as unknown;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return undefined;
    throw error;
  }
}

async function atomicWrite(file: string, value: unknown): Promise<void> {
  const temporary = `${file}.${randomUUID()}.tmp`;
  await writeFile(temporary, `${JSON.stringify(value)}\n`, {
    encoding: "utf8",
    mode: 0o600,
    flush: true,
  });
  await rename(temporary, file);
  await chmod(file, 0o600);
}

class E3FixtureStore {
  readonly directory: string;
  readonly startedJobIds = new Set<string>();

  constructor(
    stateDir: string,
    readonly connectionId: string,
    readonly stopAfterRecord: boolean,
  ) {
    this.directory = path.join(stateDir, "e3-fixture");
  }

  async initialize(): Promise<void> {
    await mkdir(this.directory, { recursive: true, mode: 0o700 });
    const info = await lstat(this.directory);
    if (!info.isDirectory() || info.isSymbolicLink()) {
      throw invalidState("The E3 fixture state directory is not a real directory.");
    }
    await chmod(this.directory, 0o700);
  }

  async start(requestKey: string, caseLabel: string): Promise<Record<string, unknown>> {
    await this.initialize();
    const requestKeyDigest = sha256(requestKey);
    const requestDigest = sha256(JSON.stringify({ case_label: caseLabel }));
    const indexFile = path.join(this.directory, `request-${requestKeyDigest}.json`);
    const existing = await readJson(indexFile);
    if (existing) {
      return this.reconcile(validateIndex(existing), requestDigest, requestKeyDigest);
    }

    const job: FixtureJob = {
      schema: "delegate-opus.e3-fixture-job.v1",
      job_id: randomUUID(),
      request_key_digest: requestKeyDigest,
      request_digest: requestDigest,
      status: "queued",
      spawn_count: 0,
      result_bytes: null,
      result_digest: null,
      result_job_id: null,
      result_request_digest: null,
      start_connection_id: this.connectionId,
      events: [{ sequence: 0, type: "queued", connection_id: this.connectionId }],
    };
    const jobFile = this.jobFile(job.job_id);
    await writeFile(jobFile, `${JSON.stringify(job)}\n`, {
      encoding: "utf8",
      mode: 0o600,
      flag: "wx",
      flush: true,
    });

    try {
      const index = await open(indexFile, "wx", 0o600);
      try {
        await index.writeFile(`${JSON.stringify({ request_digest: requestDigest, job_id: job.job_id })}\n`);
        await index.sync();
      } finally {
        await index.close();
      }
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "EEXIST") throw error;
      await rm(jobFile);
      const winner = await readJson(indexFile);
      if (!winner) throw error;
      return this.reconcile(validateIndex(winner), requestDigest, requestKeyDigest);
    }

    this.startedJobIds.add(job.job_id);

    if (this.stopAfterRecord) {
      throw new BridgeError(
        "fixture_stopped_after_record",
        "The E3 fixture stopped after its durable queued record and before fake spawn.",
        "Retrieve the supplied job_id from a fresh fixture-gated connection.",
        { job_id: job.job_id },
      );
    }

    job.status = "running";
    job.spawn_count = 1;
    job.events.push({ sequence: 1, type: "fake_spawn", connection_id: this.connectionId });
    await atomicWrite(jobFile, job);
    return this.output(job, this.connectionId);
  }

  async recordConnectionClosed(): Promise<void> {
    await this.initialize();
    for (const jobId of this.startedJobIds) {
      const file = this.jobFile(jobId);
      const stored = await readJson(file);
      const job = stored ? validateJob(stored, jobId) : undefined;
      if (
        !job ||
        job.status !== "running" ||
        job.start_connection_id !== this.connectionId ||
        job.events.some((event) => event.type === "client_disconnected")
      ) {
        continue;
      }
      job.events.push({
        sequence: job.events.length,
        type: "client_disconnected",
        connection_id: this.connectionId,
      });
      await atomicWrite(file, job);
    }
  }

  async complete(jobId: string): Promise<Record<string, unknown>> {
    await this.initialize();
    const file = this.jobFile(jobId);
    const stored = await readJson(file);
    if (!stored) {
      throw new BridgeError(
        "job_not_found",
        `Fixture job ${jobId} does not exist.`,
        "Use a job_id returned by the fixture-gated start_opus_job tool.",
      );
    }
    let job = validateJob(stored, jobId);
    if (
      !this.connectionId.trim() ||
      this.connectionId.length > 200 ||
      /[\u0000-\u001f\u007f]/.test(this.connectionId) ||
      this.connectionId === job.start_connection_id
    ) {
      throw new BridgeError(
        "fixture_worker_identity_invalid",
        "Fixture completion requires a distinct non-empty worker identity.",
        "Use a bounded fixture-worker identity different from client A's connection ID.",
      );
    }
    if (
      job.status !== "running" ||
      job.spawn_count !== 1 ||
      !job.events.some((event) => event.type === "client_disconnected")
    ) {
      throw new BridgeError(
        "fixture_completion_not_ready",
        `Fixture job ${jobId} has not observed its starting client disconnect.`,
        "Close client A before invoking the separate credential-free fixture worker.",
      );
    }
    const claimFile = path.join(this.directory, `complete-${jobId}.lock`);
    try {
      const claim = await open(claimFile, "wx", 0o600);
      await claim.close();
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "EEXIST") throw error;
      const current = await readJson(file);
      if (current && validateJob(current, jobId).status === "completed") {
        return this.output(validateJob(current, jobId), this.connectionId);
      }
      throw new BridgeError(
        "fixture_completion_in_progress",
        `Fixture job ${jobId} already has a completion claimant.`,
        "Retrieve the job later; never launch a second completion worker.",
      );
    }
    const claimed = await readJson(file);
    if (!claimed) throw invalidState(`Claimed fixture job ${jobId} disappeared.`);
    job = validateJob(claimed, jobId);
    job.status = "completed";
    job.result_bytes = FIXED_RESULT;
    job.result_digest = sha256(FIXED_RESULT);
    job.result_job_id = job.job_id;
    job.result_request_digest = job.request_digest;
    job.events.push({
      sequence: job.events.length,
      type: "fake_complete",
      connection_id: this.connectionId,
    });
    await atomicWrite(file, job);
    return this.output(job, this.connectionId);
  }

  async get(jobId: string): Promise<Record<string, unknown>> {
    await this.initialize();
    const stored = await readJson(this.jobFile(jobId));
    if (!stored) {
      throw new BridgeError(
        "job_not_found",
        `Fixture job ${jobId} does not exist.`,
        "Use the job_id returned by the fixture-gated start_opus_job tool.",
      );
    }
    const job = validateJob(stored, jobId);
    return this.output(job, this.connectionId);
  }

  private async reconcile(
    index: RequestIndex,
    requestDigest: string,
    requestKeyDigest: string,
  ): Promise<Record<string, unknown>> {
    if (index.request_digest !== requestDigest) {
      throw new BridgeError(
        "request_key_conflict",
        "This fixture request_key is already bound to different content.",
        "Reuse the original case_label or choose a fresh request_key.",
      );
    }
    const stored = await readJson(this.jobFile(index.job_id));
    if (!stored) {
      throw new BridgeError(
        "job_identity_mismatch",
        "The fixture request index points to a missing job.",
        "Discard this fixture evidence and inspect the local state directory.",
      );
    }
    const job = validateJob(stored, index.job_id);
    if (
      job.request_digest !== index.request_digest ||
      job.request_key_digest !== requestKeyDigest
    ) {
      throw new BridgeError(
        "job_identity_mismatch",
        "The fixture request index points to a job with different request identity.",
        "Discard this fixture evidence and inspect the local state directory.",
      );
    }
    return this.output(job, this.connectionId);
  }

  private jobFile(jobId: string): string {
    if (!UUID.test(jobId)) {
      throw new BridgeError(
        "job_id_invalid",
        "The E3 fixture job ID must be a UUID.",
        "Use the job_id returned by start_opus_job.",
      );
    }
    return path.join(this.directory, `job-${jobId}.json`);
  }

  private output(job: FixtureJob, retrievalConnectionId: string): Record<string, unknown> {
    return {
      fixture_only: true,
      job_id: job.job_id,
      request_digest: job.request_digest,
      status: job.status,
      spawn_count: job.spawn_count,
      result_bytes: job.result_bytes,
      result_digest: job.result_digest,
      result_job_id: job.result_job_id,
      result_request_digest: job.result_request_digest,
      start_connection_id: job.start_connection_id,
      retrieval_connection_id: retrievalConnectionId,
      events: job.events,
      network_used: false,
      credentials_used: false,
      provider_cost_usd: 0,
    };
  }
}

export function registerE3FixtureTools(
  server: McpServer,
  stateDir: string,
  connectionId: string,
  stopAfterRecord: boolean,
): () => Promise<void> {
  const store = new E3FixtureStore(stateDir, connectionId, stopAfterRecord);
  server.registerTool(
    "start_opus_job",
    {
      title: "Start credential-free E3 fixture job",
      description: "Fixture-only deterministic job. It never invokes Claude, credentials, network, or provider billing.",
      inputSchema: {
        request_key: z.string().min(1).max(200),
        case_label: z.string().min(1).max(80),
      },
      annotations: { readOnlyHint: false, destructiveHint: false, idempotentHint: true, openWorldHint: false },
    },
    async ({ request_key, case_label }) => {
      try {
        return jsonResult(await store.start(request_key, case_label));
      } catch (error) {
        return toolError(error);
      }
    },
  );
  server.registerTool(
    "get_opus_job",
    {
      title: "Get credential-free E3 fixture job",
      description: "Read one fixture-only durable receipt by job ID without launching work.",
      inputSchema: { job_id: z.string().uuid() },
      annotations: { readOnlyHint: true, destructiveHint: false, idempotentHint: true, openWorldHint: false },
    },
    async ({ job_id }) => {
      try {
        return jsonResult(await store.get(job_id));
      } catch (error) {
        return toolError(error);
      }
    },
  );
  return () => store.recordConnectionClosed();
}

export async function completeE3FixtureJob(
  stateDir: string,
  jobId: string,
  workerId: string,
): Promise<void> {
  await new E3FixtureStore(stateDir, workerId, false).complete(jobId);
}
