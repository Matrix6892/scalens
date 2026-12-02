use super::{Checks, Value, fixtures, json, matrix, set_field};
use scalens_core::domain::{compiler::ToolManifest, rules::RuleManifest};

pub(super) fn tool_and_rule(c: &mut Checks, header: &[(&str, &str, Value)]) {
    let tool = json!({
        "id":"checker","binary":"checker","primitives":[],"domains":[],"invoke_hint":"check",
    });
    let rule = fixtures::rule("rule-1", "Check the output");
    let mut duplicate_tool = tool.clone();
    set_field(&mut duplicate_tool, "binary", json!("another-checker"));
    let duplicate_rule = fixtures::rule("rule-1", "Check the inputs");
    matrix::<ToolManifest>(c, "tools", json!({"version":1,"tools":[]}), header);
    matrix::<RuleManifest>(c, "rules", json!({"version":1,"rules":[]}), header);
    matrix::<ToolManifest>(
        c,
        "tools.entries",
        json!({"version":1,"tools":[tool]}),
        &[
            ("duplicate_id", "/tools", json!([tool, duplicate_tool])),
            ("empty_id", "/tools/0/id", json!("")),
            ("blank_id", "/tools/0/id", json!(" ")),
            ("empty_binary", "/tools/0/binary", json!("")),
        ],
    );
    matrix::<RuleManifest>(
        c,
        "rules.entries",
        json!({"version":1,"rules":[rule]}),
        &[
            ("duplicate_id", "/rules", json!([rule, duplicate_rule])),
            ("empty_id", "/rules/0/id", json!("")),
            ("blank_id", "/rules/0/id", json!(" ")),
            ("empty_text", "/rules/0/text", json!("")),
        ],
    );
}
