use std::{fs, path::Path};

/// EX-04: generation, coverage observation and check/rule failure actions
/// are permanently atomic. Each fixture pins the run diagnostics
/// (`.expected`) and the run output (`.out`), so a failure action's
/// effects are shown to commit once and the failure itself is not lost.
#[test]
fn atomic_boundary_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/atomic-boundaries");
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "e"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    for path in paths {
        let parsed = e1647::parser::parse(&fs::read_to_string(&path).unwrap());
        assert!(
            parsed.diagnostics.is_empty(),
            "{path:?}: {:?}",
            parsed.diagnostics
        );
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        assert!(
            elaborated.diagnostics.is_empty(),
            "{path:?}: {:?}",
            elaborated.diagnostics
        );
        let result = e1647::interp::run(&elaborated, 1);
        let actual = if result.diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            result
                .diagnostics
                .iter()
                .map(|diagnostic| format!("{}\n", diagnostic.render()))
                .collect()
        };
        assert_eq!(
            actual,
            fs::read_to_string(path.with_extension("expected")).unwrap(),
            "{path:?}"
        );
        assert_eq!(
            result.output,
            fs::read_to_string(path.with_extension("out")).unwrap(),
            "{path:?}"
        );
    }
}

/// EX-10/EX-11: a `wait` or `sync` in an `evaluate` body makes a
/// `select` choice fail to parse. The check reports it statically
/// (`E0123`, EX-11; see `tests/fixtures/select_choice_evaluate_waits.e`);
/// a run that goes ahead anyway rejects the drawn choice (`E0426`)
/// before evaluating any of it. The parsed choice bodies are walked; see
/// `tests/fixtures/on_select_choice_bodies.e`.
#[test]
fn unparsable_select_choice_bodies_never_run() {
    let parsed = e1647::parser::parse(
        "extend sys {\n    run() is also {\n        check that 1 == 2 else {\n            \
         var a: int = select { 1: (evaluate int { out(\"body ran\"); sync; value = 7; }); };\n            \
         out(a);\n        };\n    };\n};\n",
    );
    let found: Vec<_> = parsed
        .diagnostics
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.code,
                diagnostic.start.line,
                diagnostic.start.column,
            )
        })
        .collect();
    assert_eq!(found, vec![("E0123", 4, 71)], "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    let codes: Vec<_> = result
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect();
    assert_eq!(codes, vec!["E0426"], "{:?}", result.diagnostics);
    assert!(
        result.diagnostics[0]
            .message
            .contains("cannot be evaluated"),
        "{:?}",
        result.diagnostics
    );
    assert!(!result.output.contains("body ran"), "{}", result.output);
}

/// EX-10: a `select` choice ends at its first top-level `;` or `}`
/// (only parentheses nest), so an action body written in a choice
/// without enclosing parentheses or brackets is cut short and the
/// program does not parse. No such body reaches the walk or the run.
#[test]
fn unbracketed_select_choice_bodies_do_not_parse() {
    for choice in [
        "evaluate int { start watcher(); }",
        "evaluate int { start watcher(); value = 1; }",
        "new item_s with { wait cycle; }",
        "new item_s with { sync; .x = 1; }",
    ] {
        let source = format!(
            "struct item_s {{\n    x: int;\n}};\nunit env {{\n    event tick;\n    \
             watcher() @tick is {{\n        wait cycle;\n    }};\n    \
             on tick {{\n        var a: int = select {{ 1: {choice}; }};\n    }};\n}};\n"
        );
        let parsed = e1647::parser::parse(&source);
        let codes: Vec<_> = parsed
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect();
        assert!(
            codes.iter().any(|code| matches!(*code, "E0101" | "E0103")),
            "{choice}: {codes:?}"
        );
        assert!(!codes.contains(&"E0210"), "{choice}: {codes:?}");
    }
}

/// The direct time-consuming actions of a failure body are rejected
/// before the run (`E0228`); `start` is not time-consuming and stays legal.
#[test]
fn direct_failure_action_waits_are_e0228() {
    let parsed = e1647::parser::parse(
        "type mode_t: [IDLE, BUSY];\nstruct s_s {\n    mode: mode_t;\n    when BUSY'mode {\n        m() is {\n            \
         check that 1 == 1 else {\n                repeat {\n                    wait [1] * cycle;\n                \
         } until TRUE;\n            };\n        };\n    };\n};\n\
         extend sys {\n    start_ev: event;\n    \
         expect @start_ev => eventually @start_ev else {\n        wait cycle;\n    };\n    \
         assume @start_ev => eventually @start_ev else {\n        sync @start_ev;\n    };\n    \
         watcher() @sys.any is {\n        wait cycle;\n    };\n    \
         run() is also {\n        check that 1 == 1 else {\n            \
         if TRUE {\n                sync;\n            };\n            \
         check that 2 == 2 else {\n                wait @start_ev;\n            };\n            \
         start watcher();\n            dut_error(\"FAILED\");\n        };\n    };\n};\n",
    );
    let found: Vec<_> = parsed
        .diagnostics
        .iter()
        .map(|diagnostic| (diagnostic.code, diagnostic.message.clone()))
        .collect();
    assert!(
        found.iter().all(|(code, _)| *code == "E0228"),
        "unexpected diagnostics: {found:?}"
    );
    let failure_codes: Vec<_> = found
        .iter()
        .filter(|(code, _)| *code == "E0228")
        .map(|(_, message)| message.as_str())
        .collect();
    assert_eq!(
        failure_codes,
        vec![
            "a 'check that' failure action (16.3.2.1) contains 'wait'; failure actions run atomically and cannot contain time-consuming actions",
            "an 'expect' failure action (11.4) contains 'wait'; failure actions run atomically and cannot contain time-consuming actions",
            "an 'assume' failure action (11.4) contains 'sync'; failure actions run atomically and cannot contain time-consuming actions",
            "a 'check that' failure action (16.3.2.1) contains 'sync'; failure actions run atomically and cannot contain time-consuming actions",
            "a 'check that' failure action (16.3.2.1) contains a temporal 'wait'; failure actions run atomically and cannot contain time-consuming actions",
        ],
        "all diagnostics: {found:?}"
    );
}
