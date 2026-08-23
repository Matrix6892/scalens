#!/usr/bin/env python3
"""Secret-free contract tests for the OpenCode auth extraction seam."""

import json
import os
import subprocess
import tempfile
from pathlib import Path


SCRIPT = Path(__file__).parent / "read-opencode-provider-key.mjs"


def run(auth_file, provider):
    return subprocess.run(
        ["node", str(SCRIPT), "--provider", provider,
         "--auth-file", str(auth_file)],
        capture_output=True, text=True, timeout=10,
    )


with tempfile.TemporaryDirectory(prefix="orch-opencode-auth-") as temporary:
    root = Path(temporary)
    auth = root / "auth.json"
    key = "synthetic-test-key-1234567890"
    auth.write_text(json.dumps({
        "openrouter": {"type": "api", "key": key},
        "opencode-go": {"type": "api", "key": key + "-go"},
    }))
    os.chmod(auth, 0o600)
    result = run(auth, "openrouter")
    assert result.returncode == 0, result.stderr
    assert result.stdout == key
    result = run(auth, "opencode-go")
    assert result.returncode == 0, result.stderr
    assert result.stdout == key + "-go"

    unsupported = run(auth, "unknown")
    assert unsupported.returncode != 0
    assert key not in unsupported.stderr

    loose = root / "loose.json"
    loose.write_text(auth.read_text())
    os.chmod(loose, 0o644)
    result = run(loose, "openrouter")
    assert result.returncode != 0
    assert key not in result.stderr

    malformed = root / "malformed.json"
    malformed.write_text("{not-json")
    os.chmod(malformed, 0o600)
    result = run(malformed, "openrouter")
    assert result.returncode != 0
    assert key not in result.stderr

    wrong_shape = root / "shape.json"
    wrong_shape.write_text(json.dumps({
        "openrouter": {"type": "api", "key": key, "refresh": "forbidden"},
    }))
    os.chmod(wrong_shape, 0o600)
    result = run(wrong_shape, "openrouter")
    assert result.returncode != 0
    assert key not in result.stderr

    symlink = root / "auth-link.json"
    symlink.symlink_to(auth)
    result = run(symlink, "openrouter")
    assert result.returncode != 0
    assert key not in result.stderr

print("OPENCODE PROVIDER KEY SELFCHECK: OK")
