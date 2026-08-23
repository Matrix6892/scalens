#!/usr/bin/env python3
"""Deterministic self-check for OpenCode durable result recovery."""

import hashlib
import importlib.util
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from types import SimpleNamespace


SCRIPTS = Path(__file__).parent
RUNNER = SCRIPTS / "run-opencode-durable.py"

spec = importlib.util.spec_from_file_location("opencode_durable", RUNNER)
durable = importlib.util.module_from_spec(spec)
spec.loader.exec_module(durable)

SENTINEL = "SENTINEL-CREDENTIAL-9f3a-do-not-leak"
SESSION = "ses_known"
TEXT = "RECOVERED EXACT TEXT"
PARTIAL_TEXT = "оборвано 🐴"

SCHEMA = """
CREATE TABLE session (
  id TEXT PRIMARY KEY,
  directory TEXT,
  title TEXT,
  time_created INTEGER,
  time_updated INTEGER
);
CREATE TABLE message (
  id TEXT PRIMARY KEY,
  session_id TEXT,
  time_created INTEGER,
  time_updated INTEGER,
  data TEXT NOT NULL
);
CREATE TABLE part (
  id TEXT PRIMARY KEY,
  message_id TEXT,
  session_id TEXT,
  time_created INTEGER,
  time_updated INTEGER,
  data TEXT NOT NULL
);
"""

FAKE_CLIENT = r'''
#!/usr/bin/env python3
import json, os, sqlite3, sys, time

argv = sys.argv[1:]
session = argv[argv.index("--session") + 1]
mode = os.environ["FAKE_MODE"]
with open(os.environ["FAKE_LOG"], "a") as handle:
    handle.write(json.dumps(argv) + "\n")
print("__SENTINEL__")
sys.stderr.write("fake child noise\n")
conn = sqlite3.connect(os.environ["FAKE_DB"])
now = 1700000000000

def answer(finish="stop", completed=now):
    return {"role": "assistant", "finish": finish,
            "time": {"created": now - 9, "completed": completed},
            "providerID": "openrouter", "modelID": "stealth/ox-alpha",
            "variant": "max", "cost": 0.0123,
            "tokens": {"input": 11, "output": 22}}

def emit(message_id, target, data, texts):
    conn.execute(
        "INSERT INTO message (id, session_id, time_created, time_updated, data)"
        " VALUES (?, ?, ?, ?, ?)",
        (message_id, target, now, now, json.dumps(data)))
    for index, text in enumerate(texts):
        conn.execute(
            "INSERT INTO part (id, message_id, session_id, time_created,"
            " time_updated, data) VALUES (?, ?, ?, ?, ?, ?)",
            (message_id + "_" + str(index), message_id, target, now, now,
             json.dumps({"type": "text", "text": text})))

if mode == "malformed_payload":
    conn.execute(
        "INSERT INTO message (id, session_id, time_created, time_updated, data)"
        " VALUES ('m_new', ?, ?, ?, '{not json')", (session, now, now))
elif mode == "broken_schema":
    conn.execute("DROP TABLE part")
elif mode == "tool_then_stop":
    emit("m_new_1", session, answer(finish="tool-calls"), ["step one"])
    emit("m_new_2", session, answer(finish="tool-calls"), ["step two"])
    emit("m_new_stop", session, answer(), ["__TEXT__"])
elif mode == "chain_no_stop":
    for suffix in ("1", "2"):
        emit("m_new_" + suffix, session, answer(finish="tool-calls"),
             ["step"])
elif mode == "stop_not_last":
    emit("m_new_1", session, answer(), ["early stop"])
    emit("m_new_2", session, answer(finish="tool-calls"), ["after stop"])
elif mode == "unknown_intermediate":
    emit("m_new_1", session, answer(finish="tool-calls"), ["step one"])
    emit("m_new_2", session, answer(finish="unknown"), ["step two"])
    emit("m_new_stop", session, answer(), ["__TEXT__"])
elif mode == "missing_finish_intermediate":
    data = answer(finish="tool-calls")
    del data["finish"]
    emit("m_new_1", session, data, ["step one"])
    emit("m_new_stop", session, answer(), ["__TEXT__"])
elif mode == "incomplete_intermediate":
    emit("m_new_1", session, answer(finish="tool-calls", completed=None),
         ["step one"])
    emit("m_new_stop", session, answer(), ["__TEXT__"])
elif mode == "post_launch_busy":
    emit("m_new", session, answer(), ["__TEXT__"])
elif mode == "two_new":
    for suffix in ("a", "b"):
        emit("m_new_" + suffix, session, answer(), ["chunk"])
elif mode == "unknown_finish":
    emit("m_new", session, answer(finish="unknown"), ["text"])
elif mode == "length":
    emit("m_new", session, answer(finish="length"), ["__PARTIAL__"])
elif mode == "empty_text":
    emit("m_new", session, answer(), [""])
elif mode == "no_completion":
    emit("m_new", session, answer(completed=None), ["text"])
elif mode == "wrong_session":
    emit("m_new", "ses_other", answer(), ["WRONG SESSION TEXT"])
elif mode == "wrong_model":
    data = answer()
    data["modelID"] = "stealth/other-model"
    emit("m_new", session, data, ["text"])
elif mode == "wrong_variant":
    data = answer()
    data["variant"] = "high"
    emit("m_new", session, data, ["text"])
elif mode == "missing_identity" or mode == "missing_identity_unpinned":
    data = answer()
    del data["providerID"]
    del data["modelID"]
    emit("m_new", session, data, ["text"])
elif mode == "partial_tokens":
    data = answer()
    data["tokens"] = {"input": 11}
    emit("m_new", session, data, ["text"])
elif mode == "empty_tokens":
    data = answer()
    data["tokens"] = {}
    emit("m_new", session, data, ["text"])
elif mode == "bool_tokens":
    data = answer()
    data["tokens"] = {"output": True}
    emit("m_new", session, data, ["text"])
elif mode == "negative_tokens":
    data = answer()
    data["tokens"] = {"input": -3, "output": 22}
    emit("m_new", session, data, ["text"])
elif mode == "nan_cost":
    data = answer()
    data["cost"] = float("nan")
    emit("m_new", session, data, ["text"])
elif mode == "inf_cost":
    data = answer()
    data["cost"] = float("inf")
    emit("m_new", session, data, ["text"])
elif mode != "no_result":
    emit("m_new", session, answer(), ["__TEXT__"])
conn.commit()
conn.close()
if mode == "post_launch_busy":
    with open(os.environ["FAKE_TRIGGER_FIFO"], "wb") as handle:
        handle.write(b"t")
    with open(os.environ["FAKE_READY_FIFO"], "rb") as handle:
        handle.read(1)
if mode == "replace_db":
    swap = os.environ["FAKE_DB"] + ".swap"
    with open(os.environ["FAKE_DB"], "rb") as source:
        with open(swap, "wb") as target:
            target.write(source.read())
    os.replace(swap, os.environ["FAKE_DB"])
if mode == "hang":
    sys.stdout.flush()
    time.sleep(300)
if mode == "descendant_hang":
    import subprocess
    subprocess.Popen([sys.executable, "-c",
        "import sys, time\n"
        "open(sys.argv[1], 'w').write('held')\n"
        "time.sleep(120)",
        os.environ["FAKE_DESC_LOG"]])
    sys.stdout.flush()
'''.replace("__SENTINEL__", SENTINEL).replace(
    "__TEXT__", TEXT).replace("__PARTIAL__", PARTIAL_TEXT)

DB_HOLDER = r'''
import sqlite3, sys

trigger, ready, release, db = sys.argv[1:5]
with open(trigger, "rb") as handle:
    handle.read(1)
conn = sqlite3.connect(db)
conn.isolation_level = None
conn.execute("BEGIN EXCLUSIVE")
with open(ready, "wb") as handle:
    handle.write(b"r")
with open(release, "rb") as handle:
    handle.read(1)
conn.execute("ROLLBACK")
conn.close()
'''.lstrip("\n")


def make_fixture(root, mode):
    case = root / ("case-" + mode)
    case.mkdir()
    db = case / "opencode.sqlite"
    conn = sqlite3.connect(db)
    conn.executescript(SCHEMA)
    conn.execute(
        "INSERT INTO session VALUES (?, ?, ?, ?, ?)",
        (SESSION, "/workspace", "known", 1, 1))
    conn.execute(
        "INSERT INTO session VALUES (?, ?, ?, ?, ?)",
        ("ses_other", "/workspace", "other", 1, 1))
    baseline = json.dumps({
        "role": "assistant", "finish": "stop",
        "time": {"created": 10, "completed": 20},
    })
    conn.execute(
        "INSERT INTO message VALUES ('m_old', ?, 30, 30, ?)",
        (SESSION, baseline))
    conn.execute(
        "INSERT INTO part VALUES ('p_old', 'm_old', ?, 30, 30, ?)",
        (SESSION, json.dumps({"type": "text", "text": "OLD ANSWER"})))
    conn.commit()
    conn.close()
    fake = case / "fake-opencode"
    fake.write_text(FAKE_CLIENT.lstrip("\n"))
    fake.chmod(0o755)
    return case, db, fake


def run_runner(case, db, fake, mode, timeout_s, extra=None, extra_env=None,
               failure_receipt=None):
    receipt = case / "receipt.json"
    log = case / "launches.log"
    environment = dict(
        os.environ, FAKE_MODE=mode, FAKE_DB=str(db), FAKE_LOG=str(log),
        FAKE_DESC_LOG=str(case / "descendant.log"))
    environment.update(extra_env or {})
    command = [
        sys.executable, str(RUNNER),
        "--opencode-bin", str(fake),
        "--db", str(db),
        "--session-id", SESSION,
        "--prompt", "Say FINAL.",
        "--receipt", str(receipt),
        "--timeout-s", str(timeout_s),
    ]
    if failure_receipt is not None:
        command.extend(["--failure-receipt", str(failure_receipt)])
    command.extend(extra or [])
    completed = subprocess.run(
        command, capture_output=True, text=True, env=environment, timeout=45)
    launches = 0
    if log.exists():
        launches = len([line for line in log.read_text().splitlines() if line])
    return completed, receipt, launches


def sha256_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


with tempfile.TemporaryDirectory(prefix="orch-opencode-durable-") as tmp:
    root = Path(tmp)

    def expect_rejection(mode, timeout_s=5, extra=None):
        case, db, fake = make_fixture(root, mode)
        completed, receipt, launches = run_runner(
            case, db, fake, mode, timeout_s, extra=extra)
        assert completed.returncode != 0, (mode, completed.stdout, completed.stderr)
        assert not receipt.exists(), mode
        assert launches == 1, (mode, launches)
        return completed

    case, db, fake = make_fixture(root, "hang")
    completed, receipt, launches = run_runner(case, db, fake, "hang", 2)
    assert completed.returncode == 0, completed.stderr
    assert launches == 1, launches
    attested = json.loads(receipt.read_text())
    assert attested["status"] == "recovered"
    assert attested["text"] == TEXT
    assert attested["session_id"] == SESSION
    assert attested["launch"]["count"] == 1
    assert attested["launch"]["outcome"] == "timeout_terminated"
    assert attested["launch"]["return_code"] < 0
    assert len(attested["launch"]["argv_sha256"]) == 64
    assert attested["recovery"]["message_id"] == "m_new"
    assert attested["recovery"]["finish"] == "stop"
    assert attested["recovery"]["provider_id"] == "openrouter"
    assert attested["recovery"]["model_id"] == "stealth/ox-alpha"
    assert attested["recovery"]["variant"] == "max"
    assert attested["recovery"]["tokens"] == {"input": 11, "output": 22}
    assert attested["recovery"]["cost"] == 0.0123
    assert attested["recovery"]["pre_existing_assistant_messages"] == 1
    evidence = attested["recovery"]["database_evidence_before"]
    assert evidence == attested["recovery"]["database_evidence_after"]
    assert evidence["sha256"] == sha256_file(db)
    assert SENTINEL not in completed.stdout
    assert SENTINEL not in completed.stderr
    assert SENTINEL not in receipt.read_text()
    timeout_receipt = attested

    case, db, fake = make_fixture(root, "ok_exit")
    completed, receipt, launches = run_runner(
        case, db, fake, "ok_exit", 30,
        extra=["--arg", "model", "openrouter/stealth/ox-alpha",
               "--arg", "variant", "max"])
    assert completed.returncode == 0, completed.stderr
    assert launches == 1, launches
    normal_receipt = json.loads(receipt.read_text())
    assert normal_receipt["text"] == TEXT
    assert normal_receipt["recovery"]["provider_id"] == "openrouter"
    assert normal_receipt["recovery"]["model_id"] == "stealth/ox-alpha"
    assert normal_receipt["recovery"]["variant"] == "max"
    assert normal_receipt["recovery"]["tokens"] == {"input": 11, "output": 22}
    assert normal_receipt["recovery"]["cost"] == 0.0123
    assert normal_receipt["launch"]["outcome"] == "exited"
    assert normal_receipt["launch"]["return_code"] == 0
    assert set(normal_receipt) == set(timeout_receipt)
    assert set(normal_receipt["launch"]) == set(timeout_receipt["launch"])
    assert (set(normal_receipt["recovery"])
            == set(timeout_receipt["recovery"]))
    logged = json.loads(
        (case / "launches.log").read_text().splitlines()[0])
    assert logged == [
        "run", "--session", SESSION, "--format", "json",
        "--model", "openrouter/stealth/ox-alpha", "--variant", "max",
        "Say FINAL.",
    ]
    assert SENTINEL not in completed.stdout
    assert SENTINEL not in receipt.read_text()

    case, db, fake = make_fixture(root, "tool_then_stop")
    completed, receipt, launches = run_runner(
        case, db, fake, "tool_then_stop", 30,
        extra=["--arg", "model", "openrouter/stealth/ox-alpha",
               "--arg", "variant", "max"])
    assert completed.returncode == 0, completed.stderr
    assert launches == 1, launches
    chain_receipt = json.loads(receipt.read_text())
    assert chain_receipt["text"] == TEXT
    assert chain_receipt["recovery"]["message_id"] == "m_new_stop"
    assert chain_receipt["recovery"]["finish"] == "stop"
    assert chain_receipt["recovery"]["provider_id"] == "openrouter"
    assert chain_receipt["recovery"]["model_id"] == "stealth/ox-alpha"
    assert chain_receipt["recovery"]["variant"] == "max"
    assert chain_receipt["recovery"]["tokens"] == {"input": 11, "output": 22}
    assert chain_receipt["recovery"]["cost"] == 0.0123
    assert (chain_receipt["recovery"]["pre_existing_assistant_messages"]
            == 1)
    assert set(chain_receipt) == set(timeout_receipt)
    assert set(chain_receipt["launch"]) == set(timeout_receipt["launch"])
    assert (set(chain_receipt["recovery"])
            == set(timeout_receipt["recovery"]))
    assert SENTINEL not in completed.stdout
    assert SENTINEL not in receipt.read_text()

    case, db, fake = make_fixture(root, "descendant_hang")
    started = time.monotonic()
    completed, receipt, launches = run_runner(case, db, fake, "descendant_hang", 3)
    elapsed = time.monotonic() - started
    assert completed.returncode == 0, completed.stderr
    assert launches == 1, launches
    assert (case / "descendant.log").exists()
    held_receipt = json.loads(receipt.read_text())
    assert held_receipt["text"] == TEXT
    assert held_receipt["launch"]["outcome"] == "timeout_terminated"
    assert elapsed < 30, elapsed

    failure_root = root / "failure-receipts"
    failure_root.mkdir()
    case, db, fake = make_fixture(failure_root, "length")
    failure = case / "failure.json"
    completed, receipt, launches = run_runner(
        case, db, fake, "length", 30, failure_receipt=failure)
    assert completed.returncode == 1, completed.stderr
    assert launches == 1, launches
    assert not receipt.exists()
    rejected_raw = failure.read_text()
    rejected = json.loads(rejected_raw)
    assert set(rejected) == {
        "schema_version", "runner_version", "status", "classification",
        "retry_allowed", "session_id", "launch", "database", "terminal",
    }
    assert rejected["schema_version"] == 1
    assert rejected["runner_version"] == durable.RUNNER_VERSION
    assert rejected["status"] == "rejected"
    assert rejected["classification"] == "incomplete_output"
    assert rejected["retry_allowed"] is False
    assert rejected["session_id"] == SESSION
    assert rejected["launch"]["count"] == 1
    assert rejected["launch"]["outcome"] == "exited"
    assert rejected["launch"]["return_code"] == 0
    assert set(rejected["launch"]) == {
        "count", "argv_sha256", "timeout_s", "outcome", "return_code",
        "stdout_sha256", "stderr_sha256",
    }
    terminal = rejected["terminal"]
    assert set(terminal) == {
        "message_id", "finish", "completed_at", "provider_id", "model_id",
        "variant", "tokens", "partial_text_bytes", "partial_text_sha256",
        "database_evidence_before", "database_evidence_after",
    }
    assert terminal["message_id"] == "m_new"
    assert terminal["finish"] == "length"
    assert terminal["completed_at"] == 1700000000000
    assert terminal["provider_id"] == "openrouter"
    assert terminal["model_id"] == "stealth/ox-alpha"
    assert terminal["variant"] == "max"
    assert terminal["tokens"] == {"input": 11, "output": 22}
    partial_bytes = PARTIAL_TEXT.encode("utf-8")
    assert terminal["partial_text_bytes"] == len(partial_bytes)
    assert terminal["partial_text_sha256"] == hashlib.sha256(
        partial_bytes).hexdigest()
    evidence = terminal["database_evidence_before"]
    assert evidence == terminal["database_evidence_after"]
    assert rejected["database"] == {
        "device": evidence["device"], "inode": evidence["inode"]}
    assert evidence["sha256"] == sha256_file(db)
    assert PARTIAL_TEXT not in rejected_raw
    assert SENTINEL not in rejected_raw
    assert SENTINEL not in completed.stdout
    assert SENTINEL not in completed.stderr

    case, db, fake = make_fixture(failure_root, "empty_text")
    failure = case / "failure.json"
    completed, receipt, launches = run_runner(
        case, db, fake, "empty_text", 30,
        extra=["--arg", "model", "openrouter/stealth/ox-alpha",
               "--arg", "variant", "max"],
        failure_receipt=failure)
    assert completed.returncode == 1, completed.stderr
    assert launches == 1
    assert not receipt.exists()
    zero_raw = failure.read_text()
    zero = json.loads(zero_raw)
    assert zero["status"] == "rejected"
    assert zero["classification"] == "zero_delivery"
    assert zero["retry_allowed"] is False
    assert zero["launch"]["count"] == 1
    terminal = zero["terminal"]
    assert terminal["finish"] == "stop"
    assert terminal["provider_id"] == "openrouter"
    assert terminal["model_id"] == "stealth/ox-alpha"
    assert terminal["variant"] == "max"
    assert terminal["tokens"] == {"input": 11, "output": 22}
    assert terminal["text_bytes"] == 0
    assert terminal["text_sha256"] == hashlib.sha256(b"").hexdigest()
    assert terminal["database_evidence_before"] == terminal[
        "database_evidence_after"]
    assert SENTINEL not in zero_raw

    for mode in ("unknown_finish", "malformed_payload"):
        case, db, fake = make_fixture(failure_root, mode)
        failure = case / "failure.json"
        completed, receipt, launches = run_runner(
            case, db, fake, mode, 30, failure_receipt=failure)
        assert completed.returncode == 1, mode
        assert launches == 1, mode
        assert not receipt.exists(), mode
        assert not failure.exists(), mode

    case, db, fake = make_fixture(failure_root, "ok_exit")
    failure = case / "failure.json"
    failure.write_text("KEEP\n")
    completed, receipt, launches = run_runner(
        case, db, fake, "ok_exit", 30, failure_receipt=failure)
    assert completed.returncode == 1
    assert launches == 0
    assert not receipt.exists()
    assert failure.read_text() == "KEEP\n"

    case, db, fake = make_fixture(failure_root, "same_path")
    same_path = case / "receipt.json"
    completed, receipt, launches = run_runner(
        case, db, fake, "ok_exit", 30, failure_receipt=same_path)
    assert completed.returncode == 1
    assert launches == 0
    assert not receipt.exists()

    for mode in ("no_result", "wrong_session", "unknown_finish", "empty_text",
                 "no_completion", "two_new", "malformed_payload",
                 "broken_schema", "replace_db", "chain_no_stop",
                 "stop_not_last", "unknown_intermediate",
                 "missing_finish_intermediate", "incomplete_intermediate"):
        expect_rejection(mode)

    pinned_identity = ["--arg", "model", "openrouter/stealth/ox-alpha",
                       "--arg", "variant", "max"]
    for mode in ("wrong_model", "wrong_variant", "missing_identity"):
        expect_rejection(mode, extra=pinned_identity)
    expect_rejection("missing_identity_unpinned")

    def expect_sanitized(mode, tokens, cost):
        case, db, fake = make_fixture(root, mode)
        completed, receipt, launches = run_runner(
            case, db, fake, mode, 30)
        assert completed.returncode == 0, (mode, completed.stderr)
        assert launches == 1, (mode, launches)
        raw = receipt.read_text()
        payload = json.loads(raw)
        assert payload["recovery"]["tokens"] == tokens, mode
        assert payload["recovery"]["cost"] == cost, mode
        assert "NaN" not in raw and "Infinity" not in raw, mode

    expect_sanitized("partial_tokens", {"input": 11}, 0.0123)
    expect_sanitized("empty_tokens", None, 0.0123)
    expect_sanitized("bool_tokens", None, 0.0123)
    expect_sanitized("negative_tokens", {"output": 22}, 0.0123)
    expect_sanitized("nan_cost", {"input": 11, "output": 22}, None)
    expect_sanitized("inf_cost", {"input": 11, "output": 22}, None)

    case, db, fake = make_fixture(root, "pre_launch_busy")
    locked = sqlite3.connect(db)
    locked.isolation_level = None
    locked.execute("BEGIN EXCLUSIVE")
    completed, receipt, launches = run_runner(
        case, db, fake, "pre_launch_busy", 30)
    assert completed.returncode == 2, (
        completed.returncode, completed.stdout, completed.stderr)
    assert not receipt.exists()
    assert launches == 0, launches
    locked.execute("ROLLBACK")
    locked.close()
    completed, receipt, launches = run_runner(
        case, db, fake, "pre_launch_busy", 30)
    assert completed.returncode == 0, completed.stderr
    assert launches == 1, launches
    retried = json.loads(receipt.read_text())
    assert retried["text"] == TEXT
    assert retried["launch"]["count"] == 1
    assert retried["launch"]["outcome"] == "exited"

    case, db, fake = make_fixture(root, "persistent_busy")
    held = sqlite3.connect(db)
    held.isolation_level = None
    held.execute("BEGIN EXCLUSIVE")
    for attempt in range(2):
        completed, receipt, launches = run_runner(
            case, db, fake, "persistent_busy", 30)
        assert completed.returncode == 2, (
            attempt, completed.returncode, completed.stderr)
        assert not receipt.exists()
        assert launches == 0, (attempt, launches)
    held.execute("ROLLBACK")
    held.close()

    case, db, fake = make_fixture(root, "post_launch_busy")
    trigger = case / "trigger.fifo"
    ready = case / "ready.fifo"
    release = case / "release.fifo"
    for fifo in (trigger, ready, release):
        os.mkfifo(fifo)
    holder = subprocess.Popen(
        [sys.executable, "-c",
         DB_HOLDER, str(trigger), str(ready), str(release), str(db)],
        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL)
    try:
        completed, receipt, launches = run_runner(
            case, db, fake, "post_launch_busy", 30,
            extra_env={"FAKE_TRIGGER_FIFO": str(trigger),
                       "FAKE_READY_FIFO": str(ready)})
        assert completed.returncode == 1, (
            completed.returncode, completed.stdout, completed.stderr)
        assert not receipt.exists()
        assert launches == 1, launches
    finally:
        with open(release, "wb") as handle:
            handle.write(b"go")
        assert holder.wait(timeout=45) == 0

    case, db, fake = make_fixture(root, "stale_receipt")
    stale = case / "receipt.json"
    stale.write_text("KEEP\n")
    completed, receipt, launches = run_runner(case, db, fake, "ok_exit", 30)
    assert completed.returncode != 0
    assert stale.read_text() == "KEEP\n"
    assert launches == 0, launches

    case, db, fake = make_fixture(root, "window_probe")
    window_args = SimpleNamespace(
        opencode_bin=str(fake), db=str(db), session_id=SESSION,
        prompt="Say FINAL.", receipt=str(case / "window.json"),
        failure_receipt=None, timeout_s=10, arg=[])
    original_part_text = durable._part_text

    def mutating_part_text(conn, session_id, message_id):
        with open(db, "ab") as handle:
            handle.write(b"x")
        return original_part_text(conn, session_id, message_id)

    durable._part_text = mutating_part_text
    try:
        durable.run_recovery(window_args)
        window_mutation_rejected = False
    except durable.RunnerError:
        window_mutation_rejected = True
    finally:
        durable._part_text = original_part_text
    assert window_mutation_rejected
    assert not (case / "window.json").exists()

    try:
        durable.build_command(
            "bin", SESSION, "prompt", [("model", "a"), ("model", "b")])
        duplicates_rejected = False
    except durable.RunnerError:
        duplicates_rejected = True
    assert duplicates_rejected
    for route in ([("quota", "9")], [("model", "")], [("model", "-x")]):
        try:
            durable.build_command("bin", SESSION, "prompt", route)
            invalid_rejected = False
        except durable.RunnerError:
            invalid_rejected = True
        assert invalid_rejected
    for session_id, prompt in (("", "p"), ("  ", "p"), ("ses", ""), ("ses", " \n"),
                               ("-ses", "p"), ("ses", "-p")):
        try:
            durable.build_command("bin", session_id, prompt, [])
            blanks_rejected = False
        except durable.RunnerError:
            blanks_rejected = True
        assert blanks_rejected
    assert durable.build_command(
        "BIN", SESSION, "prompt",
        [("model", "p/m"), ("agent", "build")]) == [
            "BIN", "run", "--session", SESSION, "--format", "json",
            "--model", "p/m", "--agent", "build", "prompt"]

    uncoded = sqlite3.OperationalError("database is locked")
    assert not durable._baseline_busy(uncoded)
    assert not durable._baseline_busy(RuntimeError("database is locked"))
    corrupt = sqlite3.OperationalError("file is corrupted")
    corrupt.sqlite_errorcode = sqlite3.SQLITE_CORRUPT
    assert not durable._baseline_busy(corrupt)
    masked = sqlite3.OperationalError("extended busy")
    masked.sqlite_errorcode = sqlite3.SQLITE_BUSY | (5 << 8)
    assert durable._baseline_busy(masked)

    probe = root / "probe.sqlite"
    probe.write_bytes(b"alpha")
    first = durable._db_evidence(probe)
    assert first["sha256_wal"] is None and first["shm_exists"] is False
    probe.write_bytes(b"beta")
    assert durable._db_evidence(probe)["sha256"] != first["sha256"]
    moved = root / "moved.sqlite"
    moved.write_bytes(b"gamma")
    os.replace(moved, probe)
    assert durable._db_evidence(probe)["inode"] != first["inode"]
    shadow = root / "probe.sqlite-shm"
    shadow.write_bytes(b"x")
    assert durable._db_evidence(probe)["shm_exists"] is True

print("OPENCODE DURABLE SELFCHECK: OK "
      "(1 timeout recovery, 1 normal-exit parity, 1 multi-tool chain recovery, "
      "1 descendant-hold termination, "
      "typed incomplete-output + zero-delivery failure receipts and 4 preflight/mislabel guards, "
      "18 fail-closed incl. pinned route identity/variant conformance "
      "and ordered-chain rejections, "
      "6 usage/cost sanitization recoveries, "
      "1 pre-launch busy exit-2 with single frozen-argv retry recovery, "
      "1 persistent-busy double stop, 1 post-launch busy launch guard, "
      "busy-classifier negatives, "
      "window+identity guard drives, route passthrough, "
      "pre-launch fresh receipt, argv/evidence units)")
