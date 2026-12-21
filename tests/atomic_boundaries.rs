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
