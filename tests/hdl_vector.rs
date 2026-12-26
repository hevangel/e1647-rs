//! HDL-03: packed-vector transport at the e port boundary, driven through
//! the injected signal history. The live half (the C bridge's CAPS, GETV
//! and SETV against xezim) runs only in the CI job check-hdl-profile.

use e1647::hdl::{InjectedSignals, parse_vector_digits};

fn run(source: &str, signals: InjectedSignals) -> (String, Vec<String>) {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run_with_signals(&elaborated, 1, signals);
    (
        result.output,
        result.diagnostics.iter().map(|d| d.render()).collect(),
    )
}

fn vector(digits: &str) -> e1647::numeral::MvlVector {
    parse_vector_digits(digits).unwrap()
}

const UNIT: &str = r#"
unit dut_u {
    narrow: inout simple_port of uint(bits:4) is instance;
    keep narrow.hdl_path() == "top.narrow";
    word: inout simple_port of uint is instance;
    keep word.hdl_path() == "top.word";
    flag: inout simple_port of bool is instance;
    keep flag.hdl_path() == "top.flag";
    rd: in simple_port of uint(bits:8) is instance;
    keep rd.hdl_path() == "top.rd";
};
"#;

fn program(body: &str) -> String {
    format!("{UNIT}extend sys {{ d: dut_u is instance; run() is also {{ {body} }}; }};\n")
}

#[test]
fn unknown_and_wide_signals_read_as_mvl_vectors() {
    let mut signals = InjectedSignals::new();
    signals
        .at_vector("top.narrow", 0, vector("1xz0"))
        .at_vector("top.word", 0, vector(&"1".repeat(40)))
        .at_vector("top.rd", 0, vector("00001111"));
    let (output, diagnostics) = run(
        &program(
            "out(d.narrow$, \"\\n\"); out(d.word$ == 40'hff_ffff_ffff, \"\\n\"); \
             out(d.rd$, \"\\n\");",
        ),
        signals,
    );
    assert_eq!(diagnostics, Vec::<String>::new());
    // A known vector of at most 32 bits reads as an integer (the live
    // bridge keeps those on its integer path); the others stay vectors.
    assert_eq!(output, "4'b1xz0\nTRUE\n15\n");
}

#[test]
fn a_read_width_mismatch_is_e0800() {
    let mut signals = InjectedSignals::new();
    signals.at_vector("top.narrow", 0, vector("1xz0x"));
    let (output, diagnostics) = run(&program("out(d.narrow$, \"\\n\");"), signals);
    assert_eq!(output, "");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0].contains("E0800"), "{diagnostics:?}");
    assert!(diagnostics[0].contains("4 bits wide"), "{diagnostics:?}");
}

#[test]
fn vector_writes_reach_the_signal_and_read_back() {
    let (output, diagnostics) = run(
        &program(
            "d.narrow$ = 4'b10xz; out(d.narrow$, \"\\n\"); \
             d.word$ = 36'hz_0000_0001; out(d.word$, \"\\n\");",
        ),
        InjectedSignals::new(),
    );
    assert_eq!(diagnostics, Vec::<String>::new());
    let wide = format!("36'bzzzz{}1\n", "0".repeat(31));
    assert_eq!(output, format!("4'b10xz\n{wide}"));
}

#[test]
fn vector_write_diagnostics() {
    let cases = [
        ("d.narrow$ = 8'b0000_000x;", "E0800"),
        ("d.flag$ = 2'b1x;", "E0429"),
        ("d.rd$ = 8'b0000_000x;", "E0428"),
    ];
    for (body, code) in cases {
        let (output, diagnostics) = run(&program(body), InjectedSignals::new());
        assert_eq!(output, "", "{body}");
        assert_eq!(diagnostics.len(), 1, "{body}: {diagnostics:?}");
        assert!(diagnostics[0].contains(code), "{body}: {diagnostics:?}");
    }
}

#[test]
fn integer_reads_of_unknown_signals_stay_errors() {
    let mut signals = InjectedSignals::new();
    signals.at_vector("top.narrow", 0, vector("1xz0"));
    let (output, diagnostics) = run(&program("out(hdl_get(\"top.narrow\"), \"\\n\");"), signals);
    assert_eq!(output, "");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0].contains("E0408"), "{diagnostics:?}");
    assert!(diagnostics[0].contains("4'b1xz0"), "{diagnostics:?}");
}
