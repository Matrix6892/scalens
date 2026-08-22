import { createHash } from "node:crypto";
import { spawn } from "node:child_process";
import {
  chmod,
  copyFile,
  lstat,
  mkdir,
  readFile,
  readlink,
  realpath,
  symlink,
} from "node:fs/promises";
import path from "node:path";
import { BridgeError } from "./errors.js";

const MAX_GIT_OUTPUT_BYTES = 64 * 1024 * 1024;
const MAX_UNTRACKED_FILES = 10_000;
const MAX_UNTRACKED_BYTES = 256 * 1024 * 1024;
const MAX_TRACKED_FILES = 100_000;

interface CommandResult {
  stdout: Buffer;
  stderr: Buffer;
  exitCode: number | null;
}

function gitEnvironment(
  environment: NodeJS.ProcessEnv = process.env,
): NodeJS.ProcessEnv {
  const clean: NodeJS.ProcessEnv = {};
  for (const key of [
    "HOME",
    "PATH",
    "TMPDIR",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
  ]) {
    const value = environment[key];
    if (value !== undefined) clean[key] = value;
  }
  clean.GIT_OPTIONAL_LOCKS = "0";
  clean.GIT_TERMINAL_PROMPT = "0";
  clean.GIT_ASKPASS = "/usr/bin/false";
  clean.SSH_ASKPASS = "/usr/bin/false";
  clean.GIT_CONFIG_NOSYSTEM = "1";
  clean.GIT_CONFIG_GLOBAL = "/dev/null";
  clean.GIT_LFS_SKIP_SMUDGE = "1";
  clean.GCM_INTERACTIVE = "Never";
  return clean;
}

export interface IsolatedWorktree {
  workspaceId: string;
  sourceRoot: string;
  sourceCwd: string;
  path: string;
  cwd: string;
  baselineCommit: string;
  gitCommonDir: string;
}

export interface WorktreeSnapshot {
  path: string;
  cwd: string;
  baselineCommit: string;
  changedFiles: string[];
  diffStat: string;
  diffSha256: string;
}

async function runCommand(
  executable: string,
  args: string[],
  options: {
    cwd?: string;
    stdin?: Buffer;
    allowExitCodes?: number[];
    maxBytes?: number;
  } = {},
): Promise<CommandResult> {
  const result = await new Promise<CommandResult>((resolve, reject) => {
    const child = spawn(executable, args, {
      cwd: options.cwd,
      env: gitEnvironment(),
      stdio: ["pipe", "pipe", "pipe"],
    });
    const stdout: Buffer[] = [];
    const stderr: Buffer[] = [];
    let bytes = 0;
    const maxBytes = options.maxBytes ?? MAX_GIT_OUTPUT_BYTES;

    const collect = (target: Buffer[], chunk: Buffer): void => {
      bytes += chunk.length;
      if (bytes > maxBytes) {
        child.kill("SIGTERM");
        reject(
          new BridgeError(
            "worktree_snapshot_too_large",
            `Git output exceeded the ${Math.round(maxBytes / 1024 / 1024)} MB bridge limit.`,
            "Narrow the working tree or commit large generated changes before delegating.",
          ),
        );
        return;
      }
      target.push(chunk);
    };

    child.stdout.on("data", (chunk: Buffer) => collect(stdout, chunk));
    child.stderr.on("data", (chunk: Buffer) => collect(stderr, chunk));
    child.on("error", reject);
    child.on("close", (exitCode) => {
      resolve({
        stdout: Buffer.concat(stdout),
        stderr: Buffer.concat(stderr),
        exitCode,
      });
    });
    child.stdin.end(options.stdin);
  });

  const allowed = new Set(options.allowExitCodes ?? [0]);
  if (result.exitCode === null || !allowed.has(result.exitCode)) {
    throw new BridgeError(
      "git_worktree_command_failed",
      `Git command failed: git ${args.join(" ")}`,
      "Inspect the repository state, resolve worktree or index errors, and retry.",
      {
        exit_code: result.exitCode,
        stderr: result.stderr.toString("utf8").trim().slice(0, 2_000),
      },
    );
  }
  return result;
}

async function runGit(
  args: string[],
  options: Parameters<typeof runCommand>[2] = {},
): Promise<CommandResult> {
  return runCommand(
    "git",
    [
      "-c",
      "core.hooksPath=/dev/null",
      "-c",
      "core.fsmonitor=false",
      "-c",
      "core.pager=cat",
      "-c",
      "credential.helper=",
      ...args,
    ],
    options,
  );
}

function assertSafeRelative(relativePath: string): void {
  if (
    !relativePath ||
    path.isAbsolute(relativePath) ||
    relativePath === ".." ||
    relativePath.startsWith(`..${path.sep}`)
  ) {
    throw new BridgeError(
      "unsafe_worktree_path",
      `Refusing unsafe repository-relative path: ${relativePath}`,
      "Remove malformed paths or symlinks from the working tree before delegating.",
    );
  }
}

async function copyUntrackedFiles(
  sourceRoot: string,
  targetRoot: string,
): Promise<void> {
  const result = await runGit(
    ["-C", sourceRoot, "ls-files", "--others", "--exclude-standard", "-z"],
    { maxBytes: 16 * 1024 * 1024 },
  );
  const relativePaths = result.stdout
    .toString("utf8")
    .split("\0")
    .filter(Boolean);
  if (relativePaths.length > MAX_UNTRACKED_FILES) {
    throw new BridgeError(
      "too_many_untracked_files",
      `The source tree has ${relativePaths.length} untracked files; the limit is ${MAX_UNTRACKED_FILES}.`,
      "Ignore generated files or commit the relevant source files before delegating.",
    );
  }

  let copiedBytes = 0;
  for (const relativePath of relativePaths) {
    assertSafeRelative(relativePath);
    const sourcePath = path.join(sourceRoot, relativePath);
    const targetPath = path.join(targetRoot, relativePath);
    const info = await lstat(sourcePath);
    await mkdir(path.dirname(targetPath), { recursive: true });

    if (info.isSymbolicLink()) {
      const target = await readlink(sourcePath);
      const resolvedTarget = path.resolve(path.dirname(sourcePath), target);
      const relativeTarget = path.relative(sourceRoot, resolvedTarget);
      if (
        relativeTarget === ".." ||
        relativeTarget.startsWith(`..${path.sep}`) ||
        path.isAbsolute(relativeTarget)
      ) {
        throw new BridgeError(
          "external_untracked_symlink",
          `Untracked symlink points outside the repository: ${relativePath}`,
          "Remove the symlink or commit a safe project-local representation before delegating.",
        );
      }
      await symlink(target, targetPath);
      continue;
    }

    if (!info.isFile()) continue;
    copiedBytes += info.size;
    if (copiedBytes > MAX_UNTRACKED_BYTES) {
      throw new BridgeError(
        "untracked_files_too_large",
        `Untracked files exceed the ${Math.round(MAX_UNTRACKED_BYTES / 1024 / 1024)} MB snapshot limit.`,
        "Ignore generated assets or commit only the files Opus needs before delegating.",
      );
    }
    await copyFile(sourcePath, targetPath);
    await chmod(targetPath, info.mode & 0o777);
  }
}

async function assertNoExternalSymlinks(
  worktreePath: string,
): Promise<void> {
  const result = await runGit(
    [
      "-C",
      worktreePath,
      "ls-files",
      "--cached",
      "--others",
      "--exclude-standard",
      "-z",
    ],
    { maxBytes: 32 * 1024 * 1024 },
  );
  const relativePaths = result.stdout.toString("utf8").split("\0").filter(Boolean);
  if (relativePaths.length > MAX_TRACKED_FILES) {
    throw new BridgeError(
      "too_many_snapshot_files",
      `The isolated snapshot has ${relativePaths.length} files; the limit is ${MAX_TRACKED_FILES}.`,
      "Delegate against a narrower repository or remove generated files.",
    );
  }

  for (const relativePath of relativePaths) {
    assertSafeRelative(relativePath);
    const candidate = path.join(worktreePath, relativePath);
    let info;
    try {
      info = await lstat(candidate);
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") continue;
      throw error;
    }
    if (!info.isSymbolicLink()) continue;
    const target = await readlink(candidate);
    const resolvedTarget = path.resolve(path.dirname(candidate), target);
    const relativeTarget = path.relative(worktreePath, resolvedTarget);
    if (
      relativeTarget === ".." ||
      relativeTarget.startsWith(`..${path.sep}`) ||
      path.isAbsolute(relativeTarget)
    ) {
      throw new BridgeError(
        "external_worktree_symlink",
        `Snapshot symlink points outside the isolated worktree: ${relativePath}`,
        "Remove or replace the external symlink before delegating.",
      );
    }
  }
}

async function removeIncompleteWorktree(
  sourceRoot: string,
  worktreePath: string,
): Promise<void> {
  try {
    await runGit(["-C", sourceRoot, "worktree", "remove", "--force", worktreePath]);
  } catch {
    // Keep the original actionable error. `git worktree prune` can recover a stale entry.
  }
}

export async function createIsolatedWorktree(
  sourceCandidate: string,
  stateDir: string,
  workspaceId: string,
): Promise<IsolatedWorktree> {
  const sourceCwd = await realpath(sourceCandidate);
  const rootResult = await runGit(
    ["-C", sourceCwd, "rev-parse", "--show-toplevel"],
    { allowExitCodes: [0, 128] },
  );
  const sourceRoot = rootResult.stdout.toString("utf8").trim();
  if (rootResult.exitCode !== 0 || !sourceRoot) {
    throw new BridgeError(
      "git_repository_required",
      "isolated-worktree access requires a Git repository.",
      "Use read-only or no-filesystem delegation for non-Git work.",
    );
  }

  const relativeCwd = path.relative(sourceRoot, sourceCwd) || ".";
  if (relativeCwd.startsWith(`..${path.sep}`) || path.isAbsolute(relativeCwd)) {
    throw new BridgeError(
      "cwd_outside_repository",
      "The requested working directory is outside the resolved Git repository.",
      "Pass a directory inside the repository.",
    );
  }

  const worktreesRoot = path.join(stateDir, "worktrees");
  const worktreePath = path.join(worktreesRoot, workspaceId);
  await mkdir(worktreesRoot, { recursive: true, mode: 0o700 });
  const sourceEpochBefore = await captureGitSourceEpoch(sourceRoot);

  let created = false;
  try {
    await runGit([
      "-C",
      sourceRoot,
      "worktree",
      "add",
      "--detach",
      worktreePath,
      "HEAD",
    ]);
    created = true;

    const stagedPatch = (
      await runGit(["-C", sourceRoot, "diff", "--binary", "--cached", "HEAD", "--"])
    ).stdout;
    if (stagedPatch.length) {
      await runGit(
        [
          "-C",
          worktreePath,
          "apply",
          "--index",
          "--whitespace=nowarn",
          "--binary",
          "-",
        ],
        { stdin: stagedPatch },
      );
    }
    const unstagedPatch = (
      await runGit(["-C", sourceRoot, "diff", "--binary", "--"])
    ).stdout;
    if (unstagedPatch.length) {
      await runGit(
        ["-C", worktreePath, "apply", "--whitespace=nowarn", "--binary", "-"],
        { stdin: unstagedPatch },
      );
    }
    await copyUntrackedFiles(sourceRoot, worktreePath);
    await assertNoExternalSymlinks(worktreePath);

    // ponytail: bind the copied snapshot to the final source epoch so an
    // A->B->A revert mid-copy cannot smuggle B into the accepted snapshot.
    const snapshotEpoch = await captureGitSourceEpoch(worktreePath);
    const sourceEpochAfter = await captureGitSourceEpoch(sourceRoot);
    if (sourceEpochBefore !== sourceEpochAfter || snapshotEpoch !== sourceEpochAfter) {
      throw new BridgeError(
        "source_changed_during_snapshot",
        "The source working tree changed while the isolated snapshot was being created.",
        "Wait for concurrent edits to stop, then retry the delegation.",
      );
    }

    await runGit(["-C", worktreePath, "add", "-A"]);
    await runGit([
      "-C",
      worktreePath,
      "-c",
      "user.name=Sol Opus Bridge",
      "-c",
      "user.email=local@invalid",
      "commit",
      "--allow-empty",
      "--no-verify",
      "--no-gpg-sign",
      "-m",
      "Temporary baseline for Sol Opus delegation",
    ]);
    const baselineCommit = (
      await runGit(["-C", worktreePath, "rev-parse", "HEAD"])
    ).stdout
      .toString("utf8")
      .trim();
    const commonResult = await runGit([
      "-C",
      worktreePath,
      "rev-parse",
      "--path-format=absolute",
      "--git-common-dir",
    ]);
    const gitCommonDir = commonResult.stdout.toString("utf8").trim();
    const targetCwd =
      relativeCwd === "." ? worktreePath : path.join(worktreePath, relativeCwd);
    await realpath(targetCwd);

    return {
      workspaceId,
      sourceRoot,
      sourceCwd,
      path: worktreePath,
      cwd: targetCwd,
      baselineCommit,
      gitCommonDir,
    };
  } catch (error) {
    if (created) await removeIncompleteWorktree(sourceRoot, worktreePath);
    throw error;
  }
}

async function updateHashForUntracked(
  hash: ReturnType<typeof createHash>,
  worktreePath: string,
  files: string[],
): Promise<void> {
  let totalBytes = 0;
  for (const relativePath of files) {
    assertSafeRelative(relativePath);
    const filePath = path.join(worktreePath, relativePath);
    const info = await lstat(filePath);
    hash.update(`\0untracked:${relativePath}:${info.mode}\0`, "utf8");
    if (info.isSymbolicLink()) {
      hash.update(await readlink(filePath), "utf8");
      continue;
    }
    if (!info.isFile()) continue;
    totalBytes += info.size;
    if (totalBytes > MAX_UNTRACKED_BYTES) {
      throw new BridgeError(
        "worktree_diff_too_large",
        "Untracked worktree output exceeds the fingerprint limit.",
        "Ask Opus to produce a smaller change and retry.",
      );
    }
    hash.update(await readFile(filePath));
  }
}

export async function captureGitSourceEpoch(
  sourceRoot: string,
): Promise<string> {
  const head = (
    await runGit(["-C", sourceRoot, "rev-parse", "HEAD"])
  ).stdout
    .toString("utf8")
    .trim();
  const trackedDelta = (
    await runGit(["-C", sourceRoot, "diff", "--binary", "HEAD", "--"])
  ).stdout;
  const untrackedFiles = (
    await runGit(
      ["-C", sourceRoot, "ls-files", "--others", "--exclude-standard", "-z"],
      { maxBytes: 16 * 1024 * 1024 },
    )
  ).stdout
    .toString("utf8")
    .split("\0")
    .filter(Boolean)
    // ponytail: sorted so the epoch is independent of filesystem read order
    .sort();

  const hash = createHash("sha256");
  hash.update("delegate-to-opus-source-epoch-v1\0", "utf8");
  hash.update(head, "utf8");
  hash.update("\0tracked\0", "utf8");
  hash.update(trackedDelta);
  await updateHashForUntracked(hash, sourceRoot, untrackedFiles);
  return hash.digest("hex");
}

function assertManagedWorktreePath(worktreePath: string, stateDir: string): void {
  const expectedRoot = path.resolve(stateDir, "worktrees");
  const resolved = path.resolve(worktreePath);
  const relative = path.relative(expectedRoot, resolved);
  if (!relative || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new BridgeError(
      "unmanaged_worktree",
      `Refusing to manage a worktree outside ${expectedRoot}.`,
      "Use the exact worktree returned by delegate_to_opus.",
    );
  }
}

export async function inspectIsolatedWorktree(
  worktreeCandidate: string,
  cwdCandidate: string,
  stateDir: string,
  baselineCommit: string,
): Promise<WorktreeSnapshot> {
  assertManagedWorktreePath(worktreeCandidate, stateDir);
  const worktreePath = await realpath(worktreeCandidate);
  const cwd = await realpath(cwdCandidate);
  const relativeCwd = path.relative(worktreePath, cwd);
  if (relativeCwd.startsWith(`..${path.sep}`) || path.isAbsolute(relativeCwd)) {
    throw new BridgeError(
      "worktree_cwd_mismatch",
      "The recorded working directory is outside the managed worktree.",
      "Do not reuse a session with a different working directory.",
    );
  }

  await runGit([
    "-C",
    worktreePath,
    "cat-file",
    "-e",
    `${baselineCommit}^{commit}`,
  ]);
  await assertNoExternalSymlinks(worktreePath);
  const trackedFiles = (
    await runGit([
      "-C",
      worktreePath,
      "diff",
      "--name-only",
      "-z",
      "--no-ext-diff",
      baselineCommit,
      "--",
    ])
  ).stdout
    .toString("utf8")
    .split("\0")
    .filter(Boolean);
  const untrackedFiles = (
    await runGit([
      "-C",
      worktreePath,
      "ls-files",
      "--others",
      "--exclude-standard",
      "-z",
    ])
  ).stdout
    .toString("utf8")
    .split("\0")
    .filter(Boolean);
  const trackedDiff = (
    await runGit([
      "-C",
      worktreePath,
      "diff",
      "--binary",
      "--no-ext-diff",
      baselineCommit,
      "--",
    ])
  ).stdout;
  const hash = createHash("sha256");
  hash.update("delegate-to-opus-worktree-v1\0", "utf8");
  hash.update(baselineCommit, "utf8");
  hash.update("\0", "utf8");
  hash.update(trackedDiff);
  await updateHashForUntracked(hash, worktreePath, untrackedFiles);

  const stat = (
    await runGit([
      "-C",
      worktreePath,
      "diff",
      "--stat",
      "--no-ext-diff",
      baselineCommit,
      "--",
    ])
  ).stdout
    .toString("utf8")
    .trim();
  const untrackedSummary = untrackedFiles.length
    ? `${untrackedFiles.length} untracked file(s)`
    : "";

  return {
    path: worktreePath,
    cwd,
    baselineCommit,
    changedFiles: [...new Set([...trackedFiles, ...untrackedFiles])].sort(),
    diffStat: [stat, untrackedSummary].filter(Boolean).join("\n"),
    diffSha256: hash.digest("hex"),
  };
}

export async function removeIsolatedWorktree(
  worktreePath: string,
  cwd: string,
  stateDir: string,
  baselineCommit: string,
  expectedDiffSha256: string,
): Promise<WorktreeSnapshot> {
  const snapshot = await inspectIsolatedWorktree(
    worktreePath,
    cwd,
    stateDir,
    baselineCommit,
  );
  if (snapshot.diffSha256 !== expectedDiffSha256) {
    throw new BridgeError(
      "worktree_diff_changed",
      "The worktree changed after Sol reviewed it; the supplied diff fingerprint no longer matches.",
      "Review the current diff and call finalize_opus_worktree with the new SHA-256.",
      {
        expected_diff_sha256: expectedDiffSha256,
        actual_diff_sha256: snapshot.diffSha256,
      },
    );
  }

  const commonResult = await runGit([
    "-C",
    snapshot.path,
    "rev-parse",
    "--path-format=absolute",
    "--git-common-dir",
  ]);
  const gitCommonDir = commonResult.stdout.toString("utf8").trim();
  await runGit([
    "--git-dir",
    gitCommonDir,
    "worktree",
    "remove",
    "--force",
    snapshot.path,
  ]);
  await runGit(["--git-dir", gitCommonDir, "worktree", "prune"]);
  return snapshot;
}
