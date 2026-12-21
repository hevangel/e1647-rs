use std::{fs, path::Path};

use e1647::elab::elaborate;
use e1647::interp::{RunResult, run};
use e1647::parser::parse;

fn run_source(source: &str, seed: u64) -> RunResult {
    let parsed = parse(source);
    assert!(
        parsed.diagnostics.is_empty(),
        "parse diagnostics: {:?}",
        parsed
            .diagnostics
            .iter()
            .map(|d| d.render())
            .collect::<Vec<_>>()
    );
    let elaborated = elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "elaboration diagnostics: {:?}",
        elaborated
            .diagnostics
            .iter()
            .map(|d| d.render())
            .collect::<Vec<_>>()
    );
    run(&elaborated, seed)
}

/// The single run diagnostic of `source`, which must be `E0426`.
fn e0426(source: &str) -> String {
    let result = run_source(source, 1);
    assert_eq!(
        result.diagnostics.len(),
        1,
        "{:?}",
        result
            .diagnostics
            .iter()
            .map(|d| d.render())
            .collect::<Vec<_>>()
    );
    assert_eq!(result.diagnostics[0].code, "E0426");
    result.diagnostics[0].render()
}

/// GEN-06 select fixtures: every `tests/fixtures/select-generation/*.e`
/// runs without diagnostics and prints its `.out` file for seeds 0..16.
/// The fixtures print only seed-independent facts, so every seed must
/// agree.
#[test]
fn select_generation_fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/select-generation");
    let mut paths: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "e"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no select fixtures");
    for path in paths {
        let source = fs::read_to_string(&path).unwrap();
        let expected = fs::read_to_string(path.with_extension("out")).unwrap();
        for seed in 0..16 {
            let result = run_source(&source, seed);
            assert!(
                result.diagnostics.is_empty(),
                "{} seed {seed}: {:?}",
                path.display(),
                result
                    .diagnostics
                    .iter()
                    .map(|d| d.render())
                    .collect::<Vec<_>>()
            );
            assert_eq!(result.output, expected, "{} seed {seed}", path.display());
        }
    }
}

#[test]
fn select_weights_set_the_arm_frequencies() {
    // 3:1 weights over two single values: across 200 seeds the heavier
    // arm wins about three quarters of the draws.
    let source = r#"
struct s { v: uint(bits: 8); keep soft v == select { 3 : 10; 1 : 20; }; };
extend sys { run() is also { var x: s; gen x; print x.v; }; };
"#;
    let mut tens = 0;
    for seed in 0..200 {
        match run_source(source, seed).output.as_str() {
            "10\n" => tens += 1,
            "20\n" => {}
            other => panic!("unexpected output {other:?}"),
        }
    }
    assert!((120..=180).contains(&tens), "10 drawn {tens} times");
}

#[test]
fn action_select_draws_per_evaluation() {
    let source = r#"
extend sys {
    run() is also {
        var seen: list of uint;
        for i from 1 to 40 {
            seen.add(select { 1 : 1; 1 : 2; });
        };
        print seen.has(it == 1), seen.has(it == 2), seen.all(it in [1 .. 2]).size();
    };
};
"#;
    assert_eq!(run_source(source, 3).output, "TRUE TRUE 40\n");
}

#[test]
fn select_outside_an_equality_reports_e0426() {
    let rendered = e0426(
        r#"
struct s { v: uint(bits: 8); keep soft v == 1 or v == select { 1 : min; }; };
extend sys { run() is also { var x: s; gen x; }; };
"#,
    );
    assert!(rendered.contains("one operand of '=='"), "{rendered}");
}

#[test]
fn select_with_a_non_constant_weight_reports_e0426() {
    let rendered = e0426(
        r#"
struct s {
    w: uint(bits: 4);
    v: uint(bits: 8);
    keep soft v == select { w : min; 1 : max; };
};
extend sys { run() is also { var x: s; gen x; }; };
"#,
    );
    assert!(
        rendered.contains("select weight 'w' is not a non-negative integer constant"),
        "{rendered}"
    );
}

#[test]
fn select_with_a_negative_weight_reports_e0426() {
    let rendered = e0426(
        r#"
struct s { v: uint(bits: 8); keep soft v == select { -1 : min; 2 : max; }; };
extend sys { run() is also { var x: s; gen x; }; };
"#,
    );
    assert!(rendered.contains("select weight"), "{rendered}");
}

#[test]
fn select_range_keywords_need_a_numeric_field() {
    let rendered = e0426(
        r#"
struct s { flag: bool; keep soft flag == select { 1 : max; }; };
extend sys { run() is also { var x: s; gen x; }; };
"#,
    );
    assert!(
        rendered.contains("'max' needs a numeric field"),
        "{rendered}"
    );
}

#[test]
fn select_on_an_unsupported_field_type_reports_e0426() {
    let rendered = e0426(
        r#"
struct s { name: string; keep soft name == select { 1 : "a"; }; };
extend sys { run() is also { var x: s; gen x; }; };
"#,
    );
    assert!(
        rendered.contains("only numeric, bool and enumerated fields"),
        "{rendered}"
    );
}

#[test]
fn select_with_a_foreign_enumeral_reports_e0426() {
    let rendered = e0426(
        r#"
type color_t: [RED, GREEN];
struct s { color: color_t; keep soft color == select { 1 : PURPLE; }; };
extend sys { run() is also { var x: s; gen x; }; };
"#,
    );
    assert!(
        rendered.contains("'PURPLE' is not an enumeral of 'color_t'"),
        "{rendered}"
    );
}

#[test]
fn select_with_a_malformed_range_list_reports_e0426() {
    let rendered = e0426(
        r#"
struct s { v: uint(bits: 8); keep soft v == select { 1 : [1 .. 2 .. 3]; }; };
extend sys { run() is also { var x: s; gen x; }; };
"#,
    );
    assert!(rendered.contains("'low .. high' range"), "{rendered}");
}

#[test]
fn action_select_rejects_negative_and_all_zero_weights() {
    let negative = e0426(
        r#"
extend sys { run() is also { var x: int = select { -2 : 1; }; }; };
"#,
    );
    assert!(negative.contains("select weight"), "{negative}");
    let zero = e0426(
        r#"
extend sys { run() is also { var x: int = select { 0 : 1; 0 : 2; }; }; };
"#,
    );
    assert!(
        zero.contains("every weight of the select is zero"),
        "{zero}"
    );
}
