use std::{fs, path::Path, process::Command};

#[test]
fn instance_event_fixtures_pass_typing_and_native_execution() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/instance-events");
    let mut paths: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "e"))
        .collect();
    paths.sort();
    let mut failures = Vec::new();
    for path in paths {
        let parsed = e1647::parser::parse(&fs::read_to_string(&path).unwrap());
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let mut diagnostics = parsed.diagnostics;
        diagnostics.extend(elaborated.diagnostics.clone());
        diagnostics.extend(e1647::typing::check_types(&elaborated));
        let actual = if diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            diagnostics
                .iter()
                .map(|d| format!("{}\n", d.render()))
                .collect()
        };
        let expected = fs::read_to_string(path.with_extension("expected")).unwrap();
        if actual != expected {
            failures.push(format!("{path:?}: {actual}"));
            continue;
        }
        if path.with_extension("run.expected").exists() {
            let native = e1647::interp::run(&elaborated, 1);
            let actual = native
                .diagnostics
                .iter()
                .map(|d| format!("{}\n", d.render()))
                .collect::<String>();
            assert_eq!(
                actual,
                fs::read_to_string(path.with_extension("run.expected")).unwrap()
            );
            assert_eq!(
                native.output,
                fs::read_to_string(path.with_extension("out")).unwrap()
            );
            continue;
        }
        let result = Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(&path)
            .output()
            .expect("CLI starts");
        let output = String::from_utf8(result.stdout).unwrap();
        if !result.status.success()
            || output != fs::read_to_string(path.with_extension("out")).unwrap()
        {
            failures.push(format!(
                "{path:?}: {output} {}",
                String::from_utf8_lossy(&result.stderr)
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn alias_emit_samples_each_physical_unit_once() {
    let source = include_str!("fixtures/instance-events/coverage-alias.e");
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty());
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(elaborated.diagnostics.is_empty());
    let result = e1647::interp::run(&elaborated, 1);
    assert!(result.diagnostics.is_empty());
    let mut samples = Vec::new();
    for entry in &result.coverage {
        if entry.type_name != "node_u" {
            continue;
        }
        for group in &entry.groups {
            samples.push((group.unit_instance.clone().unwrap(), group.samples));
        }
    }
    samples.sort();
    assert_eq!(samples, [("sys.a".to_owned(), 2), ("sys.b".to_owned(), 1)]);
}

/// Compatibility comparison for TMP-01: each physical event keeps its own
/// shadow timeline, and the per-event sample counts match the emissions the
/// compound-isolation fixture performs on each instance.
#[test]
fn compound_fixture_shadow_timelines_are_per_instance() {
    let source = include_str!("fixtures/instance-events/compound-isolation.e");
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty());
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(elaborated.diagnostics.is_empty());
    let result = e1647::interp::run(&elaborated, 1);
    assert!(result.diagnostics.is_empty());
    assert_eq!(result.shadow_divergences, 0);
    let mut counts = Vec::new();
    for timeline in result.shadow_timelines.timelines() {
        if !matches!(
            timeline.kind,
            e1647::timeline::TimelineKind::InstanceEvent { .. }
        ) {
            continue;
        }
        let names: std::collections::BTreeSet<_> = timeline
            .samples()
            .iter()
            .flat_map(|sample| sample.values.iter())
            .filter(|(name, _)| name == "event")
            .map(|(_, value)| format!("{value:?}"))
            .collect();
        assert_eq!(names.len(), 1, "one event identity per timeline");
        counts.push((names.into_iter().next().unwrap(), timeline.samples().len()));
    }
    counts.sort();
    let samples: Vec<_> = counts.iter().map(|(_, count)| *count).collect();
    assert_eq!(counts.len(), 4, "{counts:?}");
    assert_eq!(samples.iter().sum::<usize>(), 10, "{counts:?}");
    let mut sorted = samples.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, [2, 2, 3, 3], "{counts:?}");
}

/// Slice 2 comparison: occurrence queries are answered from the event
/// timelines, and every fixture under tests/fixtures agrees with the
/// global cycle log.
#[test]
fn event_timelines_agree_with_cycle_log_across_fixtures() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("fixture dir")
            .map(|entry| entry.expect("entry").path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "e") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"),
        &mut files,
    );
    let mut checked = 0;
    for file in files {
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        let parsed = e1647::parser::parse(&source);
        if !parsed.diagnostics.is_empty() {
            continue;
        }
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        if !elaborated.diagnostics.is_empty() {
            continue;
        }
        let result = e1647::interp::run(&elaborated, 1);
        assert_eq!(result.shadow_divergences, 0, "{}", file.display());
        checked += 1;
    }
    assert!(checked > 10, "only {checked} fixtures ran");
}
