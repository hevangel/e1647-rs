use std::{fs, path::Path};

use e1647::messages::{MessageVerbosity, RecordedMessage};

fn run_source(source: &str) -> e1647::interp::RunResult {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    e1647::interp::run(&elaborated, 1)
}

#[test]
fn message_configuration_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/message-config");
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "e"))
        .collect();
    paths.sort();
    assert!(paths.len() >= 10);
    for path in paths {
        let result = run_source(&fs::read_to_string(&path).unwrap());
        let diagnostics = if result.diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            result
                .diagnostics
                .iter()
                .map(|diagnostic| format!("{}\n", diagnostic.render()))
                .collect()
        };
        assert_eq!(
            diagnostics,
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

#[test]
fn default_configuration_records_nothing() {
    let result = run_source("extend sys { run() is also { message(LOW, \"a\"); }; };\n");
    let messages = &result.runtime_config.messages;
    assert_eq!(messages.verbosity, MessageVerbosity::High);
    assert!(messages.recorded.is_empty());
    assert_eq!(messages.admitted, 1);
    assert_eq!(messages.suppressed, 0);
}

#[test]
fn recording_keeps_admitted_messages_even_when_the_log_is_off() {
    let result = run_source(
        "extend sys {\n    run() is also {\n        \
         set_config(message, record, TRUE, log, FALSE, verbosity, medium);\n        \
         message(LOW, \"a\");\n        message(HIGH, \"b\");\n        \
         message(MEDIUM, \"c\", 1);\n    };\n};\n",
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.output, "");
    let messages = &result.runtime_config.messages;
    assert_eq!(
        messages.recorded,
        vec![
            RecordedMessage {
                level: Some("LOW"),
                text: "a".to_owned()
            },
            RecordedMessage {
                level: Some("MEDIUM"),
                text: "c1".to_owned()
            },
        ]
    );
    assert_eq!(messages.admitted, 2);
    assert_eq!(messages.suppressed, 1);
}

#[test]
fn recording_off_by_default_keeps_a_log_only_run_empty() {
    let result = run_source(
        "extend sys { run() is also { set_config(message, verbosity, none); \
         message(LOW, \"a\"); }; };\n",
    );
    assert_eq!(result.output, "");
    assert!(result.runtime_config.messages.recorded.is_empty());
    assert_eq!(result.runtime_config.messages.suppressed, 1);
}

#[test]
fn a_rejected_call_leaves_the_configuration_unchanged() {
    let result = run_source(
        "extend sys { run() is also { \
         set_config(message, verbosity, none, record, 5); }; };\n",
    );
    assert_eq!(result.diagnostics.len(), 1);
    let messages = &result.runtime_config.messages;
    assert_eq!(messages.verbosity, MessageVerbosity::High);
    assert!(!messages.record);
}
