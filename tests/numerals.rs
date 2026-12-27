//! Based numerals and MVL literals (LANG-01): parsing, evaluation and the
//! documented rejection boundaries.

use e1647::elab::elaborate;
use e1647::hdl::Mvl;
use e1647::interp::run;
use e1647::numeral::{
    Based, BitwiseOp, IntegerRead, MvlVector, NumeralError, parse_based, parse_based_vector,
};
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
    assert_eq!(vector.integer_value(), IntegerRead::Value(0b0110));
    let Ok(Based::Mvl(vector)) = parse_based("4'b1x01") else {
        panic!("expected an MVL vector");
    };
    assert_eq!(vector.integer_value(), IntegerRead::Unknown(1));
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
    // A binary, octal or hexadecimal literal over 127 bits is a wide vector
    // of known bits; only decimal stays limited to 127 bits.
    let Ok(Based::Mvl(wide)) = parse_based(&format!("'h8{}", "0".repeat(31))) else {
        panic!("expected a 128-bit vector");
    };
    assert_eq!(wide.width(), 128);
    assert_eq!(wide.integer_value(), IntegerRead::TooWide);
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

fn vec_of(text: &str) -> MvlVector {
    match parse_based(text) {
        Ok(Based::Mvl(vector)) => vector,
        other => panic!("{text}: expected an MVL vector, got {other:?}"),
    }
}

fn bit_op(a: char, b: char, op: BitwiseOp) -> char {
    let one = |bit: char| parse_based_vector(&format!("1'b{bit}")).unwrap();
    let result = one(a).bitwise(&one(b), op);
    result.unwrap().render().chars().last().unwrap()
}

#[test]
fn nine_state_tables_follow_the_documented_rules() {
    use BitwiseOp::{And, Or, Xor};
    // Weak levels act like their strong value; every unknown acts like x.
    for (weak, strong) in [('l', '0'), ('h', '1')] {
        for other in "01uxzwlhn".chars() {
            for op in [And, Or, Xor] {
                assert_eq!(bit_op(weak, other, op), bit_op(strong, other, op));
                assert_eq!(bit_op(other, weak, op), bit_op(other, strong, op));
            }
        }
    }
    for unknown in "zwn".chars() {
        for other in "01uxzwlhn".chars() {
            for op in [And, Or, Xor] {
                assert_eq!(bit_op(unknown, other, op), bit_op('x', other, op));
            }
        }
    }
    // and: 0 dominates, then u, then x.
    assert_eq!(bit_op('0', 'u', And), '0');
    assert_eq!(bit_op('0', 'x', And), '0');
    assert_eq!(bit_op('1', '1', And), '1');
    assert_eq!(bit_op('1', 'u', And), 'u');
    assert_eq!(bit_op('u', 'x', And), 'u');
    assert_eq!(bit_op('1', 'x', And), 'x');
    // or: 1 dominates, then u, then x.
    assert_eq!(bit_op('1', 'u', Or), '1');
    assert_eq!(bit_op('1', 'x', Or), '1');
    assert_eq!(bit_op('0', '0', Or), '0');
    assert_eq!(bit_op('0', 'u', Or), 'u');
    assert_eq!(bit_op('u', 'x', Or), 'u');
    assert_eq!(bit_op('0', 'x', Or), 'x');
    // xor: u, then x, then the exclusive or.
    assert_eq!(bit_op('1', '0', Xor), '1');
    assert_eq!(bit_op('1', '1', Xor), '0');
    assert_eq!(bit_op('u', 'x', Xor), 'u');
    assert_eq!(bit_op('0', 'x', Xor), 'x');
    assert_eq!(vec_of("9'b01uxzwlhn").complement().render(), "9'b10uxxx10x");
}

#[test]
fn vector_slices_shifts_and_concatenation_use_lsb_zero_numbering() {
    let v = vec_of("8'b10x1_0z01");
    assert_eq!(v.slice(3, 0).unwrap().render(), "4'b0z01");
    assert_eq!(v.slice(7, 4).unwrap().render(), "4'b10x1");
    assert_eq!(v.bit(5).unwrap().render(), "1'bx");
    assert!(v.slice(8, 0).is_none());
    assert!(v.slice(2, 3).is_none());
    assert_eq!(v.shift_left(3).render(), "8'b10z01000");
    assert_eq!(v.shift_right(3).render(), "8'b00010x10");
    assert_eq!(v.shift_left(9).render(), "8'b00000000");
    let joined = MvlVector::concat(&[vec_of("2'bx1"), vec_of("3'bz00")]).unwrap();
    assert_eq!(joined.render(), "5'bx1z00");
    let too_wide = vec![vec_of("4096'bx"), vec_of("1'bx")];
    assert!(MvlVector::concat(&too_wide).is_none());
}

#[test]
fn vector_operators_run_on_wide_vectors() {
    let wide = format!("{}'b{}", 300, "x".repeat(300));
    let outcome = run_body(&format!(
        "out(({wide} & 300'b0)[1:0], \" \", (~({wide}))[1:0], \" \", ({wide} >> 299)[1:0], \" \", \
         {wide}[299:298], \"\\n\");"
    ));
    assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
    assert_eq!(outcome.output, "2'b00 2'bxx 2'b0x 2'bxx\n");
}

#[test]
fn vector_operator_errors_have_codes() {
    let outcome = run_body("out(8'b10x1 & 4'b1010);");
    assert!(
        outcome.diagnostics[0].starts_with("E0782:"),
        "{:?}",
        outcome.diagnostics
    );
    let outcome = run_body("out(8'b10x1[8:0]);");
    assert!(
        outcome.diagnostics[0].starts_with("E0780:"),
        "{:?}",
        outcome.diagnostics
    );
    let outcome = run_body("out(8'b10x1[9]);");
    assert!(
        outcome.diagnostics[0].starts_with("E0780:"),
        "{:?}",
        outcome.diagnostics
    );
    let outcome = run_body("var n: int = -1; out(8'b10x1 << n);");
    assert!(
        outcome.diagnostics[0].starts_with("E0780:"),
        "{:?}",
        outcome.diagnostics
    );
    let outcome = run_body("var n: int = 5; out(%{8'b10x1, n});");
    assert!(
        outcome.diagnostics[0].starts_with("E0783:"),
        "{:?}",
        outcome.diagnostics
    );
    let big = "4000'bx";
    let outcome = run_body(&format!("out(%{{{big}, {big}}});"));
    assert!(
        outcome.diagnostics[0].starts_with("E0784:"),
        "{:?}",
        outcome.diagnostics
    );
}

#[test]
fn vector_with_integer_keeps_the_integer_rule() {
    let outcome = run_body("out(4'bl1h0 & 5, \" \", 4'b1x00 & 5);");
    assert_eq!(outcome.diagnostics.len(), 1, "{:?}", outcome.diagnostics);
    assert!(outcome.diagnostics[0].starts_with("E0507:"));
}

fn static_codes(source: &str) -> Vec<String> {
    let parsed = parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    e1647::typing::check_types(&elaborated)
        .iter()
        .map(|d| format!("{}:{}", d.code, d.message))
        .collect()
}

#[test]
fn static_typing_reports_vector_mismatches_before_run_time() {
    let wrap = |body: &str| format!("struct s {{ f: bool; m() is {{ {body} }}; }};\n");
    let codes = static_codes(&wrap("var b: bool = 8'b10x1;"));
    assert_eq!(codes.len(), 1, "{codes:?}");
    assert!(
        codes[0].starts_with("E0220:") && codes[0].contains("MVL vector (8 bits)"),
        "{codes:?}"
    );
    let codes = static_codes(&wrap("me.f = 4'bz;"));
    assert!(codes[0].starts_with("E0220:"), "{codes:?}");
    let codes = static_codes(&wrap("var v := 8'b10x1 & 4'b1010;"));
    assert!(codes[0].starts_with("E0782:"), "{codes:?}");
    let codes = static_codes(&wrap("var v := 8'b10x1[9:2];"));
    assert!(codes[0].starts_with("E0780:"), "{codes:?}");
    let codes = static_codes(&wrap("var n: int = 1; var v := %{8'b1x, n};"));
    assert!(codes[0].starts_with("E0783:"), "{codes:?}");
    // Accepted: widths line up, vectors read as numbers where integers go.
    assert!(
        static_codes(&wrap(
            "var i: uint = 4'bh0l1; var v := %{8'b1x, 4'hF, true} & 13'b0;"
        ))
        .is_empty()
    );
    assert!(
        static_codes(&wrap(
            "var v := ~8'b10x1 | 8'b1; var w := v[3:0]; var x := w[0];"
        ))
        .is_empty()
    );
}

#[test]
fn width_on_store_checks_sized_slots() {
    let outcome = run_body("var a: uint(bits: 4) = 8'bzzzzzzzz;");
    assert!(
        outcome.diagnostics[0].starts_with("E0781:"),
        "{:?}",
        outcome.diagnostics
    );
    let outcome = run_body("var a: uint(bits: 4) = 8'b0001x000;");
    assert!(
        outcome.diagnostics[0].starts_with("E0781:"),
        "{:?}",
        outcome.diagnostics
    );
    let outcome = run_body("var a: uint(bits: 4) = 8'b0001l001; out(a);");
    assert!(
        outcome.diagnostics[0].starts_with("E0781:"),
        "{:?}",
        outcome.diagnostics
    );
    let outcome = run_body(
        "var a: uint(bits: 4) = 8'b00000h01; var b: byte = 16'b00000000h1111111; out(a, \" \", b);",
    );
    assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
    assert_eq!(outcome.output, "5 255");
    let outcome = run_body("var a: uint(bits: 4) = 4'b1x01;");
    assert!(
        outcome.diagnostics[0].starts_with("E0506:"),
        "{:?}",
        outcome.diagnostics
    );
}

#[test]
fn static_width_check_covers_constants_and_list_adds() {
    let wrap = |body: &str| format!("define W 2;\nstruct s {{ m() is {{ {body} }}; }};\n");
    for body in [
        "var a: uint(bits: W * 2) = 8'b000h0001;",
        "var l: list of uint(bits: 4); l.add(5'b1h000);",
        "var l: list of uint(bits: 4); l[0] = 5'b1h000;",
        "var a: uint(bits: 4); a = 5'b1h000;",
    ] {
        let codes = static_codes(&wrap(body));
        assert_eq!(codes.len(), 1, "{body}: {codes:?}");
        assert!(codes[0].starts_with("E0781:"), "{body}: {codes:?}");
    }
    assert!(static_codes(&wrap("var a: uint(bits: W * 2) = 8'b0000h001;")).is_empty());
}

#[test]
fn typeof_of_an_mvl_literal_is_rejected() {
    let codes = |literal: &str| -> Vec<&'static str> {
        let source = format!("struct s {{ m() is {{ var a: typeof({literal}); }}; }};\n");
        parse(&source).diagnostics.iter().map(|d| d.code).collect()
    };
    assert_eq!(codes("8'b10x1"), ["E0862"]);
    assert_eq!(codes("(4'bz)"), ["E0862"]);
    assert!(codes("8'hFF").is_empty());
}

#[test]
fn casts_apply_the_store_width_rule() {
    let outcome = run_body("var v := 8'b0000h001; out(v.as_a(uint(bits: 4)) + 1);");
    assert_eq!(outcome.output, "10", "{:?}", outcome.diagnostics);
    for (body, code) in [
        (
            "var v := 8'b000h0001; out(v.as_a(uint(bits: 4)));",
            "E0781:",
        ),
        ("var v := 4'bx; out(v.as_a(uint));", "E0506:"),
        ("var v := 4'bh; out(v.as_a(string));", "E0506:"),
        ("var v := 4'bh; out(v.as_a(bool));", "E0506:"),
        (
            "var l := {8'b000h0001}; out(l.as_a(list of uint(bits: 4)));",
            "E0781:",
        ),
    ] {
        let outcome = run_body(body);
        assert!(
            outcome.diagnostics[0].starts_with(code),
            "{body}: {:?}",
            outcome.diagnostics
        );
    }
}

#[test]
fn a_sign_reads_a_vector_as_an_integer() {
    let outcome = run_body("var v := 4'bh; out(-v); out(+v);");
    assert_eq!(outcome.output, "-11", "{:?}", outcome.diagnostics);
    let outcome = run_body("var v := 4'bx; out(-v);");
    assert!(outcome.diagnostics[0].starts_with("E0507:"));
}

#[test]
fn assigning_a_bit_or_slice_of_a_vector_is_rejected() {
    for body in [
        "var a := 4'bh; a[0] = 1'bh;",
        "var a := 4'bh; a[1:0] = 2'bh;",
    ] {
        let outcome = run_body(body);
        assert!(
            outcome.diagnostics[0].starts_with("E0863:"),
            "{body}: {:?}",
            outcome.diagnostics
        );
    }
}
