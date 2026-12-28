//! EX-14: enumerated type extension and sequence kinds selected by `do`.

fn run(source: &str, seed: u64) -> (String, Vec<&'static str>) {
    let parsed = e1647::parser::parse(source);
    // `parse` runs the well-formedness pass, which reports here.
    let rejected: Vec<_> = parsed.diagnostics.iter().map(|d| d.code).collect();
    if !rejected.is_empty() {
        return (String::new(), rejected);
    }
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, seed);
    let codes = result.diagnostics.iter().map(|d| d.code).collect();
    (result.output.trim().to_owned(), codes)
}

const PRELUDE: &str = "struct item_s { !value: int; };\n\
    sequence seq_s using item = item_s, created_driver = driver_u;\n\
    extend seq_s_kind_t: [INC, DEC];\n\
    extend driver_u { !count: int = 0; };\n\
    extend seq_s { when INC'kind { body() is only { driver.count += 10; out(\"inc \"); }; }; };\n\
    extend seq_s { when DEC'kind { body() is only { driver.count -= 1; out(\"dec \"); }; }; };\n\
    extend sys { driver: driver_u is instance; };\n";

#[test]
fn keeping_selects_the_kind_and_its_body_runs() {
    let source = format!(
        "{PRELUDE}extend seq_s {{ !any: seq_s; !up: INC seq_s; !lower: DEC seq_s;\n\
           body() is {{\n\
             do any keeping {{ .kind == INC }};\n\
             do any keeping {{ .kind == DEC }};\n\
             do up; do up; do lower;\n\
             out(kind, \" \", driver.count);\n\
           }}; }};"
    );
    for seed in 0..4 {
        let (output, codes) = run(&source, seed);
        assert!(codes.is_empty(), "seed {seed}: {codes:?}");
        assert_eq!(output, "inc dec inc inc dec MAIN 28", "seed {seed}");
    }
}

#[test]
fn a_sub_sequence_without_a_kind_constraint_is_not_main() {
    let source = format!(
        "{PRELUDE}extend seq_s {{ !any: seq_s;\n\
           body() is {{ var i: int; for i from 1 to 6 {{ do any; }}; out(\"done\"); }}; }};"
    );
    for seed in 0..4 {
        let (output, codes) = run(&source, seed);
        assert!(codes.is_empty(), "seed {seed}: {codes:?}");
        assert!(output.ends_with("done"), "seed {seed}: {output}");
        assert_eq!(
            output.split_whitespace().count(),
            7,
            "seed {seed}: {output}"
        );
    }
}

#[test]
fn an_extended_enumerated_type_generates_and_compares() {
    let (output, codes) = run(
        "type color_t: [RED];\n\
         extend color_t: [GREEN, BLUE];\n\
         struct s { a: color_t; b: color_t; keep a == BLUE; keep b != RED; };\n\
         extend sys { run() is also { var v: s; gen v; out(v.a, \" \", v.b != RED); }; };",
        1,
    );
    assert!(codes.is_empty(), "{codes:?}");
    assert_eq!(output, "BLUE TRUE");
}

#[test]
fn invalid_enumerated_type_extensions_are_diagnosed() {
    for (source, code) in [
        ("type c: [A, B]; extend c: [B];", "E0206"),
        ("type c: [A]; extend c: [B]; extend c: [B];", "E0206"),
        ("struct s { n: int; }; extend s: [B];", "E0981"),
        ("type n: int; extend n: [B];", "E0981"),
    ] {
        assert_eq!(run(source, 1).1, [code], "{source}");
    }
}

#[test]
fn an_undeclared_kind_has_no_solution() {
    let source = format!(
        "{PRELUDE}extend seq_s {{ !any: seq_s;\n\
           body() is {{ do any keeping {{ .kind == MUL }}; out(\"ran\"); }}; }};"
    );
    let (output, codes) = run(&source, 1);
    assert!(!output.contains("ran"), "{output}");
    assert!(!codes.is_empty() || output.contains("error["), "{output}");
}

// Every kind type declares MAIN, and two may declare the same variant.
#[test]
fn two_sequences_with_shared_kind_names_each_run() {
    let source = "struct item_s { !value: int; };\n\
        sequence a_s using item = item_s, created_driver = a_u;\n\
        sequence b_s using item = item_s, created_driver = b_u;\n\
        extend a_s_kind_t: [INC];\n\
        extend b_s_kind_t: [INC];\n\
        extend a_s { !sub: a_s; body() is { out(\"a \", kind, \" \"); do sub keeping { .kind == INC }; }; };\n\
        extend a_s { when INC'kind { body() is only { out(\"a-inc \"); }; }; };\n\
        extend b_s { !sub: b_s; body() is { out(\"b \", kind, \" \"); do sub keeping { .kind == INC }; }; };\n\
        extend b_s { when INC'kind { body() is only { out(\"b-inc \"); }; }; };\n\
        extend sys { a: a_u is instance; b: b_u is instance; };";
    let (output, codes) = run(source, 1);
    assert!(codes.is_empty(), "{codes:?}");
    assert_eq!(output, "a MAIN a-inc b MAIN b-inc");
}

#[test]
fn a_shared_enumeral_name_takes_the_compared_type() {
    let (output, codes) = run(
        "type a_t: [X, MAIN];\n\
         type b_t: [MAIN, Y];\n\
         struct s { j: a_t; k: b_t; keep j == MAIN; keep k == MAIN; };\n\
         extend sys { run() is also { var v: s; gen v; out(v.j == MAIN, v.k != MAIN); }; };",
        1,
    );
    assert!(codes.is_empty(), "{codes:?}");
    assert_eq!(output, "TRUEFALSE");
}
