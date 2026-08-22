#!/usr/bin/env node

import process from "node:process";

import { createIsolatedWorktree } from "../src/delegate-to-opus/scripts/mcp-server/dist/worktree.js";

const [sourceRepo, stateDir, workspaceId] = process.argv.slice(2);
const workspaceIdPattern =
  /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

if (process.argv.length !== 5 || !workspaceIdPattern.test(workspaceId)) {
  console.error("usage: p00-snapshot.mjs <source-repo> <state-dir> <workspace-uuid>");
  process.exitCode = 2;
} else {
  console.log(JSON.stringify(await createIsolatedWorktree(sourceRepo, stateDir, workspaceId)));
}
