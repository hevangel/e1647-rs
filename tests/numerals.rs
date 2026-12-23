//! Based numerals and MVL literals (LANG-01): parsing, evaluation and the
//! documented rejection boundaries.

use e1647::elab::elaborate;
use e1647::hdl::Mvl;
use e1647::interp::run;
use e1647::numeral::{Based, NumeralError, parse_based};
use e1647::parser::parse;

fn mvl(text: &str) -> String {
    match parse_based(text) {
        Ok(Based::Mvl(vector)) => vector.render(),
        other => panic!("{text}: expected an MVL vector, got {other:?}"),
    }
}

fn int(text: &str) -> u128 {
    match parse_based(text) {
        Ok(Based::Int(value)) => value,
        other => panic!("{text}: expected an integer, got {other:?}"),
    }
}

#[test]
fn based_integers_follow_base_and_underscores() {
    assert_eq!(int("8'hFF"), 255);
    assert_eq!(int("'h10"), 16);
    assert_eq!(int("8'b1010_1010"), 170);
    assert_eq!(int("1_0'd1_000"), 1000);
    assert_eq!(int("6'o77"), 63);
    assert_eq!(int("8'hff"), 255);
    assert_eq!(int("4'b0"), 0);
    assert_eq!(
        int("8'h00FF"),
        255,
        "leading zero digits above the size are fine"
    );
}

#[test]
fn mvl_digits_expand_to_every_bit_of_the_digit() {
    assert_eq!(mvl("8'b10x1"), "8'b000010x1");
    assert_eq!(mvl("4'hZ"), "4'bzzzz");
    assert_eq!(mvl("6'oX7"), "6'bxxx111");
    assert_eq!(mvl("8'hxF"), "8'bxxxx1111");
    assert_eq!(mvl("4'bulhw"), "4'bulhw");
    assert_eq!(mvl("1'bn"), "1'bn");
    assert_eq!(mvl("4'bZ_1"), "4'b00z1");
}

#[test]
fn unsized_literals_have_the_default_width() {
    assert_eq!(mvl("'b1z"), format!("32'b{}1z", "0".repeat(30)));
    let wide = format!("'h{}", "x".repeat(10));
    assert_eq!(mvl(&wide), format!("40'b{}", "x".repeat(40)));
}

#[test]
fn short_digits_extend_with_zero_not_the_leading_unknown() {
    assert_eq!(mvl("8'bx"), "8'b0000000x");
}

#[test]
fn known_levels_read_as_an_unsigned_integer() {
    let Ok(Based::Mvl(vector)) = parse_based("4'bl1h0") else {
        panic!("expected an MVL vector");
    };
    assert_eq!(vector.bits[0], Mvl::L);
    assert_eq!(vector.known_value(), Ok(0b0110));
    let Ok(Based::Mvl(vector)) = parse_based("4'b1x01") else {
        panic!("expected an MVL vector");
    };
    assert_eq!(vector.known_value(), Err(1));
}

#[test]
fn malformed_literals_get_precise_errors() {
    assert_eq!(parse_based("0'b1"), Err(NumeralError::ZeroSize));
    assert!(matches!(
        parse_based("99999'b1"),
        Err(NumeralError::BadSize(_))
    ));
    assert_eq!(parse_based("8'b"), Err(NumeralError::NoDigits));
    assert!(matches!(
        parse_based("4'b12"),
        Err(NumeralError::BadDigit { digit: '2', .. })
    ));
    assert!(matches!(
        parse_based("4'o8"),
        Err(NumeralError::BadDigit { digit: '8', .. })
    ));
    assert!(matches!(
        parse_based("4'dx"),
        Err(NumeralError::BadDigit { digit: 'x', .. })
    ));
    assert_eq!(
        parse_based("4'hFF"),
        Err(NumeralError::TooWide {
            significant: 8,
            size: 4
        })
    );
    assert_eq!(
        parse_based("8'd256"),
        Err(NumeralError::TooWide {
            significant: 9,
            size: 8
        })
    );
    assert_eq!(
        parse_based("4'b1xxxx"),
        Err(NumeralError::TooWide {
            significant: 5,
            size: 4
        })
    );
    assert_eq!(
        parse_based("'d999999999999999999999999999999999999999999"),
        Err(NumeralError::DecimalOverflow)
    );
    assert_eq!(
        parse_based(&format!("'h8{}", "0".repeat(31))),
        Err(NumeralError::DecimalOverflow)
    );
}

#[test]
fn error_codes_are_stable() {
    assert_eq!(NumeralError::ZeroSize.code(), "E0500");
    assert_eq!(NumeralError::NoDigits.code(), "E0501");
    assert_eq!(NumeralError::BadBase('q').code(), "E0502");
    assert_eq!(
        NumeralError::BadDigit {
            digit: '2',
            base: 'b'
        }
        .code(),
        "E0503"
    );
    assert_eq!(
        NumeralError::TooWide {
            significant: 2,
            size: 1
        }
        .code(),
        "E0504"
    );
    assert_eq!(NumeralError::DecimalOverflow.code(), "E0505");
}

fn parse_codes(source: &str) -> Vec<String> {
    parse(source)
        .diagnostics
        .iter()
        .map(|d| format!("{}:{}", d.code, d.message))
        .collect()
}

#[test]
fn parser_diagnoses_bad_literals_before_runtime() {
    let codes = parse_codes("struct s { a: uint; keep a == 4'hFF; };");
    assert_eq!(codes.len(), 1, "{codes:?}");
    assert!(codes[0].starts_with("E0504:"), "{codes:?}");
    let codes = parse_codes("struct s { a: uint; keep a == 0'b1; };");
    assert!(codes[0].starts_with("E0500:"), "{codes:?}");
    assert!(parse_codes("struct s { a: uint; keep a == 8'b10x1; };").is_empty());
}

struct Outcome {
    output: String,
    diagnostics: Vec<String>,
}

fn run_body(body: &str) -> Outcome {
    let source = format!("extend sys {{\n    run() is also {{\n        {body}\n    }};\n}};\n");
    let parsed = parse(&source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = elaborate(&parsed.declarations);
    assert!(elaborated.diagnostics.is_empty());
    let result = run(&elaborated, 1);
    Outcome {
        output: result.output,
        diagnostics: result
            .diagnostics
            .iter()
            .map(|d| format!("{}:{}", d.code, d.message))
            .collect(),
    }
}

#[test]
fn mvl_values_print_and_compare_by_state() {
    let outcome = run_body(
        "out(8'b10x1, \" \", 4'hZ, \"\\n\"); \
         out(8'b10x1 == 8'b10x1, \" \", 8'b10x1 == 8'b10z1, \" \", 8'b10x1 != 8'b10z1, \"\\n\");",
    );
    assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
    assert_eq!(outcome.output, "8'b000010x1 4'bzzzz\nTRUE FALSE TRUE\n");
}

#[test]
fn known_mvl_levels_take_part_in_arithmetic() {
    let outcome = run_body("out(4'bl1h0 + 1, \" \", 4'bh == 1, \"\\n\");");
    assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
    assert_eq!(outcome.output, "7 TRUE\n");
}

#[test]
fn unknown_mvl_bits_are_rejected_in_arithmetic() {
    let outcome = run_body("out(8'b10x1 + 1);");
    assert_eq!(outcome.diagnostics.len(), 1, "{:?}", outcome.diagnostics);
    assert!(outcome.diagnostics[0].starts_with("E0507:"));
    let outcome = run_body("out(8'b10x1 == 3);");
    assert!(outcome.diagnostics[0].starts_with("E0507:"));
}

#[test]
fn sized_non_mvl_literals_check_their_size_at_run_time() {
    let outcome = run_body("out(8'hFF, \" \", 1'b1, \"\\n\");");
    assert!(outcome.diagnostics.is_empty());
    assert_eq!(outcome.output, "255 1\n");
}

/// Fixtures under `tests/fixtures/numerals`: parse diagnostics when the
/// source has any, otherwise run diagnostics (`OK` when none) followed by
/// the program output, compared against the `.expected` file.
#[test]
fn numeral_fixtures() {
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/numerals");
    let mut paths: Vec<_> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "e"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    for path in paths {
        let parsed = parse(&std::fs::read_to_string(&path).unwrap());
        let mut actual = String::new();
        if parsed.diagnostics.is_empty() {
            let elaborated = elaborate(&parsed.declarations);
            assert!(elaborated.diagnostics.is_empty(), "{path:?}");
            let result = run(&elaborated, 1);
            if result.diagnostics.is_empty() {
                actual.push_str("OK\n");
            }
            for diagnostic in &result.diagnostics {
                actual.push_str(&format!("{}\n", diagnostic.render()));
            }
            actual.push_str("-- output --\n");
            actual.push_str(&result.output);
        } else {
            for diagnostic in &parsed.diagnostics {
                actual.push_str(&format!("{}\n", diagnostic.render()));
            }
        }
        let expected_path = path.with_extension("expected");
        if std::env::var_os("E1647_BLESS").is_some() {
            std::fs::write(&expected_path, &actual).unwrap();
        }
        assert_eq!(
            actual,
            std::fs::read_to_string(&expected_path).unwrap(),
            "{path:?}"
        );
    }
}
