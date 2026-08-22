#!/usr/bin/env node

import process from "node:process";

import { captureGitSourceEpoch } from "../src/delegate-to-opus/scripts/mcp-server/dist/worktree.js";

if (process.argv.length !== 3) {
  console.error("usage: p00-source-epoch.mjs <git-worktree-root>");
  process.exit(2);
}

try {
  console.log(await captureGitSourceEpoch(process.argv[2]));
} catch (error) {
  console.error(`p00-source-epoch: ${error instanceof Error ? error.message : "unknown failure"}`);
  process.exit(2);
}
