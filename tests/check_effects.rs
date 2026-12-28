//! LANG-15: check effects (`set_check`, `set_check_by_name`, 16.3.6 and
//! 16.3.7), the TEST_DONE objection count and `files.flush_log_file()`
//! (30.5.16). Native expected values for the subset documented in
//! `src/interp.rs` ("Check effects ... and objections"); these are not
//! reference-simulator observations.

use e1647::elab::elaborate;
use e1647::interp::{RunResult, run};
use e1647::parser::parse;

fn run_source(source: &str) -> RunResult {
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
    let types = e1647::typing::check_types(&elaborated);
    assert!(
        types.is_empty(),
        "type diagnostics: {:?}",
        types.iter().map(|d| d.render()).collect::<Vec<_>>()
    );
    run(&elaborated, 1)
}

fn clean_run(source: &str) -> RunResult {
    let result = run_source(source);
    assert!(
        result.diagnostics.is_empty(),
        "run diagnostics: {:?}",
        result
            .diagnostics
            .iter()
            .map(|d| d.render())
            .collect::<Vec<_>>()
    );
    result
}

fn first_error(source: &str) -> (String, String) {
    let result = run_source(source);
    let diagnostic = result
        .diagnostics
        .first()
        .unwrap_or_else(|| panic!("expected a diagnostic for: {source}"));
    (diagnostic.code.to_string(), diagnostic.render())
}

fn in_run(body: &str) -> String {
    format!("extend sys {{\n    run() is also {{\n{body}\n    }};\n}};\n")
}

#[test]
fn failing_check_with_dut_error_counts_once() {
    let result = clean_run(&in_run(
        "check that 1 == 2 else dut_error(\"boom \", 3);\n\
         check that FALSE;\n\
         check that TRUE else dut_error(\"never\");\n\
         out(\"after\\n\");",
    ));
    assert_eq!(result.dut_errors, 2);
    assert_eq!(result.dut_warnings, 0);
    assert_eq!(
        result.output,
        "dut_error: boom 3\nafter\nChecking is complete - 2 DUT error(s).\n"
    );
}

#[test]
fn set_check_warning_and_ignore_match_the_message_text() {
    let result = clean_run(&in_run(
        "set_check(\"bad *\", WARNING);\n\
         set_check(\"...quiet...\", IGNORE);\n\
         check that FALSE else dut_error(\"BAD value\");\n\
         check that FALSE else dut_error(\"bad two words\");\n\
         dut_error(\"bad direct\");\n\
         check that FALSE else dut_error(\"keep quiet now\");",
    ));
    assert_eq!(result.dut_errors, 1);
    assert_eq!(result.dut_warnings, 2);
    assert_eq!(
        result.output,
        "warning: BAD value\ndut_error: bad two words\nwarning: bad direct\n\
         Checking is complete - 1 DUT error(s), 2 DUT warning(s).\n"
    );
}

#[test]
fn rules_apply_from_the_call_onward_and_the_last_match_wins() {
    let result = clean_run(&in_run(
        "dut_error(\"x\");\n\
         set_check(\"x\", IGNORE);\n\
         dut_error(\"x\");\n\
         set_check(\"...\", WARNING);\n\
         dut_error(\"x\");\n\
         set_check(\"x\", ERROR);\n\
         dut_error(\"x\");\n\
         set_check(\"x\", ERROR_CONTINUE);\n\
         dut_error(\"x\");",
    ));
    assert_eq!(result.dut_errors, 3);
    assert_eq!(result.dut_warnings, 1);
    assert_eq!(
        result.output,
        "dut_error: x\nwarning: x\ndut_error: x\ndut_error: x\n\
         Checking is complete - 3 DUT error(s), 1 DUT warning(s).\n"
    );
}

#[test]
fn set_check_by_name_matches_only_the_named_check() {
    let result = clean_run(&in_run(
        "set_check_by_name(\"named_one\", IGNORE);\n\
         check named_one that FALSE else dut_error(\"same\");\n\
         check named_one that FALSE;\n\
         check other that FALSE else dut_error(\"same\");\n\
         check that FALSE else dut_error(\"same\");\n\
         dut_error(\"same\");",
    ));
    assert_eq!(result.dut_errors, 3);
    assert_eq!(
        result.output,
        "dut_error: same\ndut_error: same\ndut_error: same\n\
         Checking is complete - 3 DUT error(s).\n"
    );
}

#[test]
fn a_check_without_a_report_takes_its_effect_silently() {
    let result = clean_run(&in_run(
        "set_check_by_name(\"quiet\", WARNING);\n\
         check quiet that FALSE;\n\
         check quiet that FALSE else out(\"else ran\\n\");",
    ));
    assert_eq!(result.dut_errors, 0);
    assert_eq!(result.dut_warnings, 2);
    assert_eq!(
        result.output,
        "else ran\nChecking is complete - 0 DUT error(s), 2 DUT warning(s).\n"
    );
}

#[test]
fn a_root_unit_limits_the_rule_to_its_field_tree() {
    let result = clean_run(
        "unit leaf_u {\n    fail(m: string) is { check that FALSE else dut_error(m); };\n};\n\
         extend sys {\n    a: leaf_u is instance;\n    b: leaf_u is instance;\n    \
         run() is also {\n        set_check(\"...\", IGNORE, a);\n        \
         a.fail(\"from a\");\n        b.fail(\"from b\");\n        \
         set_check(\"...\", WARNING, sys);\n        b.fail(\"from b\");\n    };\n};\n",
    );
    assert_eq!(result.dut_errors, 1);
    assert_eq!(result.dut_warnings, 1);
    assert_eq!(
        result.output,
        "dut_error: from b\nwarning: from b\n\
         Checking is complete - 1 DUT error(s), 1 DUT warning(s).\n"
    );
}

#[test]
fn error_break_run_stops_the_run_like_stop_run() {
    let result = clean_run(
        "extend sys {\n    run() is also {\n        \
         set_check(\"fatal\", ERROR_BREAK_RUN);\n        \
         dut_error(\"first\");\n        \
         check that FALSE else dut_error(\"fatal\");\n        \
         out(\"not reached\\n\");\n    };\n    \
         check() is also { out(\"check phase\\n\"); };\n};\n",
    );
    assert_eq!(result.dut_errors, 2);
    assert_eq!(
        result.output,
        "dut_error: first\ndut_error: fatal\ncheck phase\nChecking is complete - 2 DUT error(s).\n"
    );
}

#[test]
fn unsupported_set_check_arguments_report_honest_diagnostics() {
    let cases = [
        ("set_check(\"x\", LOW);", "E0402", "expects a check effect"),
        (
            "set_check(\"x\", ERROR_AUTOMATIC);",
            "E0419",
            "check effect 'ERROR_AUTOMATIC' is recognised (clause 16.3.6)",
        ),
        (
            "set_check(\"/x+/\", WARNING);",
            "E0410",
            "AWK-style regular expression",
        ),
        (
            "set_check_by_name(\"chk_*\", WARNING);",
            "E0410",
            "wildcard patterns are not supported",
        ),
        (
            "set_check(\"x\", WARNING, 3);",
            "E0402",
            "expects a unit instance as the root unit",
        ),
        (
            "set_check(\"x\");",
            "E0402",
            "expects 2 or 3 arguments, got 1",
        ),
        (
            "set_check(1, WARNING);",
            "E0402",
            "expects the match string as a string first",
        ),
    ];
    for (body, code, text) in cases {
        let (actual_code, rendered) = first_error(&in_run(body));
        assert_eq!(actual_code, code, "{body}: {rendered}");
        assert!(rendered.contains(text), "{body}: {rendered}");
    }
}

const CLOCKED: &str = "unit driver_u {\n    !ticks: uint;\n    \
     clock() @sys.any is {\n        while TRUE {\n            \
     ticks = ticks + 1;\n            wait cycle;\n        };\n    };\n};\n";

#[test]
fn dropping_the_last_test_done_objection_ends_the_run() {
    // A free-running clock TCM would otherwise run to the cycle budget;
    // the drop ends the scheduling and the check phase still runs.
    let result = clean_run(&format!(
        "{CLOCKED}extend sys {{\n    d: driver_u is instance;\n    \
         run() is also {{\n        d.raise_objection(TEST_DONE);\n        \
         raise_objection(TEST_DONE);\n        \
         start d.clock();\n        start stopper();\n    }};\n    \
         stopper() @sys.any is {{\n        wait [3] * cycle;\n        \
         drop_objection(TEST_DONE);\n        out(\"one left\\n\");\n        \
         wait [2] * cycle;\n        d.drop_objection(TEST_DONE);\n        \
         out(\"dropped\\n\");\n        wait cycle;\n        \
         out(\"not resumed\\n\");\n    }};\n    \
         check() is also {{ out(\"check ticks=\", d.ticks, \"\\n\"); }};\n}};\n"
    ));
    assert_eq!(result.output, "one left\ndropped\ncheck ticks=5\n");
}

#[test]
fn without_objections_the_clock_runs_to_the_cycle_budget() {
    let result = run_source(&format!(
        "{CLOCKED}extend sys {{\n    d: driver_u is instance;\n    \
         run() is also {{ start d.clock(); }};\n}};\n"
    ));
    assert_eq!(result.diagnostics[0].code, "E0409");
}

#[test]
fn objection_misuse_reports_e0402() {
    let cases = [
        (
            "drop_objection(TEST_DONE);",
            "without an outstanding raised objection",
        ),
        (
            "raise_objection(0);",
            "supports only the TEST_DONE objection kind",
        ),
        ("raise_objection();", "expects 1 argument"),
    ];
    for (body, text) in cases {
        let (code, rendered) = first_error(&in_run(body));
        assert_eq!(code, "E0402", "{body}: {rendered}");
        assert!(rendered.contains(text), "{body}: {rendered}");
    }
}

#[test]
fn flush_log_file_records_each_flush_point() {
    let result = clean_run(&in_run(
        "files.flush_log_file();\nout(\"line\\n\");\nfiles.flush_log_file();",
    ));
    assert_eq!(result.output, "line\n");
    assert_eq!(result.log_flushes, vec![0, 5]);
}
