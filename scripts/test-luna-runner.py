#!/usr/bin/env python3
"""Deterministic self-check for native Luna rollout attestation."""

import importlib.util
import json
import tempfile
from argparse import Namespace
from pathlib import Path
from types import SimpleNamespace


RUNNER = Path(__file__).with_name("run-codex-luna-worker.py")
spec = importlib.util.spec_from_file_location("luna_runner", RUNNER)
luna = importlib.util.module_from_spec(spec)
spec.loader.exec_module(luna)


thread_id = "01a02014-606b-7863-80ed-5d2c81c0ed41"
with tempfile.TemporaryDirectory() as tmp:
    workspace = Path(tmp) / "cell"
    workspace.mkdir()
    rollout = Path(tmp) / ("rollout-2026-08-20T12-00-00-" + thread_id + ".jsonl")
    events = [
        {"type": "session_meta", "payload": {
            "id": thread_id, "cli_version": "0.148.0", "cwd": str(workspace),
            "model_provider": "openai",
        }},
        {"type": "turn_context", "payload": {
            "model": "gpt-5.6-luna", "effort": "medium",
            "approval_policy": "never", "sandbox_policy": {"type": "read-only"},
        }},
        {"type": "event_msg", "payload": {
            "type": "token_count",
            "info": {"total_token_usage": {
                "input_tokens": 10, "cached_input_tokens": 2,
                "output_tokens": 3, "reasoning_output_tokens": 1,
                "total_tokens": 13,
            }},
            "rate_limits": {"credits": {
                "has_credits": False, "unlimited": False, "balance": "0",
            }},
        }},
        {"type": "event_msg", "payload": {"type": "task_complete"}},
    ]
    rollout.write_text("".join(json.dumps(event) + "\n" for event in events))
    attested = luna.attest_rollout(
        rollout, thread_id, workspace, "medium", expected_cli_version="0.148.0")
    assert attested["model"] == "gpt-5.6-luna"
    assert attested["sandbox"] == "read-only"
    assert attested["usage"]["total_tokens"] == 13
    assert attested["credits"]["has_credits"] is False

    events[2]["payload"]["rate_limits"]["credits"]["has_credits"] = True
    rollout.write_text("".join(json.dumps(event) + "\n" for event in events))
    try:
        luna.attest_rollout(
            rollout, thread_id, workspace, "medium", expected_cli_version="0.148.0")
    except luna.RunnerError:
        usage_credits_rejected = True
    else:
        usage_credits_rejected = False
    assert usage_credits_rejected
    events[2]["payload"]["rate_limits"]["credits"]["has_credits"] = False

    exec_attested = luna.parse_exec_events("\n".join([
        json.dumps({"type": "thread.started", "thread_id": thread_id}),
        json.dumps({"type": "turn.started"}),
        json.dumps({"type": "item.completed", "item": {
            "type": "agent_message", "text": '{"status":"ok"}',
        }}),
        json.dumps({"type": "turn.completed", "usage": {
            "input_tokens": 10, "cached_input_tokens": 2, "output_tokens": 3,
        }}),
    ]))
    assert exec_attested["thread_id"] == thread_id
    assert exec_attested["terminal"] is True

    command = luna.codex_command(
        "/usr/local/bin/codex", workspace, Path(tmp) / "schema.json",
        Path(tmp) / "result.json", "medium")
    assert command[command.index("--model") + 1] == "gpt-5.6-luna"
    assert command[command.index("--sandbox") + 1] == "read-only"
    assert "--ignore-user-config" in command and "--ephemeral" not in command
    assert 'model_reasoning_effort="medium"' in command
    clean_env = luna.scrub_environment({
        "PATH": "/bin", "CODEX_HOME": "/auth", "OPENAI_API_KEY": "secret",
        "OPENAI_BASE_URL": "https://override.invalid",
    })
    assert clean_env == {"PATH": "/bin", "CODEX_HOME": "/auth"}

    events[1]["payload"]["model"] = "gpt-5.6-sol"
    rollout.write_text("".join(json.dumps(event) + "\n" for event in events))
    try:
        luna.attest_rollout(
            rollout, thread_id, workspace, "medium", expected_cli_version="0.148.0")
    except luna.RunnerError:
        wrong_model_rejected = True
    else:
        wrong_model_rejected = False
    assert wrong_model_rejected

    packet = Path(tmp) / "packet.json"
    context = Path(tmp) / "context.md"
    skill = Path(tmp) / "SKILL.md"
    gates = Path(tmp) / "gates.json"
    prompt = Path(tmp) / "prompt.md"
    schema = Path(tmp) / "schema.json"
    receipt = Path(tmp) / "receipt.json"
    sessions = Path(tmp) / "sessions"
    packet.write_text('{"packet_id":"bound-visible"}')
    context.write_text("frozen context")
    skill.write_text("frozen skill")
    gates.write_text("{}")
    prompt.write_text("Return the identity result only.")
    schema.write_text(json.dumps({"type": "object"}))

    exec_inputs = []

    def fake_run(command, **kwargs):
        if command[1:] == ["--version"]:
            return SimpleNamespace(returncode=0, stdout="codex-cli 0.148.0\n", stderr="")
        if command[1:] == ["login", "status"]:
            return SimpleNamespace(returncode=0, stdout="", stderr="Logged in using ChatGPT\n")
        workspace_path = Path(command[command.index("--cd") + 1])
        exec_inputs.append(kwargs["input"])
        result_path = Path(command[command.index("--output-last-message") + 1])
        result_path.write_text('{"status":"ok"}\n')
        rollout_dir = sessions / "2026" / "08" / "20"
        rollout_dir.mkdir(parents=True)
        live_events = [
            {"type": "session_meta", "payload": {
                "id": thread_id, "cli_version": "0.148.0",
                "cwd": str(workspace_path), "model_provider": "openai",
            }},
            {"type": "turn_context", "payload": {
                "model": "gpt-5.6-luna", "effort": "medium",
                "approval_policy": "never", "sandbox_policy": {"type": "read-only"},
            }},
            events[2], events[3],
        ]
        live_rollout = rollout_dir / ("rollout-2026-08-20T12-00-00-" + thread_id + ".jsonl")
        live_rollout.write_text("".join(json.dumps(event) + "\n" for event in live_events))
        stdout = "\n".join([
            json.dumps({"type": "thread.started", "thread_id": thread_id}),
            json.dumps({"type": "turn.started"}),
            json.dumps({"type": "item.completed", "item": {
                "type": "agent_message", "text": '{"status":"ok"}',
            }}),
            json.dumps({"type": "turn.completed", "usage": {
                "input_tokens": 10, "cached_input_tokens": 2, "output_tokens": 3,
            }}),
        ])
        return SimpleNamespace(returncode=0, stdout=stdout, stderr="")

    dispatch = luna.run_dispatch(Namespace(
        packet=str(packet), context=str(context), skill=[str(skill)],
        gate_bundle=str(gates), prompt=str(prompt), output_schema=str(schema),
        parent_packet_digest="f" * 64, receipt=str(receipt), reasoning="medium",
        sessions_root=str(sessions), codex_bin="/fake/codex", timeout_s=30,
    ), run_command=fake_run)
    assert dispatch["status"] == "attested" and receipt.exists()
    assert "# Frozen Work Packet" in exec_inputs[0]
    assert '"packet_id":"bound-visible"' in exec_inputs[0]

print("LUNA RUNNER SELFCHECK: OK (1 attested + 2 rejected rollouts)")
