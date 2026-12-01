use super::*;

fn options() -> Options {
    Options {
        pure_names: vec!["domain".to_string()],
        chain_limit: 4,
        max_lines: 350,
    }
}

fn rules(path: &str, src: &str) -> Vec<(usize, String)> {
    check(path, src, &options())
        .into_iter()
        .map(|f| (f.line, f.rule))
        .collect()
}

#[test]
fn struct_with_lifetime_is_flagged_and_owned_is_not() {
    let src = "struct View<'a> { text: &'a str }\nstruct Owned<T> { text: T }\nfn f<'a>(x: &'a str) {}";
    assert_eq!(rules("src/a.rs", src), vec![(1, "struct-lifetime".to_string())]);
}

#[test]
fn allow_with_reason_suppresses_and_string_literal_is_ignored() {
    let ok =
        "// fplint: allow(struct-lifetime): разбор без копирования, измерено\nstruct View<'a> { text: &'a str }";
    assert_eq!(rules("src/a.rs", ok), vec![]);
    let bad = "// fplint: allow(struct-lifetime)\nstruct View<'a> { text: &'a str }";
    assert_eq!(
        rules("src/a.rs", bad),
        vec![(1, "allow".to_string()), (2, "struct-lifetime".to_string())]
    );
    let in_string = "const S: &str = \"fplint: allow(x)\";";
    assert_eq!(rules("src/a.rs", in_string), vec![]);
}

#[test]
fn five_adapters_are_a_long_chain_and_four_are_not() {
    let four = "fn f(v: Vec<u8>) -> Vec<u8> { v.iter().map(a).filter(b).map(c).take(3).collect() }";
    assert_eq!(rules("src/a.rs", four), vec![]);
    let five =
        "fn f(v: Vec<u8>) -> Vec<u8> {\n v.iter().map(a).filter(b).map(c).take(3)\n .rev().collect::<Vec<u8>>() }";
    assert_eq!(rules("src/a.rs", five), vec![(3, "long-chain".to_string())]);
}

#[test]
fn file_too_long_counts_non_test_code_lines() {
    let opts = Options {
        pure_names: vec!["domain".to_string()],
        chain_limit: 4,
        max_lines: 3,
    };
    let src = "fn a() {}\nfn b() {}\nfn c() {}\nfn d() {}\n";
    let hits: Vec<String> = check("src/a.rs", src, &opts).into_iter().map(|f| f.rule).collect();
    assert_eq!(hits, vec!["file-too-long"]);
}

#[test]
fn separate_statements_and_nested_closures_do_not_add_up() {
    let src = "fn f() {\n let a = x.iter().map(p).filter(q).collect();\n let b = y.iter().map(|i| i.iter().map(r).filter(s).count()).filter(t).collect();\n}";
    assert_eq!(rules("src/a.rs", src), vec![]);
}

#[test]
fn builder_calls_are_not_adapters() {
    let src = "fn f() { Command::new(x).arg(a).arg(b).arg(c).arg(d).arg(e).env(k, v).spawn(); }";
    assert_eq!(rules("src/a.rs", src), vec![]);
}

#[test]
fn derive_deserialize_next_to_try_from_bypasses_the_check() {
    let bad = "#[derive(Debug, Deserialize)]\npub struct Email(String);\nimpl TryFrom<String> for Email { type Error = E; }";
    assert_eq!(rules("src/a.rs", bad), vec![(2, "serde-bypass".to_string())]);
    let good = "#[derive(Deserialize)]\n#[serde(try_from = \"String\")]\npub struct Email(String);\nimpl TryFrom<String> for Email {}";
    assert_eq!(rules("src/a.rs", good), vec![]);
    let plain = "#[derive(Deserialize)]\npub struct Dto { a: u8 }";
    assert_eq!(rules("src/a.rs", plain), vec![]);
}

#[test]
fn field_attribute_does_not_leak_to_the_next_struct() {
    let src = "struct A {\n #[serde(try_from = \"X\")]\n f: F,\n}\n#[derive(Deserialize)]\nstruct B(String);\nimpl TryFrom<String> for B {}";
    assert_eq!(rules("src/a.rs", src), vec![(6, "serde-bypass".to_string())]);
}

#[test]
fn io_and_nondeterminism_are_flagged_only_in_pure_paths() {
    let src = "use std::{collections::HashMap, fs, io};\nfn f() { let t = SystemTime::now(); let id = Uuid::new_v4(); dbg!(t); tokio::spawn(g); }";
    let lines: Vec<(usize, String)> = rules("src/domain/price.rs", src);
    assert_eq!(lines.iter().filter(|hit| hit.0 == 1).count(), 2);
    assert_eq!(lines.iter().filter(|hit| hit.0 == 2).count(), 4);
    assert_eq!(rules("src/shell/io.rs", src), vec![]);
    assert_eq!(
        rules("src/domain.rs", "fn f() { std::fs::read(p); }"),
        vec![(1, "pure-io".to_string())]
    );
}

#[test]
fn pure_code_may_name_time_types_and_use_other_std_modules() {
    let src = "use std::time::{Duration, SystemTime};\nuse std::collections::BTreeMap;\nfn f(now: SystemTime, s: &str) -> usize { s.rand::<u8>(); format!(\"{now:?}\").len() }";
    assert_eq!(rules("src/domain/a.rs", src), vec![]);
}

#[test]
fn test_code_including_async_tests_is_skipped() {
    let src = "fn f() {}\n#[cfg(test)]\nmod tests {\n struct V<'a>(&'a str);\n #[test]\n fn t() { std::fs::read(p); }\n}\n#[tokio::test]\nasync fn async_t() { println!(\"x\"); }\nstruct W<'a>(&'a str);";
    assert_eq!(rules("src/domain/a.rs", src), vec![(10, "struct-lifetime".to_string())]);
}
