use e1647::lexer::{KEYWORDS, TokenKind, is_keyword, tokenize};
use std::collections::BTreeSet;

/// The single-token keyword spellings of the reference grammar
/// (`external/specman-e-parser/specman.flex`, MIT licensed), transcribed for
/// this cross-check. Deviations in `KEYWORDS`, as documented there: the
/// IEEE 1647 predefined types `real` and `string` are added; the clause 8
/// keyword `template` (Table 8) is added — the reference grammar predates
/// it; the words 2019's Table 8 added (`annotation`, `chosen_from`,
/// `conditions`, `implementing`, `in_table`, `interface`, `numeric_type`,
/// `repeatable`) are added; the multi-word
/// reference keywords (`is a`, `is not a`, `state machine`, `C export`,
/// `C routine`) are not single-token keywords.
const REFERENCE_KEYWORDS: &[&str] = &[
    "while",
    "repeat",
    "until",
    "for",
    "reverse",
    "in",
    "from",
    "down",
    "do",
    "to",
    "line",
    "file",
    "matching",
    "break",
    "continue",
    "with",
    "when",
    "struct",
    "unit",
    "enclosing",
    "using",
    "each",
    "prev",
    "index",
    "within",
    "gen",
    "before",
    "not",
    "range",
    "empty",
    "now",
    "or",
    "and",
    "nxor",
    "xor",
    "nor",
    "nand",
    "all",
    "first",
    "of",
    "me",
    "it",
    "keeping",
    "keep",
    "like",
    "extend",
    "bind",
    "simple",
    "port",
    "method",
    "list",
    "bits",
    "bytes",
    "type",
    "cycle",
    "detach",
    "true",
    "false",
    "rise",
    "fall",
    "change",
    "delay",
    "consume",
    "fail",
    "eventually",
    "start",
    "compute",
    "return",
    "print",
    "emit",
    "wait",
    "sync",
    "only",
    "also",
    "undefined",
    "event",
    "package",
    "private",
    "protected",
    "sequence",
    "that",
    "check",
    "assume",
    "expect",
    "assert",
    "step",
    "new",
    "as_a",
    "as_computed",
    "soft",
    "import",
    "key",
    "on",
    "exec",
    "if",
    "then",
    "else",
    "try",
    "case",
    "default",
    "is",
    "cover",
    "global",
    "no_collect",
    "per_unit_instance",
    "e_path",
    "radix",
    "dec",
    "hex",
    "bin",
    "text",
    "weight",
    "at_least",
    "ignore",
    "illegal",
    "no_trace",
    "num_of_buckets",
    "per_instance",
    "cross",
    "transition",
    "int",
    "uint",
    "bit",
    "byte",
    "nibble",
    "time",
    "bool",
    "var",
    "force",
    "release",
    "instance",
    "item",
    "state_machine",
    "routine",
    "c_export",
    "c_routine",
    "define",
    "as",
    "select",
    "TRUE",
    "FALSE",
    "NULL",
    "real",
    "string",
    "template",
    // Table 8 of the 2019 standard (4.2.6.4) — new in 2019.
    "annotation",
    "chosen_from",
    "conditions",
    "implementing",
    "in_table",
    "interface",
    "numeric_type",
    "repeatable",
];

fn kinds(source: &str) -> Vec<TokenKind> {
    tokenize(source)
        .expect("valid source")
        .into_iter()
        .map(|token| token.kind)
        .collect()
}

/// The single-word keyword entries Table 8 of the 2019 standard added.
const KEYWORDS_2019: &[&str] = &[
    "annotation",
    "chosen_from",
    "conditions",
    "implementing",
    "in_table",
    "interface",
    "numeric_type",
    "repeatable",
];

#[test]
fn tokenizes_2019_keywords() {
    for keyword in KEYWORDS_2019 {
        let tokens = tokenize(keyword).expect("keyword is valid source");
        assert_eq!(
            tokens.len(),
            1,
            "'{keyword}' must be one token, got {tokens:?}"
        );
        assert_eq!(
            tokens[0].kind,
            TokenKind::Keyword((*keyword).to_owned()),
            "'{keyword}' did not lex as a keyword"
        );
    }
}

#[test]
fn keywords_match_reference_grammar_set() {
    let declared: BTreeSet<&str> = KEYWORDS.iter().copied().collect();
    let reference: BTreeSet<&str> = REFERENCE_KEYWORDS.iter().copied().collect();
    let extra: Vec<&str> = declared.difference(&reference).copied().collect();
    let missing: Vec<&str> = reference.difference(&declared).copied().collect();
    assert!(
        extra.is_empty() && missing.is_empty(),
        "KEYWORDS drifted from the transcribed reference grammar set; extra: {extra:?}, missing: {missing:?}. \
         Update both lists deliberately and record the reason."
    );
}

#[test]
fn every_declared_keyword_lexes_as_keyword() {
    for keyword in KEYWORDS {
        let tokenized = tokenize(keyword).expect("keyword is valid source");
        assert_eq!(
            tokenized.len(),
            1,
            "'{keyword}' must be one token, got {tokenized:?}"
        );
        assert_eq!(
            tokenized[0].kind,
            TokenKind::Keyword((*keyword).to_owned()),
            "'{keyword}' did not lex as a keyword"
        );
        assert!(is_keyword(keyword), "is_keyword disagrees with KEYWORDS");
    }
}

#[test]
fn packet_example_tokenizes() {
    let source = include_str!("../examples/packet.e");
    let tokens = tokenize(source).expect("valid input");
    assert!(
        tokens
            .iter()
            .any(|t| t.kind == TokenKind::Keyword("struct".into()))
    );
    assert!(
        tokens
            .iter()
            .any(|t| t.kind == TokenKind::Keyword("keep".into()))
    );
    assert!(
        tokens
            .iter()
            .any(|t| t.kind == TokenKind::Number("128".into()))
    );
    assert!(
        tokens
            .iter()
            .any(|t| t.kind == TokenKind::Identifier("addr".into()))
    );
}

#[test]
fn keywords_are_recognized_exactly() {
    let parsed = kinds("struct unit extend keep like list of bits uint int bool string TRUE NULL");
    assert!(parsed.iter().all(|k| matches!(k, TokenKind::Keyword(_))));
    // Exact match only: a keyword prefix is a plain identifier.
    assert_eq!(
        kinds("structs keeping"),
        vec![
            TokenKind::Identifier("structs".into()),
            TokenKind::Keyword("keeping".into())
        ]
    );
}

#[test]
fn operators_longest_match() {
    let kinds = kinds("=== !== == != <= >= => && || << >> .. < > ! ^ & | ~ + - * / % ? @ $");
    assert_eq!(kinds.len(), 27);
    assert!(kinds.contains(&TokenKind::Punctuation("===".into())));
    assert!(kinds.contains(&TokenKind::Punctuation("!==".into())));
    assert!(kinds.contains(&TokenKind::Punctuation("=>".into())));
    assert!(kinds.contains(&TokenKind::Punctuation("..".into())));
    assert!(kinds.contains(&TokenKind::Punctuation("$".into())));
}

#[test]
fn string_match_capture_variables_are_identifiers() {
    // `$0`-`$N` (clause 4.12) are one identifier token; a `$` glued to a
    // word stays part of the word, and a `$` before a non-digit stays
    // punctuation.
    assert_eq!(
        kinds("$0 $12 p$ p$1 $ x"),
        vec![
            TokenKind::Identifier("$0".into()),
            TokenKind::Identifier("$12".into()),
            TokenKind::Identifier("p$".into()),
            TokenKind::Identifier("p$1".into()),
            TokenKind::Punctuation("$".into()),
            TokenKind::Identifier("x".into()),
        ]
    );
}

#[test]
fn negative_string_match_is_one_token() {
    // `!~` is the negative string-match operator (clause 4.12); the
    // spaced form stays a logical not followed by a bitwise not.
    assert_eq!(
        kinds("a!~b"),
        vec![
            TokenKind::Identifier("a".into()),
            TokenKind::Punctuation("!~".into()),
            TokenKind::Identifier("b".into())
        ]
    );
    assert_eq!(
        kinds("! ~"),
        vec![
            TokenKind::Punctuation("!".into()),
            TokenKind::Punctuation("~".into())
        ]
    );
}

#[test]
fn list_identity_operators_are_one_token_each() {
    // `list_ptr==` / `!list_ptr=` (clause 4.11.4) are glued word+symbol
    // operators, tokenized by longest match as single tokens.
    assert_eq!(
        kinds("l1 list_ptr== l2"),
        vec![
            TokenKind::Identifier("l1".into()),
            TokenKind::Punctuation("list_ptr==".into()),
            TokenKind::Identifier("l2".into())
        ]
    );
    assert_eq!(
        kinds("l1!list_ptr=l2"),
        vec![
            TokenKind::Identifier("l1".into()),
            TokenKind::Punctuation("!list_ptr=".into()),
            TokenKind::Identifier("l2".into())
        ]
    );
    // `list_ptr` alone is an ordinary identifier (not a keyword), and a
    // `!` before anything but `list_ptr=` keeps the old two-token read.
    assert_eq!(
        kinds("list_ptr"),
        vec![TokenKind::Identifier("list_ptr".into())]
    );
    assert_eq!(
        kinds("list_ptr =="),
        vec![
            TokenKind::Identifier("list_ptr".into()),
            TokenKind::Punctuation("==".into())
        ]
    );
    assert_eq!(
        kinds("!x"),
        vec![
            TokenKind::Punctuation("!".into()),
            TokenKind::Identifier("x".into())
        ]
    );
    assert_eq!(
        kinds("a != b"),
        vec![
            TokenKind::Identifier("a".into()),
            TokenKind::Punctuation("!=".into()),
            TokenKind::Identifier("b".into())
        ]
    );
}

#[test]
fn based_and_prefixed_numerals() {
    assert_eq!(
        kinds("8'b1010 'hFF 'b1010 'd15 'o17 'x1f 'F0F 0xAB 0b1010 0o17 0xAB CD"),
        vec![
            TokenKind::Number("8'b1010".into()),
            TokenKind::Number("'hFF".into()),
            TokenKind::Number("'b1010".into()),
            TokenKind::Number("'d15".into()),
            TokenKind::Number("'o17".into()),
            TokenKind::Number("'x1f".into()),
            TokenKind::Number("'F0F".into()),
            TokenKind::Number("0xAB".into()),
            TokenKind::Number("0b1010".into()),
            TokenKind::Number("0o17".into()),
            // A based literal may be followed by an identifier that starts
            // with base-letter-shaped text.
            TokenKind::Number("0xAB".into()),
            TokenKind::Identifier("CD".into()),
        ]
    );
}

#[test]
fn reals_and_ranges() {
    assert_eq!(
        kinds("1.5 1e3 1.5e-2 7E2 1..5"),
        vec![
            TokenKind::Number("1.5".into()),
            TokenKind::Number("1e3".into()),
            TokenKind::Number("1.5e-2".into()),
            TokenKind::Number("7E2".into()),
            TokenKind::Number("1".into()),
            TokenKind::Punctuation("..".into()),
            TokenKind::Number("5".into()),
        ]
    );
}

#[test]
fn rejects_bad_based_literals() {
    let error = tokenize("8'b2").unwrap_err();
    assert_eq!(error.message, "invalid based literal");
    // `Z` is an MVL digit on a hex value (clause 4.2.5.4), so this is one
    // literal rather than a bad hex digit.
    assert_eq!(kinds("8'xZZ"), vec![TokenKind::Number("8'xZZ".into())]);
    let error = tokenize("8'").unwrap_err();
    assert_eq!(error.message, "invalid based literal");
}

#[test]
fn unsized_base_letter_without_digits_is_a_quote_not_a_literal() {
    // 4.17.3's subtype qualifiers (`p.red'x`, `p.big'd`) lex `'` plus a
    // base-letter word as the standalone quote and an identifier: a
    // based literal commits only when a digit of its base follows the
    // base letter. The sized form (`8'` above) keeps its error.
    assert_eq!(
        kinds("'d"),
        vec![
            TokenKind::Punctuation("'".into()),
            TokenKind::Identifier("d".into()),
        ]
    );
    assert_eq!(kinds("'hFF"), vec![TokenKind::Number("'hFF".into())]);
    assert_eq!(kinds("'bX"), vec![TokenKind::Number("'bX".into())]);
}

#[test]
fn bare_quotes_tokenize_standalone() {
    // Non-literal quotes are standalone punctuation; the parser decides
    // what they delimit (quoted paths, subtype modifiers).
    assert_eq!(
        kinds("''"),
        vec![
            TokenKind::Punctuation("'".into()),
            TokenKind::Punctuation("'".into()),
        ]
    );
}

#[test]
fn subtype_modifier_quote_tokenizes_standalone() {
    assert_eq!(
        kinds("BUSY'kind"),
        vec![
            TokenKind::Identifier("BUSY".into()),
            TokenKind::Punctuation("'".into()),
            TokenKind::Identifier("kind".into()),
        ]
    );
    // A base letter right after `'` still starts a based literal.
    assert_eq!(kinds("'hFF"), vec![TokenKind::Number("'hFF".into())]);
}

#[test]
fn glued_tick_names_win_over_numeric_prefixes() {
    for name in [
        "flag", "data", "bus", "octal", "hex_name", "xFF", "hFF", "bX", "d123", "face", "hFF$",
    ] {
        assert_eq!(
            kinds(&format!("active_state'{name}")),
            vec![
                TokenKind::Identifier("active_state".into()),
                TokenKind::Punctuation("'".into()),
                TokenKind::Identifier(name.into()),
            ],
            "{name}"
        );
    }
    assert_eq!(
        kinds("red'hFF'flag"),
        vec![
            TokenKind::Identifier("red".into()),
            TokenKind::Punctuation("'".into()),
            TokenKind::Identifier("hFF".into()),
            TokenKind::Punctuation("'".into()),
            TokenKind::Identifier("flag".into())
        ]
    );
    // Separated tokens can still be macro arguments or numeric expression
    // operands; punctuation and comments do not create adjacency.
    assert_eq!(
        kinds("macro 'hFF"),
        vec![
            TokenKind::Identifier("macro".into()),
            TokenKind::Number("'hFF".into())
        ]
    );
    assert_eq!(
        kinds("name/* comment */'hFF"),
        vec![
            TokenKind::Identifier("name".into()),
            TokenKind::Number("'hFF".into())
        ]
    );
    let positioned = tokenize("// λ\nactive_state'flag").unwrap();
    assert_eq!(
        (
            positioned[1].start.byte,
            positioned[1].start.line,
            positioned[1].start.column
        ),
        (18, 2, 13)
    );
    assert_eq!(
        (
            positioned[1].end.byte,
            positioned[2].start.byte,
            positioned[2].end.byte
        ),
        (19, 19, 23)
    );
}

#[test]
fn unsized_numeric_prefixes_do_not_split_identifiers_or_quoted_paths() {
    for name in ["flag", "decimal", "hex_signal", "bus_address"] {
        assert_eq!(
            kinds(&format!("'{name}")),
            vec![
                TokenKind::Punctuation("'".into()),
                TokenKind::Identifier(name.into())
            ]
        );
    }
    for name in ["hFF", "hex.path", "bus[3].data", "data[7:0]"] {
        let tokens = kinds(&format!("'{name}'"));
        assert_eq!(tokens.first(), Some(&TokenKind::Punctuation("'".into())));
        assert_eq!(tokens.last(), Some(&TokenKind::Punctuation("'".into())));
        assert!(
            tokens
                .iter()
                .any(|kind| matches!(kind, TokenKind::Identifier(_)))
        );
    }
    assert_eq!(
        kinds("'hFF + 'hAA"),
        vec![
            TokenKind::Number("'hFF".into()),
            TokenKind::Punctuation("+".into()),
            TokenKind::Number("'hAA".into())
        ]
    );
    assert_eq!(
        kinds("8'hFF 'bX 0xFF"),
        vec![
            TokenKind::Number("8'hFF".into()),
            TokenKind::Number("'bX".into()),
            TokenKind::Number("0xFF".into())
        ]
    );
}

#[test]
fn escaped_and_indexed_quoted_paths_keep_their_quotes() {
    for name in [
        "top.bus[3].data",
        "top.bus[7:0]",
        "top.bus[3][4]",
        "hFF[3]",
        "hFF[i+1]",
        "top.123",
        r"top.\escaped.name",
        r"\escaped",
        r"hFF\suffix",
        r"top.dut.\g_core[0]",
        r"\hFF",
        r"\123",
        r"top.\123",
    ] {
        let tokens = kinds(&format!("'{name}'"));
        assert_eq!(
            tokens.first(),
            Some(&TokenKind::Punctuation("'".into())),
            "{name}"
        );
        assert_eq!(
            tokens.last(),
            Some(&TokenKind::Punctuation("'".into())),
            "{name}"
        );
    }
    assert_eq!(
        kinds("'hFF[3]'"),
        vec![
            TokenKind::Punctuation("'".into()),
            TokenKind::Identifier("hFF".into()),
            TokenKind::Punctuation("[".into()),
            TokenKind::Number("3".into()),
            TokenKind::Punctuation("]".into()),
            TokenKind::Punctuation("'".into()),
        ]
    );
    // A numeric segment immediately before the closing quote is a number
    // token, not the start of a sized based literal.
    assert_eq!(
        kinds("'top.123'"),
        vec![
            TokenKind::Punctuation("'".into()),
            TokenKind::Identifier("top".into()),
            TokenKind::Punctuation(".".into()),
            TokenKind::Number("123".into()),
            TokenKind::Punctuation("'".into()),
        ]
    );
}

#[test]
fn escaped_and_indexed_paths_do_not_change_tick_or_numeral_lexing() {
    assert_eq!(
        kinds("active_state'hFF"),
        vec![
            TokenKind::Identifier("active_state".into()),
            TokenKind::Punctuation("'".into()),
            TokenKind::Identifier("hFF".into()),
        ]
    );
    assert_eq!(
        kinds("macro 'hFF"),
        vec![
            TokenKind::Identifier("macro".into()),
            TokenKind::Number("'hFF".into()),
        ]
    );
    assert_eq!(
        kinds("'hFF + 'hAA"),
        vec![
            TokenKind::Number("'hFF".into()),
            TokenKind::Punctuation("+".into()),
            TokenKind::Number("'hAA".into()),
        ]
    );
    assert_eq!(kinds("'hFF"), vec![TokenKind::Number("'hFF".into())]);
    assert_eq!(
        kinds("8'hFF 'bX 0xFF"),
        vec![
            TokenKind::Number("8'hFF".into()),
            TokenKind::Number("'bX".into()),
            TokenKind::Number("0xFF".into()),
        ]
    );
}

#[test]
fn code_segment_markers_must_own_their_line() {
    // Clause 4.2.3: the marker is the whole line, at the first column.
    assert_eq!(
        kinds("<\'\nextend foo\n\'>\n"),
        vec![
            TokenKind::Keyword("extend".into()),
            TokenKind::Identifier("foo".into())
        ]
    );
    // The same characters mid-line are operators, not a segment. With no
    // real begin marker, the file is code throughout.
    assert_eq!(
        kinds("<\' extend foo \'>\n"),
        vec![
            TokenKind::Punctuation("<".into()),
            TokenKind::Punctuation("'".into()),
            TokenKind::Keyword("extend".into()),
            TokenKind::Identifier("foo".into()),
            TokenKind::Punctuation("'".into()),
            TokenKind::Punctuation(">".into()),
        ]
    );
    // An indented `<'` does not open a segment either.
    assert_eq!(
        kinds("  <\'\nkeep\n"),
        vec![
            TokenKind::Punctuation("<".into()),
            TokenKind::Punctuation("'".into()),
            TokenKind::Keyword("keep".into()),
        ]
    );
}

#[test]
fn comments_and_source_locations() {
    let tokens = tokenize("// hi\nfoo /* bar */ <= 7").unwrap();
    assert_eq!(tokens.len(), 3);
    assert_eq!(tokens[0].start.line, 2);
    assert_eq!(tokens[0].start.column, 1);
    assert_eq!(tokens[1].kind, TokenKind::Punctuation("<=".into()));
}

#[test]
fn dash_dash_comments_are_skipped() {
    // e's native line comment: `--` to end of line.
    let tokens = tokenize("-- a comment\nfoo -- trailing\nbar").unwrap();
    assert_eq!(
        kinds("-- a comment\nfoo -- trailing\nbar"),
        vec![
            TokenKind::Identifier("foo".into()),
            TokenKind::Identifier("bar".into()),
        ]
    );
    assert_eq!(tokens[0].start.line, 2);
}

#[test]
fn reports_unterminated_comment() {
    let error = tokenize("foo /* not closed").unwrap_err();
    assert_eq!(error.message, "unterminated block comment");
}

#[test]
fn reports_unterminated_string() {
    let error = tokenize("name: string = \"abc").unwrap_err();
    assert_eq!(error.message, "unterminated string literal");
}

#[test]
fn prose_outside_code_blocks_is_skipped() {
    // Specman loads only `<' .. '>` spans; a file whose delimiters are
    // opened but unterminated runs to end of source (and must terminate).
    let tokens =
        tokenize("spec header prose\n<'\nextend packet { keep tail == 3; };\n'>\ntrailing prose\n")
            .expect("terminates and tokenizes");
    assert!(
        tokens
            .iter()
            .all(|t| !matches!(&t.kind, TokenKind::Identifier(w) if w == "prose")),
        "outside prose must be skipped: {tokens:?}"
    );
    assert!(
        tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::Identifier(w) if w == "packet")),
        "code inside the block must be tokenized"
    );
}

#[test]
fn unterminated_code_block_runs_to_end_of_source() {
    let tokens = tokenize("prose\n<'\nkeep a == 1;").expect("must terminate");
    assert!(
        tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::Keyword(k) if k == "keep")),
        "code after the opener must be tokenized"
    );
}

#[test]
fn comparison_is_not_a_code_marker() {
    assert_eq!(
        kinds("a<'hFF"),
        vec![
            TokenKind::Identifier("a".into()),
            TokenKind::Punctuation("<".into()),
            TokenKind::Number("'hFF".into()),
        ]
    );
}

#[test]
fn decimal_multipliers_and_character_literals() {
    assert_eq!(
        kinds("32K 32k 2m 4M 1_0K 32KEEP 1.5K 8'hFFK"),
        vec![
            TokenKind::Number("32K".into()),
            TokenKind::Number("32k".into()),
            TokenKind::Number("2m".into()),
            TokenKind::Number("4M".into()),
            TokenKind::Number("1_0K".into()),
            TokenKind::Number("32".into()),
            TokenKind::Identifier("KEEP".into()),
            TokenKind::Number("1.5".into()),
            TokenKind::Identifier("K".into()),
            TokenKind::Number("8'hFF".into()),
            TokenKind::Identifier("K".into()),
        ]
    );
    assert_eq!(
        kinds("0c\"a\" 0C\"\\n\""),
        vec![
            TokenKind::Number("0c\"a\"".into()),
            TokenKind::Number("0C\"\\n\"".into()),
        ]
    );
}

#[test]
fn mvl_digits_belong_to_non_decimal_based_literals() {
    assert_eq!(
        kinds("8'b10x1 8'h1x 'bz01 64'bz_1111 0b10x"),
        vec![
            TokenKind::Number("8'b10x1".into()),
            TokenKind::Number("8'h1x".into()),
            TokenKind::Number("'bz01".into()),
            TokenKind::Number("64'bz_1111".into()),
            TokenKind::Number("0b10".into()),
            TokenKind::Identifier("x".into()),
        ]
    );
    let error = tokenize("8'dx").unwrap_err();
    assert_eq!(error.message, "invalid based literal");
}

#[test]
fn rejects_bad_character_literals() {
    assert_eq!(
        tokenize("0c\"ab\"").unwrap_err().message,
        "invalid character literal"
    );
    assert_eq!(
        tokenize("0c\"\"").unwrap_err().message,
        "invalid character literal"
    );
    assert_eq!(
        tokenize("0c\"a").unwrap_err().message,
        "invalid character literal"
    );
}

#[test]
fn rejects_a_nested_code_segment() {
    let error = tokenize("<\'\n<\'\nkeep\n").unwrap_err();
    assert_eq!(error.message, "code segment opened inside a code segment");
    assert_eq!(error.position.line, 2);
}

#[test]
fn source_without_code_blocks_is_all_code() {
    let tokens = tokenize("keep a == 1;").expect("tokenizes");
    assert!(
        tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::Keyword(k) if k == "keep"))
    );
}

#[test]
fn block_comments_are_standard_multiline_and_non_nesting() {
    // Clause 4.2.4: `/* ... */` may start and end anywhere on a line and
    // span lines; it does not nest — a second `/*` inside a comment is
    // comment text and the first `*/` closes it, so `e: int;` after the
    // inner opener is code, not part of the comment.
    let tokens = tokenize(
        "<'\nstruct foo {\n    c: int; /* inline comment */\n    d: int; /* \
         starts here\n               continues\n            ends here */\n    \
         /* nested /* opener is ignored */ e: int;\n};\n'>\n",
    )
    .expect("valid input");
    let kinds: Vec<TokenKind> = tokens.into_iter().map(|token| token.kind).collect();
    assert_eq!(
        kinds,
        vec![
            TokenKind::Keyword("struct".into()),
            TokenKind::Identifier("foo".into()),
            TokenKind::Punctuation("{".into()),
            TokenKind::Identifier("c".into()),
            TokenKind::Punctuation(":".into()),
            TokenKind::Keyword("int".into()),
            TokenKind::Punctuation(";".into()),
            TokenKind::Identifier("d".into()),
            TokenKind::Punctuation(":".into()),
            TokenKind::Keyword("int".into()),
            TokenKind::Punctuation(";".into()),
            TokenKind::Identifier("e".into()),
            TokenKind::Punctuation(":".into()),
            TokenKind::Keyword("int".into()),
            TokenKind::Punctuation(";".into()),
            TokenKind::Punctuation("}".into()),
            TokenKind::Punctuation(";".into()),
        ]
    );
}

#[test]
fn block_comment_spans_code_segments() {
    // Clause 4.2.4: a comment may span code segments. The markers inside
    // the comment delimit segments even while the comment runs, so a
    // comment that closes between segments leaves the scan in prose
    // until the next `<'` — the stray prose word after the close is not
    // code, and the following segment opens normally.
    let tokens = tokenize("<'\nx: int; /* starts\n'>\nprose */ stray prose\n<'\ny: int;\n'>\n")
        .expect("valid input");
    let kinds: Vec<TokenKind> = tokens.into_iter().map(|token| token.kind).collect();
    assert_eq!(
        kinds,
        vec![
            TokenKind::Identifier("x".into()),
            TokenKind::Punctuation(":".into()),
            TokenKind::Keyword("int".into()),
            TokenKind::Punctuation(";".into()),
            TokenKind::Identifier("y".into()),
            TokenKind::Punctuation(":".into()),
            TokenKind::Keyword("int".into()),
            TokenKind::Punctuation(";".into()),
        ]
    );
    // The comment closes inside the second segment; `x: int;` after the
    // close is code of that segment.
    let tokens = tokenize(include_str!(
        "fixtures/s2019_block_comment_across_segments.e"
    ))
    .expect("valid input");
    assert!(
        tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::Identifier(w) if w == "x")),
        "code after the comment close must be tokenized: {tokens:?}"
    );
}
