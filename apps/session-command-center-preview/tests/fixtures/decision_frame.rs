//! Decision summaries for controlled fixture packets. Real Root acceptance
//! additionally checks their meaning against the actual frozen task.

use serde_json::{Value, json};

pub fn frame() -> Value {
    json!({
        "schema_version": 1,
        "problem_and_premises": "The fixture must preserve its frozen packet and downstream evidence.",
        "solution_requirements": "Use the supplied contract and existing checks without changing authority.",
        "candidates": [{
            "id": "existing-contract",
            "approach": "Use the existing bounded contract.",
            "feasibility": "The supplied fixture supports this path and its observable checks.",
        }],
        "choice": {
            "candidate_id": "existing-contract",
            "rationale": "Only this path satisfies the frozen interface; replacing it is outside scope.",
        },
        "expected_observable_result": "The next consumer preserves the declared binding and rejects changed identity.",
    })
}

pub fn with_frame(mut receipt: Value) -> Value {
    receipt["decision_frame"] = frame();
    receipt
}
