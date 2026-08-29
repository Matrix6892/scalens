#!/usr/bin/env python3
"""Choose one bounded provider-neutral route fallback without launching it.

The policy consumes the versioned capability manifest plus already-settled
failure evidence.  It owns no runtime state, retries, provider credentials,
Brief compilation, lesson selection, or acceptance authority.
"""

from __future__ import annotations

import argparse
import json
import sys
from datetime import datetime, timezone
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_MANIFEST = ROOT / "assets" / "capability-profiles.json"
MAX_INPUT_BYTES = 1_000_000
FALLBACK_FAILURES = {
    "route_unavailable",
    "authentication_unavailable",
    "quota_unavailable",
    "rate_limited",
    "transport_no_delivery",
    "zero_delivery",
}
REBRIEF_FAILURES = {
    "validator_rejection",
    "missing_required_skill",
    "invalid_machine_output",
}
NO_REPLAY_FAILURES = {"incomplete_output"}
EFFECT_STATES = {"none_proven", "unknown", "present"}
PHASES = {"pre_effect", "post_launch"}


class FallbackError(ValueError):
    """The fallback request or manifest is unsafe or malformed."""


def _read_json(path, label):
    try:
        raw = Path(path).read_bytes()
    except OSError as exc:
        raise FallbackError(f"cannot read {label}: {exc}") from exc
    if len(raw) > MAX_INPUT_BYTES:
        raise FallbackError(f"{label} exceeds {MAX_INPUT_BYTES} bytes")
    try:
        return json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise FallbackError(f"{label} is not valid UTF-8 JSON: {exc}") from exc


def _strict_dict(value, fields, label):
    if not isinstance(value, dict) or set(value) != set(fields):
        raise FallbackError(f"{label} has unknown or missing fields")
    return value


def _text(value, label):
    if not isinstance(value, str) or not value.strip() or value != value.strip():
        raise FallbackError(f"{label} must be a normalized non-empty string")
    if any(ord(character) < 32 for character in value):
        raise FallbackError(f"{label} contains control characters")
    return value


def _digest(value, label):
    value = _text(value, label)
    if len(value) != 64 or any(character not in "0123456789abcdef" for character in value):
        raise FallbackError(f"{label} must be a lowercase SHA-256 digest")
    return value


def _time(value, label):
    value = _text(value, label)
    try:
        parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as exc:
        raise FallbackError(f"{label} must be an ISO-8601 timestamp") from exc
    if parsed.tzinfo is None:
        raise FallbackError(f"{label} must include a timezone")
    return parsed.astimezone(timezone.utc)


def _group(manifest, group_id):
    if not isinstance(manifest, dict) or manifest.get("schemaVersion") != 2:
        raise FallbackError("manifest schemaVersion must be 2")
    try:
        group = manifest["fallbackGroups"][group_id]
        routes = manifest["routes"]
    except (KeyError, TypeError) as exc:
        raise FallbackError(f"unknown fallback group or routes: {group_id}") from exc
    _strict_dict(
        group,
        {
            "routeIds", "axes", "axisPreference",
            "zeroDeliveryCircuitThreshold", "canaryFreshnessSeconds",
            "requiredCanaries",
        },
        "fallback group",
    )
    route_ids = group["routeIds"]
    axes = group["axes"]
    preference = group["axisPreference"]
    if (not isinstance(route_ids, list) or len(route_ids) < 2
            or len(route_ids) != len(set(route_ids))):
        raise FallbackError("fallback group routeIds must be a unique list")
    if (not isinstance(axes, list) or len(axes) < 2
            or len(axes) != len(set(axes))):
        raise FallbackError("fallback group axes must be a unique list")
    if not isinstance(preference, list) or set(preference) != set(axes):
        raise FallbackError("fallback group axisPreference must order every axis")
    for item in route_ids + axes + preference:
        _text(item, "fallback group value")
    threshold = group["zeroDeliveryCircuitThreshold"]
    freshness = group["canaryFreshnessSeconds"]
    if isinstance(threshold, bool) or not isinstance(threshold, int) or threshold < 2:
        raise FallbackError("zeroDeliveryCircuitThreshold must be at least 2")
    if isinstance(freshness, bool) or not isinstance(freshness, int) or freshness <= 0:
        raise FallbackError("canaryFreshnessSeconds must be positive")
    canaries = group["requiredCanaries"]
    if (not isinstance(canaries, list) or not canaries
            or len(canaries) != len(set(canaries))):
        raise FallbackError("requiredCanaries must be a unique non-empty list")
    for canary in canaries:
        _text(canary, "required canary")
    seen_axes = set()
    for route_id in route_ids:
        _text(route_id, "fallback route id")
        try:
            route = routes[route_id]
            fallback = route["fallback"]
        except (KeyError, TypeError) as exc:
            raise FallbackError(f"fallback route is incomplete: {route_id}") from exc
        _strict_dict(fallback, {"groupId", "axes"}, f"route {route_id} fallback")
        if fallback["groupId"] != group_id:
            raise FallbackError(f"route {route_id} belongs to another fallback group")
        route_axes = fallback["axes"]
        if not isinstance(route_axes, dict) or set(route_axes) != set(axes):
            raise FallbackError(f"route {route_id} does not bind every fallback axis")
        values = tuple(_text(route_axes[axis], f"route {route_id} axis {axis}") for axis in axes)
        if values in seen_axes:
            raise FallbackError("fallback routes contain duplicate axis coordinates")
        seen_axes.add(values)
        if route.get("status") not in {"proven", "declared_unproven"}:
            raise FallbackError(f"route {route_id} has an invalid status")
    return group, routes


def _axis_delta(left, right, axes):
    return [axis for axis in axes if left[axis] != right[axis]]


def _canary_is_fresh(value, now, freshness, label):
    if value is None:
        return False
    observed = _time(value, label)
    age = (now - observed).total_seconds()
    if age < 0:
        raise FallbackError(f"{label} is in the future")
    return age <= freshness


def _route_health(value, group, now, label):
    _strict_dict(
        value,
        {"circuit", "consecutive_zero_delivery", "canaries"},
        label,
    )
    if value["circuit"] not in {"closed", "open"}:
        raise FallbackError(f"{label}.circuit must be closed or open")
    count = value["consecutive_zero_delivery"]
    if isinstance(count, bool) or not isinstance(count, int) or count < 0:
        raise FallbackError(f"{label}.consecutive_zero_delivery must be non-negative")
    canaries = value["canaries"]
    if not isinstance(canaries, dict) or set(canaries) != set(group["requiredCanaries"]):
        raise FallbackError(f"{label}.canaries must cover requiredCanaries exactly")
    fresh = all(
        _canary_is_fresh(
            canaries[name], now, group["canaryFreshnessSeconds"],
            f"{label}.canaries.{name}",
        )
        for name in group["requiredCanaries"]
    )
    blocked = (
        value["circuit"] == "open"
        or count >= group["zeroDeliveryCircuitThreshold"]
    )
    if blocked and not fresh:
        return False, "circuit_open_without_fresh_canaries"
    if blocked:
        return True, "requalified_by_fresh_canaries"
    return True, "healthy"


def _base_decision(request, decision, reason, *, next_route_id=None,
                   changed_axis=None, evaluations=None):
    failure = request["failure"]
    return {
        "schema_version": 1,
        "decision": decision,
        "reason": reason,
        "current_route_id": request["current_route_id"],
        "next_route_id": next_route_id,
        "changed_axis": changed_axis,
        "fresh_session_required": decision in {"fallback", "rebrief"},
        "fresh_brief_required": decision in {"fallback", "rebrief"},
        "selector_required": decision in {"fallback", "rebrief"},
        "automatic_launch_authorized": False,
        "attempt_receipt_digest": failure["attempt_receipt_digest"],
        "ledger_record_digest": failure["ledger_record_digest"],
        "candidate_evaluations": evaluations or [],
    }


def decide(manifest, request):
    """Return a fail-closed next action for one already-recorded failure."""
    _strict_dict(
        request,
        {
            "schema_version", "group_id", "primary_route_id",
            "current_route_id", "attempted_route_ids", "remaining_attempts",
            "failure", "route_health", "now",
        },
        "fallback request",
    )
    if request["schema_version"] != 1:
        raise FallbackError("fallback request schema_version is unsupported")
    group_id = _text(request["group_id"], "group_id")
    group, routes = _group(manifest, group_id)
    now = _time(request["now"], "now")
    route_ids = group["routeIds"]
    primary = _text(request["primary_route_id"], "primary_route_id")
    current = _text(request["current_route_id"], "current_route_id")
    attempted = request["attempted_route_ids"]
    if (not isinstance(attempted, list) or not attempted
            or len(attempted) != len(set(attempted))):
        raise FallbackError("attempted_route_ids must be a unique non-empty list")
    for route_id in attempted:
        _text(route_id, "attempted route id")
        if route_id not in route_ids:
            raise FallbackError(f"attempted route is outside fallback group: {route_id}")
    if primary not in route_ids or current not in route_ids:
        raise FallbackError("primary/current route is outside fallback group")
    if attempted[0] != primary or attempted[-1] != current:
        raise FallbackError("attempted routes must start at primary and end at current")
    if any(
            routes[route_id].get("status") != "proven"
            or routes[route_id].get("selectionEnabled", True) is not True
            for route_id in attempted):
        raise FallbackError("attempted routes must have been proven before dispatch")
    axes = group["axes"]
    for left_id, right_id in zip(attempted, attempted[1:]):
        delta = _axis_delta(
            routes[left_id]["fallback"]["axes"],
            routes[right_id]["fallback"]["axes"],
            axes,
        )
        if len(delta) != 1:
            raise FallbackError("each recorded fallback must change exactly one axis")
    remaining = request["remaining_attempts"]
    if isinstance(remaining, bool) or not isinstance(remaining, int) or remaining < 0:
        raise FallbackError("remaining_attempts must be non-negative")
    failure = _strict_dict(
        request["failure"],
        {
            "classification", "phase", "durable_output_bytes",
            "effect_state", "attempt_receipt_digest", "ledger_record_digest",
        },
        "failure",
    )
    classification = _text(failure["classification"], "failure.classification")
    if failure["phase"] not in PHASES:
        raise FallbackError("failure.phase is invalid")
    output_bytes = failure["durable_output_bytes"]
    if isinstance(output_bytes, bool) or not isinstance(output_bytes, int) or output_bytes < 0:
        raise FallbackError("failure.durable_output_bytes must be non-negative")
    if failure["effect_state"] not in EFFECT_STATES:
        raise FallbackError("failure.effect_state is invalid")
    _digest(failure["attempt_receipt_digest"], "failure.attempt_receipt_digest")
    _digest(failure["ledger_record_digest"], "failure.ledger_record_digest")
    health = request["route_health"]
    if not isinstance(health, dict) or set(health) != set(route_ids):
        raise FallbackError("route_health must cover the fallback group exactly")
    normalized_health = {
        route_id: _route_health(
            health[route_id], group, now, f"route_health.{route_id}")
        for route_id in route_ids
    }

    if failure["effect_state"] != "none_proven":
        return _base_decision(
            request, "stop", "unknown_or_present_effect_blocks_route_replay")
    if classification in REBRIEF_FAILURES:
        if remaining == 0:
            return _base_decision(request, "stop", "rebrief_budget_exhausted")
        return _base_decision(
            request, "rebrief", "failure_requires_same_route_rebrief",
            next_route_id=current,
        )
    if classification in NO_REPLAY_FAILURES:
        return _base_decision(request, "reslice_or_stop", "output_limit_is_not_route_fallback")
    if classification not in FALLBACK_FAILURES:
        return _base_decision(request, "stop", "failure_class_is_not_fallback_eligible")
    if output_bytes != 0:
        return _base_decision(request, "stop", "durable_output_blocks_route_replay")
    if remaining == 0:
        return _base_decision(request, "stop", "fallback_attempt_budget_exhausted")

    current_axes = routes[current]["fallback"]["axes"]
    preference = {axis: index for index, axis in enumerate(group["axisPreference"])}
    evaluations = []
    neighbors = []
    for route_id in route_ids:
        if route_id == current or route_id in attempted:
            continue
        candidate_axes = routes[route_id]["fallback"]["axes"]
        delta = _axis_delta(current_axes, candidate_axes, axes)
        if len(delta) != 1:
            evaluations.append({
                "route_id": route_id,
                "changed_axis": None,
                "eligible": False,
                "reason": "would_change_multiple_axes",
            })
            continue
        axis = delta[0]
        if routes[route_id].get("status") != "proven":
            evaluations.append({
                "route_id": route_id,
                "changed_axis": axis,
                "eligible": False,
                "reason": "route_not_proven",
            })
            continue
        if routes[route_id].get("selectionEnabled", True) is not True:
            evaluations.append({
                "route_id": route_id,
                "changed_axis": axis,
                "eligible": False,
                "reason": "route_disabled",
            })
            continue
        eligible, reason = normalized_health[route_id]
        evaluations.append({
            "route_id": route_id,
            "changed_axis": axis,
            "eligible": eligible,
            "reason": reason,
        })
        if eligible:
            neighbors.append((preference[axis], route_ids.index(route_id), route_id, axis))
    if not neighbors:
        return _base_decision(
            request, "stop", "no_proven_single_axis_fallback",
            evaluations=evaluations,
        )
    _, _, next_route, changed_axis = min(neighbors)
    return _base_decision(
        request,
        "fallback",
        "typed_zero_effect_failure_has_proven_single_axis_alternative",
        next_route_id=next_route,
        changed_axis=changed_axis,
        evaluations=evaluations,
    )


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("request")
    parser.add_argument("--manifest", default=str(DEFAULT_MANIFEST))
    args = parser.parse_args(argv)
    try:
        result = decide(
            _read_json(args.manifest, "route manifest"),
            _read_json(args.request, "fallback request"),
        )
    except (FallbackError, OSError, ValueError) as exc:
        print(f"route-fallback: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
