//! GEN-04: `gen` of a nested path solves under the constraints of every
//! enclosing instance, including those that read sibling fields.

fn run(source: &str, seed: u64) -> (String, Vec<&'static str>) {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, seed);
    let codes = result.diagnostics.iter().map(|d| d.code).collect();
    (result.output, codes)
}

fn assert_all_true(source: &str) {
    for seed in 0..8 {
        let (output, codes) = run(source, seed);
        assert!(codes.is_empty(), "seed {seed}: {codes:?}");
        assert!(
            !output.is_empty() && output.lines().all(|line| line == "TRUE"),
            "seed {seed}: {output}"
        );
    }
}

const LEAF: &str = "struct leaf { v: uint(bits: 6); w: uint(bits: 6); };\n\
                    struct mid { x: leaf; y: leaf; };\n";

#[test]
fn a_deep_path_takes_constraints_from_every_level() {
    assert_all_true(&format!(
        "{LEAF}struct top {{ m: mid; low: uint(bits: 6);\n\
           keep low == 40; keep m.x.v > low; }};\n\
         extend mid {{ keep x.w == 3; }};\n\
         extend leaf {{ keep v < 50; }};\n\
         extend sys {{ run() is also {{\n\
           var t: top; gen t; var i: int;\n\
           for i from 1 to 5 {{\n\
             gen t.m.x;\n\
             out(t.m.x.v > 40 and t.m.x.v < 50 and t.m.x.w == 3, \"\\n\");\n\
           }};\n\
         }}; }};"
    ));
}

// The relations sit in a `when` view switched on after the objects exist,
// so that only the path generations have to satisfy them.
#[test]
fn sibling_values_constrain_a_generated_path() {
    assert_all_true(&format!(
        "{LEAF}struct top {{ mode: [plain, linked]; keep soft mode == plain;\n\
           p: leaf; q: leaf; m: mid;\n\
           when linked'mode {{\n\
             keep p.v < q.v; keep m.x.v + m.y.v == 30;\n\
           }}; }};\n\
         extend sys {{ run() is also {{\n\
           var t: top; gen t; t.mode = linked; t.q.v = 9; t.m.y.v = 12;\n\
           var i: int;\n\
           for i from 1 to 5 {{\n\
             gen t.p; out(t.p.v < t.q.v, \"\\n\");\n\
             gen t.m.x; out(t.m.x.v + t.m.y.v == 30, \"\\n\");\n\
           }};\n\
         }}; }};"
    ));
}

#[test]
fn a_method_generating_its_own_field_honours_sibling_constraints() {
    assert_all_true(&format!(
        "{LEAF}struct top {{ mode: [plain, linked]; keep soft mode == plain;\n\
           p: leaf; q: leaf;\n\
           when linked'mode {{ keep p.v < q.v; }};\n\
           again() is {{ var i: int; for i from 1 to 8 {{ gen p; out(p.v < q.v, \"\\n\"); }}; }}; }};\n\
         extend sys {{ run() is also {{\n\
           var t: top; gen t; t.mode = linked; t.q.v = 5; t.again();\n\
         }}; }};"
    ));
}

#[test]
fn an_unsatisfiable_connected_path_reports_no_solution() {
    for keep in [
        "keep m.x.v < m.y.v; keep m.y.v == 0",
        // Regenerating `m.x` in place cannot make it the same object as
        // its sibling.
        "keep m.x == m.y",
    ] {
        let source = format!(
            "{LEAF}struct top {{ m: mid; {keep}; }};\n\
             extend sys {{ run() is also {{ var t: top; gen t.m.x; out(\"generated\"); }}; }};"
        );
        let (output, codes) = run(&source, 1);
        assert_eq!(output, "", "{keep}");
        assert_eq!(codes, ["E0407"], "{keep}");
    }
}

#[test]
fn a_path_through_a_scalar_is_still_rejected() {
    let source = format!(
        "{LEAF}struct top {{ m: mid; }};\n\
         extend sys {{ run() is also {{ var t: top; gen t; gen t.m.x.v.z; }}; }};"
    );
    assert_eq!(run(&source, 1).1, ["E0402"]);
}
