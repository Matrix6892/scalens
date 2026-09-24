# Recording CLI transcripts

Record a small new fixture when `scalens harness status` says `no recorded transcript for this release`.

1. Claude Code: call the `scalens run_claude_task` MCP tool with `filesystem_access: none`, `fanout: none`, and a trivial prompt such as `Reply ok`. Copy `stdout.raw` from the invocation evidence; it contains the CLI's `--output-format stream-json` events.
2. Codex CLI: run `codex exec --json --sandbox read-only --model <latest Luna ID> -c 'model_reasoning_effort="low"' 'Reply ok'` and capture stdout. Use only a trivial prompt.
3. Scrub user names, tokens, private paths, and repository content before saving. Replace `/Users/<name>` with `/Users/fixture`. Keep the event shapes and order intact.
4. Save as `tests/fixtures/transcripts/<family>/<release>/<scenario>.jsonl`, then add its repository-relative path, SHA-256, family, release, scenario, recording date, and source command to `plugins/scalens/assets/recorded-transcripts.json`.
5. Run `cargo test --offline -j 2 --test transcript_replay` from this crate. It checks index coverage and hashes, then replays the files through the production parsers.
