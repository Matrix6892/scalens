#!/usr/bin/env node

import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const ALLOWED_PROVIDERS = new Set(["openrouter", "opencode-go"]);
const MAX_AUTH_BYTES = 1_000_000;

function fail(message) {
  process.stderr.write(`opencode-auth-key: ${message}\n`);
  process.exit(1);
}

function parseArgs(argv) {
  let provider;
  let authFile = path.join(os.homedir(), ".local", "share", "opencode", "auth.json");
  for (let index = 0; index < argv.length; index += 1) {
    const argument = argv[index];
    if (argument === "--provider" && index + 1 < argv.length) {
      provider = argv[index + 1];
      index += 1;
    } else if (argument === "--auth-file" && index + 1 < argv.length) {
      authFile = argv[index + 1];
      index += 1;
    } else {
      fail("usage: read-opencode-provider-key.mjs --provider NAME [--auth-file FILE]");
    }
  }
  if (!ALLOWED_PROVIDERS.has(provider)) fail("provider is not allowlisted");
  return { provider, authFile };
}

function main() {
  const { provider, authFile } = parseArgs(process.argv.slice(2));
  let stat;
  try {
    stat = fs.lstatSync(authFile);
  } catch {
    fail("auth file is unavailable");
  }
  if (!stat.isFile() || stat.isSymbolicLink()) fail("auth file must be a regular non-symlink file");
  if ((stat.mode & 0o077) !== 0) fail("auth file must not be group/world accessible");
  if (stat.size <= 0 || stat.size > MAX_AUTH_BYTES) fail("auth file size is invalid");
  let document;
  try {
    document = JSON.parse(fs.readFileSync(authFile, "utf8"));
  } catch {
    fail("auth file is not valid JSON");
  }
  if (document === null || Array.isArray(document) || typeof document !== "object") {
    fail("auth file root must be an object");
  }
  const entry = document[provider];
  if (entry === null || Array.isArray(entry) || typeof entry !== "object") {
    fail("provider credential is missing");
  }
  if (Object.keys(entry).sort().join(",") !== "key,type") {
    fail("provider credential shape is unsupported");
  }
  if (entry.type !== "api" || typeof entry.key !== "string" || entry.key.length < 16) {
    fail("provider API credential is unusable");
  }
  if (/\s/u.test(entry.key)) fail("provider API credential contains whitespace");
  process.stdout.write(entry.key);
}

main();
