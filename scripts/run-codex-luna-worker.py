#!/usr/bin/env python3
"""Run and attest one exact native Codex Luna Worker dispatch."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


MODEL = "gpt-5.6-luna"
CODEX_VERSION = "0.148.0"
RUNNER_VERSION = "orch-native-luna-v2"
CANONICAL_CODEX_BIN = Path("/Users/mshkurat/.hermes/node/bin/codex")
REASONING_EFFORTS = {"low", "medium", "high", "xhigh", "max"}
PROVIDER_OVERRIDE_ENV = {
    "OPENAI_API_KEY", "OPENAI_API_BASE", "OPENAI_BASE_URL", "OPENAI_ORG_ID",
    "OPENAI_ORGANIZATION", "OPENAI_PROJECT_ID", "AZURE_OPENAI_API_KEY",
    "AZURE_OPENAI_ENDPOINT", "CODEX_API_KEY", "CODEX_MODEL",
    "CODEX_OSS_PROVIDER", "OLLAMA_HOST", "LMSTUDIO_BASE_URL",
}


class RunnerError(ValueError):
    pass


def scrub_environment(environment):
    return {
        key: value for key, value in environment.items()
        if key not in PROVIDER_OVERRIDE_ENV
    }


def codex_command(codex_bin, workspace, schema, result, effort):
    if effort not in REASONING_EFFORTS:
        raise RunnerError("unsupported Luna reasoning effort")
    return [
        str(codex_bin), "exec",
        "--model", MODEL,
        "--config", f'model_reasoning_effort="{effort}"',
        "--config", 'approval_policy="never"',
        "--sandbox", "read-only",
        "--ignore-user-config",
        "--ignore-rules",
        "--output-schema", str(schema),
        "--output-last-message", str(result),
        "--json",
        "--cd", str(workspace),
        "--skip-git-repo-check",
        "-",
    ]


def _sha256_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def _canonical_digest(value):
    encoded = json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    ).encode()
    return hashlib.sha256(encoded).hexdigest()


def _require_sha256(value, name):
    if (not isinstance(value, str) or len(value) != 64
            or any(char not in "0123456789abcdef" for char in value)):
        raise RunnerError(f"{name} must be a lowercase SHA-256 digest")
    return value


def _snapshot(root):
    return [
        (str(path.relative_to(root)), "dir" if path.is_dir() else _sha256_file(path))
        for path in sorted(Path(root).rglob("*"))
    ]


def _checked(run_command, command, **kwargs):
    try:
        completed = run_command(command, **kwargs)
    except subprocess.TimeoutExpired as exc:
        raise RunnerError(f"command timed out after {exc.timeout}s") from exc
    if completed.returncode != 0:
        raise RunnerError(
            f"command failed with exit {completed.returncode}; stderr sha256="
            f"{hashlib.sha256(completed.stderr.encode()).hexdigest()}"
        )
    return completed


def _write_receipt(path, receipt):
    destination = Path(path)
    if destination.exists():
        raise RunnerError("receipt path already exists; use a fresh dispatch path")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(
        "w", encoding="utf-8", dir=destination.parent, delete=False
    ) as handle:
        json.dump(receipt, handle, ensure_ascii=False, indent=2, sort_keys=True)
        handle.write("\n")
        temporary = Path(handle.name)
    os.replace(temporary, destination)


def run_dispatch(args, run_command=subprocess.run):
    files = {
        "packet": Path(args.packet).resolve(),
        "context": Path(args.context).resolve(),
        "gate_bundle": Path(args.gate_bundle).resolve(),
        "prompt": Path(args.prompt).resolve(),
        "output_schema": Path(args.output_schema).resolve(),
    }
    skills = [Path(path).resolve() for path in args.skill]
    if not skills:
        raise RunnerError("at least one frozen skill is required")
    for name, path in [*files.items(), *[("skill", path) for path in skills]]:
        if not path.is_file():
            raise RunnerError(f"{name} file does not exist: {path}")
    for name in ("packet", "gate_bundle", "output_schema"):
        value = json.loads(files[name].read_text(encoding="utf-8"))
        if not isinstance(value, dict):
            raise RunnerError(f"{name} must be a JSON object")
    task_prompt = files["prompt"].read_text(encoding="utf-8")
    packet_text = files["packet"].read_text(encoding="utf-8")
    context_text = files["context"].read_text(encoding="utf-8")
    skill_texts = [path.read_text(encoding="utf-8") for path in skills]
    if (not task_prompt.strip() or not context_text.strip()
            or any(not text.strip() for text in skill_texts)):
        raise RunnerError("prompt and context must be non-empty")
    prompt = "\n\n".join([
        task_prompt,
        "# Frozen Work Packet\n" + packet_text,
        "# Frozen context\n" + context_text,
        *(
            f"# Frozen skill contract {index + 1}\n{text}"
            for index, text in enumerate(skill_texts)
        ),
    ])
    parent_digest = _require_sha256(
        args.parent_packet_digest, "parent_packet_digest")
    if args.timeout_s <= 0:
        raise RunnerError("timeout_s must be positive")

    environment = scrub_environment(os.environ)
    scrubbed_keys = sorted(PROVIDER_OVERRIDE_ENV.intersection(os.environ))
    common = {
        "capture_output": True, "text": True, "timeout": args.timeout_s,
        "env": environment,
    }
    version = _checked(
        run_command, [args.codex_bin, "--version"], **common).stdout.strip()
    if version != f"codex-cli {CODEX_VERSION}":
        raise RunnerError(
            f"codex version is {version!r}, expected 'codex-cli {CODEX_VERSION}'")
    login_result = _checked(
        run_command, [args.codex_bin, "login", "status"], **common)
    login_lines = [
        text.strip() for text in (login_result.stdout, login_result.stderr)
        if text.strip()
    ]
    if login_lines != ["Logged in using ChatGPT"]:
        raise RunnerError("Codex is not authenticated through ChatGPT")

    bindings = {
        "packet_digest": _sha256_file(files["packet"]),
        "context_digest": _sha256_file(files["context"]),
        "skill_digest": _canonical_digest([_sha256_file(path) for path in skills]),
        "gate_bundle_digest": _sha256_file(files["gate_bundle"]),
        "prompt_digest": _sha256_file(files["prompt"]),
        "effective_prompt_digest": hashlib.sha256(prompt.encode()).hexdigest(),
        "output_schema_digest": _sha256_file(files["output_schema"]),
        "parent_packet_digest": parent_digest,
    }
    sessions_root = Path(args.sessions_root).resolve()
    with tempfile.TemporaryDirectory(prefix="orch-luna-cell-") as workspace_name:
        with tempfile.TemporaryDirectory(prefix="orch-luna-control-") as control_name:
            workspace = Path(workspace_name)
            control = Path(control_name)
            before = _snapshot(workspace)
            result_path = control / "result.json"
            command = codex_command(
                args.codex_bin, workspace, files["output_schema"], result_path,
                args.reasoning)
            completed = _checked(
                run_command, command, input=prompt, **common)
            exec_evidence = parse_exec_events(completed.stdout)
            if not result_path.is_file():
                raise RunnerError("Codex did not write its structured final result")
            result = json.loads(result_path.read_text(encoding="utf-8"))
            if not isinstance(result, dict):
                raise RunnerError("structured final result must be a JSON object")
            try:
                streamed_result = json.loads(exec_evidence["last_agent_message"])
            except json.JSONDecodeError as exc:
                raise RunnerError("streamed final result is not JSON") from exc
            if streamed_result != result:
                raise RunnerError("streamed and persisted final results differ")
            matches = list(sessions_root.rglob(
                f"rollout-*-{exec_evidence['thread_id']}.jsonl"))
            if len(matches) != 1:
                raise RunnerError("dispatch does not resolve to exactly one durable rollout")
            rollout = attest_rollout(
                matches[0], exec_evidence["thread_id"], workspace, args.reasoning)
            if _snapshot(workspace) != before:
                raise RunnerError("Luna changed the disposable read-only Worker cell")

    receipt = {
        "schema_version": 1,
        "runner_version": RUNNER_VERSION,
        "status": "attested",
        "dispatch": {
            "thread_id": exec_evidence["thread_id"],
            "model": MODEL,
            "reasoning_effort": args.reasoning,
            "cli_version": CODEX_VERSION,
            "auth_route": "chatgpt",
            "model_provider": rollout["model_provider"],
            "sandbox": rollout["sandbox"],
            "approval_policy": rollout["approval_policy"],
        },
        "bindings": bindings,
        "evidence": {
            "rollout_path": str(matches[0].resolve()),
            "rollout_sha256": rollout["rollout_sha256"],
            "stdout_sha256": hashlib.sha256(completed.stdout.encode()).hexdigest(),
            "stderr_sha256": hashlib.sha256(completed.stderr.encode()).hexdigest(),
            "provider_override_keys_scrubbed": scrubbed_keys,
            "workspace_unchanged": True,
            "usage": rollout["usage"],
            "terminal_usage": exec_evidence["usage"],
            "credits": rollout["credits"],
        },
        "result": result,
    }
    _write_receipt(args.receipt, receipt)
    return receipt


def _read_events(path):
    events = []
    for number, line in enumerate(Path(path).read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        try:
            event = json.loads(line)
        except json.JSONDecodeError as exc:
            raise RunnerError(f"malformed rollout line {number}: {exc}") from exc
        if not isinstance(event, dict):
            raise RunnerError(f"rollout line {number} is not an object")
        events.append(event)
    return events


def parse_exec_events(stdout):
    events = []
    for number, line in enumerate(stdout.splitlines(), 1):
        if not line.strip():
            continue
        try:
            event = json.loads(line)
        except json.JSONDecodeError as exc:
            raise RunnerError(f"malformed codex JSONL line {number}: {exc}") from exc
        if not isinstance(event, dict):
            raise RunnerError(f"codex JSONL line {number} is not an object")
        events.append(event)
    thread_ids = {
        event.get("thread_id") for event in events
        if event.get("type") == "thread.started" and event.get("thread_id")
    }
    completed = [event for event in events if event.get("type") == "turn.completed"]
    if len(thread_ids) != 1 or len(completed) != 1:
        raise RunnerError("codex JSONL lacks one dispatch identity or terminal turn")
    if any(event.get("type") in {"turn.failed", "error"} for event in events):
        raise RunnerError("codex JSONL contains a failed turn")
    usage = completed[0].get("usage")
    if (not isinstance(usage, dict)
            or any(isinstance(value, bool) or not isinstance(value, int) or value < 0
                   for value in usage.values())):
        raise RunnerError("codex terminal usage is missing or invalid")
    messages = [
        event["item"].get("text") for event in events
        if event.get("type") == "item.completed"
        and event.get("item", {}).get("type") == "agent_message"
        and isinstance(event["item"].get("text"), str)
    ]
    if not messages:
        raise RunnerError("codex JSONL has no final agent message")
    return {
        "thread_id": next(iter(thread_ids)),
        "terminal": True,
        "usage": usage,
        "last_agent_message": messages[-1],
    }


def attest_rollout(path, thread_id, workspace, effort, expected_cli_version=CODEX_VERSION):
    events = _read_events(path)
    try:
        metadata = next(
            event["payload"] for event in events
            if event.get("type") == "session_meta"
            and event.get("payload", {}).get("id") == thread_id
        )
        context = next(
            event["payload"] for event in reversed(events)
            if event.get("type") == "turn_context"
        )
        token_event = next(
            event["payload"] for event in reversed(events)
            if event.get("type") == "event_msg"
            and event.get("payload", {}).get("type") == "token_count"
            and isinstance(event.get("payload", {}).get("rate_limits", {}).get("credits"), dict)
        )
    except (KeyError, StopIteration, TypeError) as exc:
        raise RunnerError("rollout lacks durable identity, context, usage, or credit evidence") from exc
    expected = {
        "cli_version": expected_cli_version,
        "model_provider": "openai",
    }
    for field, value in expected.items():
        if metadata.get(field) != value:
            raise RunnerError(f"rollout {field} is {metadata.get(field)!r}, expected {value!r}")
    if (not isinstance(metadata.get("cwd"), str)
            or Path(metadata["cwd"]).resolve() != Path(workspace).resolve()):
        raise RunnerError("rollout cwd is not the disposable Worker cell")
    context_expected = {
        "model": MODEL,
        "effort": effort,
        "approval_policy": "never",
    }
    for field, value in context_expected.items():
        if context.get(field) != value:
            raise RunnerError(f"rollout {field} is {context.get(field)!r}, expected {value!r}")
    if context.get("sandbox_policy", {}).get("type") != "read-only":
        raise RunnerError("rollout sandbox is not read-only")
    if not any(
        event.get("type") == "event_msg"
        and event.get("payload", {}).get("type") == "task_complete"
        for event in events
    ):
        raise RunnerError("rollout has no terminal task_complete event")
    usage = token_event.get("info", {}).get("total_token_usage")
    if (not isinstance(usage, dict)
            or any(isinstance(value, bool) or not isinstance(value, int) or value < 0
                   for value in usage.values())
            or not {"input_tokens", "output_tokens", "total_tokens"}.issubset(usage)):
        raise RunnerError("rollout token usage is missing or invalid")
    credits = token_event["rate_limits"]["credits"]
    if (credits.get("has_credits") is not False
            or credits.get("unlimited") is not False
            or credits.get("balance") != "0"):
        raise RunnerError("rollout usage credits are enabled, nonzero, or unknown")
    return {
        "thread_id": thread_id,
        "cli_version": metadata["cli_version"],
        "model_provider": metadata["model_provider"],
        "model": context["model"],
        "reasoning_effort": context["effort"],
        "sandbox": context["sandbox_policy"]["type"],
        "approval_policy": context["approval_policy"],
        "usage": usage,
        "credits": credits,
        "rollout_sha256": hashlib.sha256(Path(path).read_bytes()).hexdigest(),
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--packet", required=True)
    parser.add_argument("--context", required=True)
    parser.add_argument("--skill", action="append", required=True)
    parser.add_argument("--gate-bundle", required=True)
    parser.add_argument("--prompt", required=True)
    parser.add_argument("--output-schema", required=True)
    parser.add_argument("--parent-packet-digest", required=True)
    parser.add_argument("--receipt", required=True)
    parser.add_argument("--reasoning", choices=sorted(REASONING_EFFORTS), required=True)
    parser.add_argument("--timeout-s", type=int, default=300)
    parser.add_argument("--sessions-root")
    parser.add_argument("--codex-bin")
    args = parser.parse_args(argv)
    args.codex_bin = args.codex_bin or (
        str(CANONICAL_CODEX_BIN)
        if CANONICAL_CODEX_BIN.is_file() else shutil.which("codex")
    )
    if not args.codex_bin:
        print("luna-runner: codex executable not found", file=sys.stderr)
        return 1
    if not args.sessions_root:
        codex_root = Path(os.environ.get("CODEX_HOME", Path.home() / ".codex"))
        args.sessions_root = str(codex_root / "sessions")
    try:
        receipt = run_dispatch(args)
    except (OSError, RunnerError, json.JSONDecodeError) as exc:
        print(f"luna-runner: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(receipt, ensure_ascii=False, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
