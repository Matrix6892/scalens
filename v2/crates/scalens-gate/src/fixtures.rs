use crate::digest;
use crate::set_field;
use serde_json::{Value, json};

pub const HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

pub fn packet(id: &str) -> Value {
    json!({
        "version":1, "attempt_id":id,
        "route":{"model":"sol","effort":"high","role":"author"},
        "consumer_outcome":"Verify the local journal lifecycle", "input_sha256":HASH,
        "writable_paths":["src"],
        "budget":{"max_minutes":5,"max_steps":10,"max_words":100,"max_rework":2},
        "criteria":[{"id":"time","metric":"latency","unit":"ms","direction":"lower",
            "floor":1000,"ceiling":10,"gate_tool":"checker"}],
    })
}

pub fn event() -> Value {
    json!({"project":"alpha","model":"sol","effort":"high","role":"author","outcome":"verified"})
}

pub fn attempt() -> Value {
    json!({
        "project":"alpha","model":"sol","effort":"high","role":"author",
        "version":1,"attempt_id":"a","packet_sha256":HASH,"input_sha256":HASH,
        "status":"started","started_unix_ms":10,"rework_count":0,"pending_questions":0,
    })
}

pub fn receipt(id: &str, packet_digest: &Value) -> Value {
    json!({
        "version":1,"kind":"gate_run","attempt_id":id,"packet_sha256":packet_digest,
        "criterion_id":"time","input_sha256":HASH,"tool":"checker","tool_sha256":HASH,
        "argv":[],"exit_code":0,"wall_ms":25,"stdout_sha256":HASH,"stderr_sha256":HASH,
        "baseline":1000.0,"observed":1.0,"unit":"ms","direction":"lower","quality_floor_passed":true,
    })
}

pub fn seal(mut receipt: Value) -> Value {
    let bytes = receipt.to_string();
    set_field(
        &mut receipt,
        "receipt_sha256",
        json!(digest(bytes.as_bytes())),
    );
    receipt
}

pub fn fplint(pass: bool) -> Value {
    let count = u32::from(!pass);
    json!({
        "status":if pass {"PASS"} else {"FAIL"}, "exit_code":count,
        "receipt_ref":"synthetic#/1", "log_sha256":HASH, "findings_count":count,
        "findings_by_rule":if pass {json!({})} else {json!({"P3":1})},
    })
}

pub fn observation(input: &str, observed: f64) -> Value {
    json!({
        "baseline":1000.0,"observed":observed,"direction":"lower","unit":"ms",
        "repro_cmd":"synthetic measurement","input_sha256":input,"quality_floor_passed":true,
    })
}

pub fn rule(id: &str, text: &str) -> Value {
    json!({"id":id,"layer":"L3","status":"active","model":"sol","release":"old",
        "text":text,"added_fc":"FC-9","created_at":"2026-02"})
}
