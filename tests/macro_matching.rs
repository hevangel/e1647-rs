//! Clause 15 macro matching (LANG-03): one documented matcher for
//! literals, whitespace, non-terminals with category validation,
//! repetition, alternatives, `$1`..`$27` captures and error cases.

use e1647::lexer::{self, TokenKind};
use e1647::macros;

fn expand(source: &str) -> (String, Vec<String>) {
    let tokens = lexer::tokenize(source).expect("source lexes");
    let (out, diagnostics) = macros::expand_macros_with_diagnostics(tokens);
    let text: Vec<String> = out
        .iter()
        .map(|t| match &t.kind {
            TokenKind::Punctuation(s) => s.clone(),
            TokenKind::Identifier(s) | TokenKind::Keyword(s) | TokenKind::Number(s) => s.clone(),
            TokenKind::StringLiteral(s) => format!("\"{s}\""),
        })
        .collect();
    let codes = diagnostics.iter().map(|d| d.code.to_owned()).collect();
    (text.join(" "), codes)
}

/// The expansion of the invocation text that follows the definitions.
fn invoke(defs: &str, call: &str) -> (String, Vec<String>) {
    let (text, codes) = expand(&format!("{defs}\n{call}\n"));
    // The definitions stay in the output; strip exactly their tokens, so
    // that braces in the invocation do not confuse the split.
    let (prefix, _) = expand(defs);
    let tail = text
        .strip_prefix(&prefix)
        .expect("definitions lead the output")
        .trim()
        .to_owned();
    (tail, codes)
}

#[test]
fn multi_token_literal_matches_the_lexed_token_sequence() {
    let defs = r#"define <cmp'exp> "EQ a==b" as { 1 };"#;
    assert_eq!(invoke(defs, "x = EQ a==b;").0, "x = 1 ;");
    // Whitespace only separates tokens.
    assert_eq!(invoke(defs, "x = EQ a == b;").0, "x = 1 ;");
    assert_eq!(invoke(defs, "x = EQ a != b;").0, "x = EQ a != b ;");
}

#[test]
fn positional_captures_follow_textual_pattern_order() {
    let defs = r#"define <sw'exp> "SWAP \(<exp>, <exp>\)" as { pair($2, $1) };"#;
    assert_eq!(
        invoke(defs, "x = SWAP(a, b + 1);").0,
        "x = pair ( b + 1 , a ) ;"
    );
}

#[test]
fn unmatched_option_capture_is_empty() {
    let defs = r#"define <opt'exp> "OPT <name>[ with <num>]" as { f($1, [$2]) };"#;
    assert_eq!(
        invoke(defs, "x = OPT foo with 3;").0,
        "x = f ( foo , [ 3 ] ) ;"
    );
    assert_eq!(invoke(defs, "x = OPT foo;").0, "x = f ( foo , [ ] ) ;");
}

#[test]
fn category_validation_rejects_wrong_shapes() {
    let defs = r#"define <nm'exp> "NM <name>" as { nm_hit };
define <nu'exp> "NU <num>" as { nu_hit };"#;
    assert_eq!(invoke(defs, "x = NM abc;").0, "x = nm_hit ;");
    // A name is one identifier (the match is a prefix); a number is not one.
    assert_eq!(invoke(defs, "x = NM a b;").0, "x = nm_hit b ;");
    assert_eq!(invoke(defs, "x = NM 3;").0, "x = NM 3 ;");
    assert_eq!(invoke(defs, "x = NU 3;").0, "x = nu_hit ;");
    assert_eq!(invoke(defs, "x = NU abc;").0, "x = NU abc ;");
}

#[test]
fn empty_capture_never_matches() {
    let defs = r#"define <e'exp> "ID \(<exp>\)" as { <exp> };"#;
    assert_eq!(invoke(defs, "x = ID(7);").0, "x = 7 ;");
    assert_eq!(invoke(defs, "x = ID();").0, "x = ID ( ) ;");
}

#[test]
fn comma_repetition_needs_nonempty_items() {
    let defs = r#"define <l'exp> "LIST \(<exp,...>\)" as { [$1] };"#;
    assert_eq!(
        invoke(defs, "x = LIST(a, f(b, c), 3);").0,
        "x = [ a , f ( b , c ) , 3 ] ;"
    );
    assert_eq!(invoke(defs, "x = LIST(a);").0, "x = [ a ] ;");
    assert_eq!(invoke(defs, "x = LIST(a,);").0, "x = LIST ( a , ) ;");
    assert_eq!(invoke(defs, "x = LIST(,a);").0, "x = LIST ( , a ) ;");
}

#[test]
fn plural_names_are_one_or_more_single_identifiers() {
    let defs = r#"define <ns'exp> "NAMES <names> END" as { [$1] };"#;
    assert_eq!(invoke(defs, "x = NAMES a b c END;").0, "x = [ a b c ] ;");
    assert_eq!(invoke(defs, "x = NAMES END;").0, "x = NAMES END ;");
    assert_eq!(invoke(defs, "x = NAMES a 1 END;").0, "x = NAMES a 1 END ;");
}

#[test]
fn backtracking_reaches_into_alternatives_and_the_continuation() {
    // The non-terminal inside the alternative must give tokens back so
    // the literal after the group can match.
    let defs = r#"define <a'exp> "GO (<exp> by|<exp> to) now" as { done($1 $2) };"#;
    assert_eq!(
        invoke(defs, "x = GO a + 1 to now;").0,
        "x = done ( a + 1 ) ;"
    );
    assert_eq!(invoke(defs, "x = GO q by now;").0, "x = done ( q ) ;");
}

#[test]
fn longest_match_wins_and_options_prefer_matching() {
    // Documented rule: a non-terminal takes the longest run first, and
    // the rest of the pattern must still match.
    let defs = r#"define <a'exp> "TWO <exp> [x] <exp>" as { [$1 | $2] };"#;
    assert_eq!(invoke(defs, "y = TWO a + c x b;").0, "y = [ a + c | b ] ;");
    // `a x` is not an expression, so the grammar check shortens it.
    assert_eq!(invoke(defs, "y = TWO a x b;").0, "y = [ a | b ] ;");
    // An option prefers matching to being skipped: `x` is taken by it.
    let defs = r#"define <a'exp> "TWO <name> [x] <name>" as { [$1 | $2] };"#;
    assert_eq!(invoke(defs, "y = TWO a x b;").0, "y = [ a | b ] ;");
}

#[test]
fn definition_priority_is_later_first_with_fallthrough() {
    let defs = r#"define <a'exp> "P <num>" as { low };
define <b'exp> "P <name>" as { high };"#;
    assert_eq!(invoke(defs, "x = P 3;").0, "x = low ;");
    assert_eq!(invoke(defs, "x = P k;").0, "x = high ;");
}

#[test]
fn computed_bodies_read_positional_captures() {
    let defs = r#"define <c'exp> "CC <name>" as computed { result = "w_" + $1; };"#;
    assert_eq!(
        invoke(defs, "x = CC abc;").0,
        "x = w_ abc ;".replace("w_ abc", "w_abc")
    );
}

#[test]
fn unreadable_pattern_reports_e0520() {
    let (_, codes) = expand(r#"define <a'exp> "BAD [x" as { 1 };"#);
    assert_eq!(codes, ["E0520"]);
    let (_, codes) = expand(r#"define <a'exp> "BAD <>" as { 1 };"#);
    assert_eq!(codes, ["E0520"]);
}

#[test]
fn more_than_27_elements_report_e0521() {
    let elements = (0..28).map(|_| "<exp>").collect::<Vec<_>>().join(" ");
    let (_, codes) = expand(&format!(r#"define <a'exp> "BIG {elements}" as {{ 1 }};"#));
    assert_eq!(codes, ["E0521"]);
    let elements = (0..27).map(|_| "<exp>").collect::<Vec<_>>().join(" ");
    let (_, codes) = expand(&format!(r#"define <a'exp> "BIG {elements}" as {{ 1 }};"#));
    assert!(codes.is_empty());
}

#[test]
fn dollar_reference_out_of_range_reports_e0523() {
    let (_, codes) = expand(r#"define <a'exp> "ONE <exp>" as { $2 };"#);
    assert_eq!(codes, ["E0523"]);
    let (_, codes) = expand(r#"define <a'exp> "ONE <exp>" as { $0 };"#);
    assert_eq!(codes, ["E0523"]);
}

#[test]
fn pattern_must_begin_with_a_literal_e0524() {
    let (_, codes) = expand(r#"define <a'exp> "<exp> PLUS" as { 1 };"#);
    assert_eq!(codes, ["E0524"]);
}

#[test]
fn exhausted_search_budget_reports_e0522() {
    // Many adjacent unconstrained elements force a combinatorial search
    // that fails at the end; the bounded search reports it.
    let elements = (0..12).map(|_| "<names>").collect::<Vec<_>>().join(" ");
    let defs = format!(r#"define <a'exp> "BT {elements} END" as {{ 1 }};"#);
    let args = (0..40).map(|_| "z").collect::<Vec<_>>().join(" ");
    let (_, codes) = invoke(&defs, &format!("x = BT {args};"));
    assert_eq!(codes, ["E0522"]);
}

#[test]
fn diagnostics_surface_through_the_parser() {
    let result = e1647::parser::parse(r#"define <a'exp> "BAD [x" as { 1 };"#);
    assert!(result.diagnostics.iter().any(|d| d.code == "E0520"));
}

#[test]
fn computed_bodies_widen_to_else_if_and_boolean_operators() {
    let defs = r#"define <k2'exp> "KIND <name>" as { fallback };
define <k'exp> "KIND <name>" as computed {
    if $1 == "a" or $1 == "b" {
        result = "first";
    } else if not ($1 != "c" ) and TRUE {
        result = "second";
    } else {
        reject_match();
    };
};"#;
    assert_eq!(invoke(defs, "x = KIND a;").0, "x = first ;");
    assert_eq!(invoke(defs, "x = KIND b;").0, "x = first ;");
    assert_eq!(invoke(defs, "x = KIND c;").0, "x = second ;");
    // Neither branch applies: the body rejects and the lower-priority
    // definition takes the match.
    assert_eq!(invoke(defs, "x = KIND d;").0, "x = fallback ;");
}

#[test]
fn unsupported_computed_bodies_decline_to_the_lower_priority_definition() {
    // The later computed definition calls an unknown routine; it
    // declines deterministically and the simple definition applies.
    let defs = r#"define <low'exp> "Q <name>" as { simple };
define <high'exp> "Q <name>" as computed { result = to_upper($1); };"#;
    assert_eq!(invoke(defs, "x = Q v;").0, "x = simple ;");
    // `and` does not evaluate its right operand when the left decides.
    let defs = r#"define <low'exp> "R <name>" as { simple };
define <high'exp> "R <name>" as computed {
    if FALSE and unknown() { result = "no"; } else { result = "yes"; };
};"#;
    assert_eq!(invoke(defs, "x = R v;").0, "x = yes ;");
}

#[test]
fn category_grammars_use_the_parser() {
    // exp: a valid expression run is taken; a non-expression is shortened
    // away or fails the match.
    let defs = r#"define <e'exp> "EXPR <exp> ;" as { ok };"#;
    assert_eq!(invoke(defs, "x = EXPR a + b * 2 ;;").0, "x = ok ;");
    assert_eq!(invoke(defs, "x = EXPR a + ;;").0, "x = EXPR a + ; ;");
    assert_eq!(invoke(defs, "x = EXPR a b ;;").0, "x = EXPR a b ; ;");
    // type
    let defs = r#"define <t'exp> "TY <type> ;" as { ty };"#;
    assert_eq!(invoke(defs, "x = TY list of uint ;;").0, "x = ty ;");
    assert_eq!(invoke(defs, "x = TY 1 + ;;").0, "x = TY 1 + ; ;");
    // action
    let defs = r#"define <a'action> "DO <action> ;" as { act };"#;
    assert_eq!(invoke(defs, "DO x = 1 ;;").0, "act ;");
    assert_eq!(invoke(defs, "DO = = ;;").0, "DO = = ; ;");
    // struct_member
    let defs = r#"define <m'struct_member> "FIELD <struct_member> ;" as { f : int };"#;
    assert_eq!(invoke(defs, "FIELD g : uint ;;").0, "f : int ;");
    assert_eq!(invoke(defs, "FIELD g : ;;").0, "FIELD g : ; ;");
}

#[test]
fn nested_invocations_are_not_rejected_by_the_category_grammar() {
    let defs = r#"define <i'action> "BUMP <name>" as { <name> += 1 };
define <o'action> "TWICE <action> ;" as { <action>; <action> };"#;
    assert_eq!(invoke(defs, "TWICE BUMP x ;;").0, "x += 1 ; x += 1 ;");
}

#[test]
fn group_repetition_is_a_documented_non_goal_e0820() {
    for pattern in ["REP (a|b)* end", "REP (a|b)+", "REP [(a|b)?]"] {
        let (_, codes) = expand(&format!(r#"define <r'exp> "{pattern}" as {{ 1 }};"#));
        assert_eq!(codes, ["E0820"], "{pattern}");
    }
    // A literal `*` separated from the group stays legal.
    let (_, codes) = expand(r#"define <r'exp> "MUL (a|b) * <exp>" as { 1 };"#);
    assert!(codes.is_empty());
}

#[test]
fn block_captures_are_brace_enclosed_action_sequences() {
    let defs = r#"define <u'action> "unless <exp> <block>" as { if not (<exp>) <block> };"#;
    assert_eq!(
        invoke(defs, "unless a { x = 1; y += 2 };").0,
        "if not ( a ) { x = 1 ; y += 2 } ;"
    );
    assert_eq!(invoke(defs, "unless a {};").0, "if not ( a ) { } ;");
    // Not brace-enclosed or not actions: no match.
    for call in ["unless a x = 1;", "unless a { = = };"] {
        assert!(invoke(defs, call).0.starts_with("unless a"), "{call}");
    }
    // A block is exactly one group; the match is a prefix, so a second
    // group stays after the expansion for the parser to judge.
    assert_eq!(
        invoke(defs, "unless a { x = 1 } { y = 2 };").0,
        "if not ( a ) { x = 1 } { y = 2 } ;"
    );
    // The last action of a block may omit its `;` whatever its kind.
    for action in ["var v: int = 1", "break", "continue", "print x", "x -= 1"] {
        let call = format!("unless a {{ {action} }};");
        assert!(invoke(defs, &call).0.starts_with("if not"), "{action}");
    }
}

#[test]
fn block_repetitions_validate_each_block() {
    let defs = r#"define <p'action> "PAR <blocks> END" as { par $1 };
define <c'action> "SEQ <block,...> END" as { seq $1 };"#;
    assert_eq!(
        invoke(defs, "PAR { a = 1 } {} END;").0,
        "par { a = 1 } { } ;"
    );
    assert_eq!(
        invoke(defs, "PAR { a = 1 } b END;").0,
        "PAR { a = 1 } b END ;"
    );
    assert_eq!(
        invoke(defs, "SEQ { a = 1 }, { b = 2 } END;").0,
        "seq { a = 1 } , { b = 2 } ;"
    );
    assert_eq!(
        invoke(defs, "SEQ { a = 1 }, b END;").0,
        "SEQ { a = 1 } , b END ;"
    );
}

#[test]
fn plural_grammar_categories_split_into_items() {
    let defs = r#"define <ts'exp> "TYPES <types> END" as { [$1] };"#;
    assert_eq!(
        invoke(defs, "x = TYPES uint list of int END;").0,
        "x = [ uint list of int ] ;"
    );
    assert_eq!(
        invoke(defs, "x = TYPES uint + END;").0,
        "x = TYPES uint + END ;"
    );
}

#[test]
fn nested_invocations_are_expanded_before_category_validation() {
    // `INC x` is not e syntax until expanded; `BAD x` expands to
    // something that is not an action, so the outer macro rejects it.
    let defs = r#"define <i'action> "INC <name>" as { <name> += 1 };
define <b'action> "BAD <name>" as { <name> + + };
define <o'action> "RUN <block>" as { ran };"#;
    assert_eq!(invoke(defs, "RUN { INC x };").0, "ran ;");
    assert!(invoke(defs, "RUN { BAD x };").0.starts_with("RUN {"));
    // A nested invocation inside a nested invocation's capture.
    let defs = r#"define <n'exp> "NEG <exp>" as { (- <exp>) };
define <o'exp> "USE <exp> ;" as { used };"#;
    assert_eq!(invoke(defs, "x = USE NEG NEG a ;;").0, "x = used ;");
}

#[test]
fn runaway_capture_expansion_reports_e0522() {
    let defs = r#"define <g'exp> "GROW" as { GROW + GROW + GROW + GROW };
define <o'exp> "USE <exp> ;" as { used };"#;
    let (_, codes) = invoke(defs, "x = USE GROW ;;");
    assert!(codes.contains(&"E0522".to_owned()), "{codes:?}");
}

#[test]
fn categories_without_a_lawful_grammar_report_e0821() {
    for category in ["file", "cmd", "files", "blob", "f'command"] {
        let (text, codes) = expand(&format!(
            "define <a'exp> \"U <{category}>\" as {{ 1 }};\nx = U y;"
        ));
        assert_eq!(codes, ["E0821"], "{category}");
        // The macro is inert.
        assert!(text.ends_with("x = U y ;"), "{text}");
    }
}

/// Expansion of `x = <name> <arg>;` for a computed definition `body`
/// layered over a simple `declined` fallback.
fn computed(body: &str, arg: &str) -> String {
    let defs = format!(
        "define <low'exp> \"C <name>\" as {{ declined }};\ndefine <high'exp> \"C <name>\" as computed {{ {body} }};"
    );
    invoke(&defs, &format!("x = C {arg};")).0
}

#[test]
fn computed_bodies_evaluate_integer_and_string_arithmetic() {
    assert_eq!(
        computed(
            r#"var n := 2 + 3 * 4 - 10 / 5 % 2; result = "v" + n.to_string();"#,
            "q"
        ),
        "x = v14 ;"
    );
    assert_eq!(
        computed(r#"result = (-3 + 0x10).to_string();"#, "q"),
        "x = 13 ;"
    );
    assert_eq!(
        computed(r#"result = ("ab" + $1).to_string();"#, "q"),
        "x = abq ;"
    );
    assert_eq!(
        computed(
            r#"if 1 + 1 >= 2 and "a" < "b" { result = "yes"; } else { result = "no"; };"#,
            "q"
        ),
        "x = yes ;"
    );
}

#[test]
fn computed_bodies_evaluate_lists_and_sizes() {
    assert_eq!(
        computed(
            r#"var l := {10; 20; 30}; result = l.size().to_string() + "/" + l[1].to_string();"#,
            "q"
        ),
        "x = 3 / 20 ;"
    );
    assert_eq!(
        computed(
            r#"if {1; 2} == {1; 2} and {}.is_empty() { result = "eq"; };"#,
            "q"
        ),
        "x = eq ;"
    );
    assert_eq!(
        computed(r#"result = $1.size().to_string();"#, "abc"),
        "x = 3 ;"
    );
}

#[test]
fn computed_bodies_decline_deterministically_outside_the_subset() {
    for body in [
        // Mixed kinds, no implicit conversion.
        r#"result = "a" + 1;"#,
        // Division by zero, overflow, out-of-range index.
        r#"result = (1 / 0).to_string();"#,
        r#"result = (9223372036854775807 + 1).to_string();"#,
        r#"result = {1}[3].to_string();"#,
        // Unknown method, `is a`, sized literal, non-string result.
        r#"result = "a".to_upper();"#,
        r#"if $1 is a name { result = "n"; };"#,
        r#"result = 8'h1f.to_string();"#,
        r#"return 1 + 2;"#,
    ] {
        assert_eq!(computed(body, "q"), "x = declined ;", "{body}");
    }
}

/// Golden expansions for every supported computed-body form (LANG-04).
#[test]
fn computed_macro_golden_expansion_fixture() {
    let source = include_str!("fixtures/computed_macros/golden.e");
    let (text, codes) = expand(source);
    assert!(codes.is_empty(), "{codes:?}");
    let tail = text.rsplit("} ;").next().unwrap_or(&text).trim();
    // One golden line per invocation statement.
    let actual: String = tail
        .split_inclusive(" ;")
        .map(|statement| format!("{}\n", statement.trim()))
        .collect();
    assert_eq!(
        actual,
        include_str!("fixtures/computed_macros/golden.expansion")
    );
}
