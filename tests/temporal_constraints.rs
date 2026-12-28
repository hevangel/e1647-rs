//! GEN-12: a temporal `keep` obligation is reported precisely (`E0743`)
//! instead of failing to parse or being evaluated as a value.

use e1647::parser::parse;

fn codes(constraint: &str) -> Vec<&'static str> {
    let source = format!(
        "<'\nextend sys {{\n    x : uint(bits: 4);\n    event e;\n    {constraint}\n    \
         y : uint;\n}};\n'>\n"
    );
    parse(&source).diagnostics.iter().map(|d| d.code).collect()
}

#[test]
fn every_temporal_form_reports_one_precise_diagnostic() {
    for constraint in [
        "keep @sys.any => x > 1;",
        "keep x > 1 @sys.any;",
        "keep soft x == 1 @e;",
        "keep @e;",
        "keep cycle @sys.any;",
        "keep eventually x > 1;",
        "keep true(x > 1) => true(x < 5);",
        "keep rise(x);",
        "keep x > 1 => fall(x);",
        "keep change(x);",
        "keep x > delay(1);",
        "keep fail x > 1;",
        "keep detach({x > 1; x < 3});",
        "keep {x > 1; x < 3};",
        "keep {x > 1; x < 3} @e;",
        "keep x > 1 exec { out(1) };",
    ] {
        assert_eq!(codes(constraint), ["E0743"], "{constraint}");
    }
}

#[test]
fn ordinary_constraints_are_not_temporal() {
    for constraint in [
        "keep x > 1;",
        "keep x in [1..3];",
        "keep x == 1 => TRUE;",
        "keep soft x == {1; 2}.sum(it);",
    ] {
        assert!(!codes(constraint).contains(&"E0743"), "{constraint}");
    }
}
