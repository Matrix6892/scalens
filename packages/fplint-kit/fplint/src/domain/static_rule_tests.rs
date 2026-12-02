use super::{
    report::Principle,
    rules::{check, Options},
};

const UNTYPED: &str = "pure-untyped-container";
const BYPASS: &str = "serde-bypass";

fn assert_p3(path: &str, src: &str, expected: &[(usize, &str)]) {
    let opts = Options {
        pure_names: vec!["domain".into(), "core".into()],
        chain_limit: 4,
        max_lines: 350,
    };
    let findings = check(path, src, &opts);
    let mut selected = Vec::new();
    for finding in &findings {
        if matches!(finding.rule.as_str(), UNTYPED | BYPASS) {
            assert_eq!(finding.principle, Principle::P3);
            selected.push((finding.line, finding.rule.as_str()));
        }
    }
    assert_eq!(selected, expected, "{path}: {src}");
}

macro_rules! cases {
    ($($name:ident => $path:expr, $input:expr, $expected:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_p3($path, $input, $expected);
            }
        )*
    };
}

cases! {
    json_value => "src/domain/x.rs", "type T = serde_json::Value;", &[(1, UNTYPED)];
    json_map => "src/domain/x.rs", "type T = serde_json::Map<String, String>;", &[(1, UNTYPED)];
    toml_value => "src/core/x.rs", "type T = ::toml::Value;", &[(1, UNTYPED)];
    yaml_value => "src/domain.rs", "type T = serde_yaml :: Value;", &[(1, UNTYPED)];
    yml_value => "src/core.rs", "type T = serde_yml::Value;", &[(1, UNTYPED)];
    json_macro => "src/domain/x.rs", "fn f() { let _ = json!({}); }", &[(1, UNTYPED)];
    qualified_macro => "src/domain/x.rs", "fn f() { let _ = ::serde_json::json!({}); }", &[(1, UNTYPED)];
    macro_alias => "src/domain/x.rs", "use serde_json::json as make; fn f() { make!({}); }", &[(1, UNTYPED)];
    chained_use => "src/domain/x.rs",
        "use serde_json as sj; use sj::Value;\nfn take(_: Value) {}", &[(2, UNTYPED)];
    nested_chained_use => "src/domain/x.rs",
        "mod a { use serde_json as sj; use sj::{Map, json as make};\ntype M = Map<String, String>;\nfn f() { make!({}); } }",
        &[(2, UNTYPED), (3, UNTYPED)];
    transitive_reexports => "src/domain/x.rs",
        "mod bridge { pub use serde_json::{self as json_crate, value as vals}; }\nuse bridge as b; use b::{json_crate as sj, vals as v}; use v::Value as Dynamic;\ntype V = Dynamic;\ntype M = sj::Map<String, String>;",
        &[(3, UNTYPED), (4, UNTYPED)];
    cyclic_aliases => "src/domain/x.rs",
        "mod bridge { pub use super::Dynamic as Cycle; }\nuse bridge::Cycle as Dynamic;\ntype T = Dynamic;", &[];
    generic_fn_shadow => "src/domain/x.rs",
        "use serde_json::Value;\nfn id<Value>(value: Value) -> Value { value }\nfn take(_: Value) {}", &[(3, UNTYPED)];
    generic_item_shadow => "src/domain/x.rs",
        "use serde_json::{Value, Map};\nstruct S<Value>(Value);\nenum E<Map> { V(Map) }\ntrait T<Value> { fn f(v: Value); }\nimpl<Map> S<Map> { fn f(v: Map) {} }\ntype A<T: Trait<u8, u16>, Value> = (T, Value);\nfn take(_: Value, _: Map<String, String>) {}",
        &[(7, UNTYPED), (7, UNTYPED)];
    grouped_use => "src/domain/x.rs",
        "pub use {serde_yaml::Value, serde_json::{map::Map, self as sj}};\ntype T = Value;\ntype M = Map<String, String>;\ntype J = sj::Value;",
        &[(2, UNTYPED), (3, UNTYPED), (4, UNTYPED)];
    type_alias => "src/domain/x.rs",
        "use serde_json::{Value as Json, Map as JsonMap};\ntype T = Json;\ntype M = JsonMap<String, String>;", &[(2, UNTYPED), (3, UNTYPED)];
    glob_use => "src/domain/x.rs",
        "use serde_json::*;\ntype T = Value;\ntype M = Map<String, String>;", &[(2, UNTYPED), (3, UNTYPED)];
    local_value_and_map => "src/domain/x.rs",
        "struct Value; enum Map { Empty }\nstruct Dto { a: Value, b: Map }", &[];
    unrelated_paths => "src/domain/x.rs",
        "type T = crate::serde_json::Value;\ntype M = something::Map;\nfn f() { other::json!(); }", &[];
    unrelated_json_members => "src/domain/x.rs",
        "use serde_json::{self, Number};\ntype T = Number;\ntype U = serde_json::Error;\nstruct Value; struct Map; type V = Value;", &[];
    imports_respect_module_scope => "src/domain/x.rs",
        "mod a { use serde_json::Value; type T = Value; }\nmod b { struct Value; type T = Value; }\nstruct Value; type T = Value;",
        &[(1, UNTYPED)];
    glob_shadowed_in_child_block => "src/domain/x.rs",
        "use serde_json::*; fn f() { struct Value; let _: Value; }\nfn g() { let _: Value; }", &[(2, UNTYPED)];
    block_import => "src/domain/x.rs",
        "fn f() { use toml::Value; { let _: Value; } }\nfn g() { struct Value; let _: Value; }", &[(1, UNTYPED)];
    not_a_pure_component => "src/mydomain/x.rs",
        "use serde_json::Value;\ntype T = Value;\nfn f() { json!({}); }", &[];
    pure_windows_path => "src\\core\\x.rs", "type T = serde_json::Value;", &[(1, UNTYPED)];
    raw_idents => "src/domain/x.rs", "type T = r#serde_json::r#Value;", &[(1, UNTYPED)];
    reasoned_container_allow => "src/domain/x.rs",
        "use serde_json::Value;\n// fplint: allow(pure-untyped-container): compatibility with plugins\ntype T = Value;", &[];
    reasoned_macro_allow => "src/domain/x.rs",
        "fn f() { serde_json::json!({}); } // fplint: allow(pure-untyped-container): legacy adapter", &[];
    reasonless_container_allow => "src/domain/x.rs",
        "type T = serde_json::Value; // fplint: allow(pure-untyped-container):   ", &[(1, UNTYPED)];
    hidden_import => "src/domain/x.rs",
        "#[cfg(test)] use serde_json::{self, Value};\nstruct Value; type T = Value;", &[];
    test_only_validation => "src/domain/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nimpl T { #[cfg(test)] fn validate() {} }", &[];
    removed_derives_do_not_leak => "src/domain/x.rs",
        "#[derive(Deserialize)]\n#[cfg(test)] struct Test;\nstruct T; impl T { fn validate() {} }", &[];
    skip_test_fn => "src/domain/x.rs",
        "#[tokio::test]\nasync fn t() { let _: serde_json::Value; json!({}); }", &[];
    literals_and_nested_comments => "src/domain/x.rs",
        "const S: &str = r##\"type T = serde_json::Value; json!({})\"##;\n/* /* json!() */ type T = serde_json::Map; */",
        &[];
    aliased_derive => "src/domain/x.rs",
        "use serde::Deserialize as De;\n#[derive(De)]\nstruct T;\nimpl T { fn check() {} }", &[(3, BYPASS)];
    chained_derive => "src/domain/x.rs",
        "mod bridge { pub use serde as s; }\nuse bridge::s as wire; use wire::Deserialize as De;\n#[derive(wire::Deserialize)]\nstruct T;\nimpl T { fn check() {} }\n#[derive(De)]\nstruct U;\nimpl TryFrom<u8> for U {}",
        &[(4, BYPASS), (7, BYPASS)];
    unrelated_derive => "src/domain/x.rs",
        "use other::Deserialize;\n#[derive(Deserialize)]\nstruct T;\nimpl T { fn check() {} }", &[];
    plain_dto => "src/domain/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nimpl T { pub fn new() -> Self { Self } fn compute() {} }", &[];
    private_result_constructor => "src/domain/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nimpl T { fn new() -> Result<Self, E> { make() } }", &[];
    validate => "src/domain/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nimpl T { fn validate() {} }", &[(2, BYPASS)];
    compile => "src/domain/x.rs",
        "#[derive(Deserialize)]\nenum T { V }\nimpl T { fn compile() {} }", &[(2, BYPASS)];
    verify => "src/domain/x.rs",
        "#[derive(Deserialize, Debug)]\nenum T { V }\nimpl T { pub fn verify() {} }", &[(2, BYPASS)];
    check_method => "src/domain/x.rs",
        "#[derive(Debug, serde::Deserialize)]\nstruct T;\nimpl T { fn check() {} }", &[(2, BYPASS)];
    inherited_scope => "src/domain/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nconst _: () = { impl T { fn check() {} } };", &[(2, BYPASS)];
    try_from_outside_pure => "src/io/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nimpl core::convert::TryFrom<String> for T {}", &[(2, BYPASS)];
    inherent_outside_pure => "src/io/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nimpl T { fn validate() {} }", &[];
    generic_result_constructor => "src/domain/x.rs",
        "#[derive(serde::Deserialize)]\npub(crate) struct T<U>(U);\nimpl<U> self::T<U> where U: Fn() -> u8 { pub fn new<V>() -> ::core::result::Result<Self, V> { make() } }",
        &[(2, BYPASS)];
    serde_conversion => "src/domain/x.rs",
        "#[derive(Deserialize)]\n#[serde(deny_unknown_fields, try_from = \"Wire\")]\nstruct T;\nimpl TryFrom<Wire> for T {}\nimpl T { fn check() {} }",
        &[];
    ordinary_serde_attrs => "src/domain/x.rs",
        "#[derive(Deserialize)]\n#[serde(rename = \"try_from\")]\nstruct T;\nimpl T { fn check() {} }", &[(3, BYPASS)];
    trait_method_is_not_inherent => "src/domain/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nimpl Trait for T { fn check() {} }", &[];
    nested_helper_is_not_an_inherent_method => "src/domain/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nimpl T { pub fn do_work() { fn validate() {} } }", &[];
    unrelated_validated_types => "src/domain/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nimpl Other { fn check() {} }\nmod elsewhere { struct T; impl T { fn check() {} } }",
        &[];
    qualified_impl_resolves_local_module => "src/domain/x.rs",
        "mod a {\n#[derive(Deserialize)]\npub struct T;\n}\nimpl crate::a::T { fn check() {} }", &[(3, BYPASS)];
    imported_target_resolves_to_the_original_declaration => "src/domain/x.rs",
        "mod a {\n#[derive(Deserialize)]\npub struct T;\n}\nuse crate::a::T as Checked;\nimpl Checked { fn check() {} }", &[(3, BYPASS)];
    try_from_target_can_be_imported_in_child_module => "src/io/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nmod checks { use super::T; impl TryFrom<String> for T {} }", &[(2, BYPASS)];
    associated_constant_comparison_preserves_method => "src/domain/x.rs",
        "#[derive(Deserialize)]\nstruct T;\nimpl T { const FLAG: bool = 0 < 1; fn check() {} }", &[(2, BYPASS)];
    serde_allow_above_derive => "src/domain/x.rs",
        "#[derive(Deserialize)]\n// fplint: allow(serde-bypass): legacy wire format\nstruct T;\nimpl T { fn check() {} }", &[];
    reasonless_serde_allow => "src/domain/x.rs",
        "#[derive(Deserialize)]\nstruct T; // fplint: allow(serde-bypass):\nimpl T { fn check() {} }", &[(2, BYPASS)];
}

#[test]
fn seeded_scope_literals_and_validation() {
    let cases = std::iter::successors(Some(0x714b_0cd9_u32), |seed| {
        Some(seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223))
    });
    let sources = ["serde_json", "toml", "serde_yaml", "serde_yml"];
    let methods = ["validate", "check", "verify", "compile"];
    let attrs = [
        "cfg(test)",
        "cfg(all(unix, test))",
        "cfg(any(test, all(test, unix)))",
    ];
    for seed in cases.take(560) {
        let n = seed as usize;
        let source = sources[n % sources.len()];
        let method = methods[(n >> 4) % methods.len()];
        let attr = attrs[(n >> 8) % attrs.len()];
        let hashes = "#".repeat((n >> 12) % 6 + 1);
        let fake = format!("use {source}::Value; json!(); #[derive(Deserialize)] struct T{seed};");
        let prefix = match (n >> 16) % 5 {
            0 => format!("const TEXT: &str = {fake:?};"),
            1 => format!("const TEXT: &str = r{hashes}\"{fake}\"{hashes};"),
            2 => format!("const TEXT: &[u8] = br{hashes}\"{fake}\"{hashes};"),
            3 => format!("/* nested /* {fake} */ comment */"),
            _ => format!("// {fake}"),
        };
        let body = format!(
            "use {source}::Value as Dynamic;\ntype Alias = Dynamic;\n#[derive(Deserialize)]\nstruct T{seed};\nimpl T{seed} {{ fn {method}() {{}} }}",
        );
        let positive = format!("{prefix}\n{body}");
        assert_p3("src/domain/x.rs", &positive, &[(3, UNTYPED), (5, BYPASS)]);
        assert_p3("src/coreish/x.rs", &positive, &[]);
        let test_only =
            format!("{prefix}\n#[{attr}]\nmod gated {{\n{body}\n}}\nstruct Value; type T = Value;");
        assert_p3("src/core/x.rs", &test_only, &[]);
        let allowed = format!(
            "{prefix}\nuse {source}::Value as Dynamic;\ntype Alias = Dynamic; // fplint: allow(pure-untyped-container): seeded\n#[derive(Deserialize)]\nstruct T{seed}; // fplint: allow(serde-bypass): seeded\nimpl T{seed} {{ fn {method}() {{}} }}",
        );
        assert_p3("src/domain/x.rs", &allowed, &[]);
    }
}

#[test]
fn cross_file_constructors_match_qualified_declarations() {
    use super::{
        rules::{check_with_index, Source},
        Index,
    };

    let options = Options {
        pure_names: vec!["domain".into()],
        chain_limit: 4,
        max_lines: 350,
    };
    let constructors = Source::new(
        "use super::a::{Pos as Positive, Checked};\n\
         impl Positive { pub fn new(v: u32) -> Result<Self, E> { make(v) } }\n\
         impl TryFrom<u32> for Checked {}",
    );
    let declaration = Source::new(
        "#[derive(Deserialize)]\nstruct Pos(u32);\n#[derive(Deserialize)]\nstruct Checked(u32);",
    );
    let mut index = Index::default();
    constructors.collect(
        "src/domain/b.rs",
        &["domain".into(), "b".into()],
        &options,
        &mut index,
    );
    let findings = check_with_index(
        "src/domain/a.rs",
        &["domain".into(), "a".into()],
        &declaration,
        &options,
        &index,
    );
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert_eq!(findings[0].line, 2);
    assert_eq!(findings[1].line, 4);
    assert!(findings.iter().all(|finding| finding.rule == BYPASS));
    assert!(check_with_index(
        "src/domain/unrelated.rs",
        &["domain".into(), "unrelated".into()],
        &declaration,
        &options,
        &index,
    )
    .is_empty());
}
