//! COV-11: the project-owned coverage database (`.ucd`) format, written
//! and read by `covers.write_ucd()` / `covers.read_ucd()`
//! (docs/COVERAGE_DATABASE.md). Only files generated here, in a temp
//! directory, are used; no vendor artifact is read or reproduced.

use e1647::coverage::ucd;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("e1647-ucd-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(source: &str) -> e1647::interp::RunResult {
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

/// A group with a 2-bit item; `body` runs after the path is set.
fn program(group: &str, path: &str, body: &str) -> String {
    format!(
        "extend sys {{
    event cg;
    v: uint(bits: 2);
    cover cg is {{ item v; }};
    {group}
    setup() is also {{ set_config(cover, mode, normal); covers.set_ucd_path(\"{path}\"); }};
    run() is also {{ {body} }};
}};
"
    )
}

fn sample(values: &[u32]) -> String {
    values
        .iter()
        .map(|value| format!("v = {value}; emit cg;"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn codes(result: &e1647::interp::RunResult) -> Vec<&'static str> {
    result.diagnostics.iter().map(|d| d.code).collect()
}

fn hits(result: &e1647::interp::RunResult) -> Vec<u64> {
    result.coverage[0].groups[0].items[0]
        .buckets
        .iter()
        .map(|bucket| bucket.hits)
        .collect()
}

fn path_text(path: &std::path::Path) -> String {
    path.to_str().unwrap().replace('\\', "/")
}

#[test]
fn round_trip_merges_counts_into_a_second_run() {
    let dir = temp_dir("roundtrip");
    let file = path_text(&dir.join("a.ucd"));
    let writer = run(&program(
        "",
        &file,
        &format!("{} covers.write_ucd();", sample(&[0, 1])),
    ));
    assert!(writer.diagnostics.is_empty(), "{:?}", codes(&writer));
    assert_eq!(hits(&writer), vec![1, 1, 0, 0]);

    // A fresh run starts with empty counts, loads the database, then
    // samples one more value: the report merges both.
    let reader = run(&program(
        "",
        &file,
        &format!("covers.read_ucd(); {}", sample(&[2])),
    ));
    assert!(reader.diagnostics.is_empty(), "{:?}", codes(&reader));
    assert_eq!(hits(&reader), vec![1, 1, 1, 0]);

    // Reading twice adds twice.
    let twice = run(&program("", &file, "covers.read_ucd(); covers.read_ucd();"));
    assert_eq!(hits(&twice), vec![2, 2, 0, 0]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn output_is_deterministic_and_matches_the_documented_layout() {
    let dir = temp_dir("determinism");
    let first = path_text(&dir.join("one.ucd"));
    let second = path_text(&dir.join("two.ucd"));
    let body = format!("{} covers.write_ucd();", sample(&[3, 3, 0]));
    assert!(run(&program("", &first, &body)).diagnostics.is_empty());
    assert!(run(&program("", &second, &body)).diagnostics.is_empty());
    let one = std::fs::read_to_string(&first).unwrap();
    assert_eq!(one, std::fs::read_to_string(&second).unwrap());
    let lines: Vec<&str> = one.lines().collect();
    assert_eq!(lines[0], "e1647-ucd\t1");
    assert!(lines[1].starts_with("model\t") && lines[1].len() == "model\t".len() + 16);
    assert_eq!(lines[2], "type\tsys");
    assert_eq!(lines.last(), Some(&"end"));
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("bucket\t") && l.ends_with("\t2"))
    );
    assert!(ucd::parse(&one).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_database_for_another_model_is_rejected_with_e0661() {
    let dir = temp_dir("mismatch");
    let file = path_text(&dir.join("m.ucd"));
    assert!(
        run(&program("", &file, "covers.write_ucd();"))
            .diagnostics
            .is_empty()
    );
    // A second group changes the model.
    let other = run(&program(
        "event other; cover other is { item v; };",
        &file,
        "covers.read_ucd();",
    ));
    assert_eq!(codes(&other), vec!["E0661"]);
    assert!(other.diagnostics[0].message.contains("does not match"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unreadable_or_missing_databases_report_precise_codes() {
    let dir = temp_dir("errors");
    let file = path_text(&dir.join("missing.ucd"));
    assert_eq!(
        codes(&run(&program("", &file, "covers.read_ucd();"))),
        vec!["E0663"]
    );
    let bad = path_text(&dir.join("bad.ucd"));
    std::fs::write(&bad, "e1647-ucd\t99\n").unwrap();
    let result = run(&program("", &bad, "covers.read_ucd();"));
    assert_eq!(codes(&result), vec!["E0660"]);
    assert!(result.diagnostics[0].message.contains("version '99'"));
    assert_eq!(
        codes(&run(&program("", "", "covers.write_ucd();"))),
        vec!["E0665"]
    );
    assert_eq!(
        codes(&run(
            "extend sys { run() is also { covers.write_ucd(); }; };"
        )),
        vec!["E0665"]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn get_ucd_path_reads_back_the_configured_path() {
    let result = run("extend sys { run() is also {
            out(covers.get_ucd_path() == \"\", \"\\n\");
            covers.set_ucd_path(\"x.ucd\");
            out(covers.get_ucd_path(), \"\\n\");
        }; };");
    assert!(result.diagnostics.is_empty(), "{:?}", codes(&result));
    assert_eq!(result.output, "TRUE\nx.ucd\n");
}

#[test]
fn parser_rejects_malformed_text_and_merge_is_all_or_nothing() {
    assert_eq!(ucd::parse("").unwrap_err().code, "E0660");
    assert_eq!(ucd::parse("nope\t1\n").unwrap_err().code, "E0660");
    let good = "e1647-ucd\t1\nmodel\t0000000000000000\n";
    for tail in [
        "",
        "end\nextra\n",
        "group\tg\t-\t1\nend\n",
        "type\tt\nbogus\nend\n",
        "type\tt\ngroup\tg\t?\t1\nend\n",
        "type\tt\ngroup\tg\t-\tx\nend\n",
        "type\tt\\q\nend\n",
    ] {
        let error = ucd::parse(&format!("{good}{tail}")).unwrap_err();
        assert_eq!(error.code, "E0660", "{tail:?}: {}", error.message);
    }
    // A correct fingerprint with an unknown type leaves the state alone.
    let mut state = run(&program("", "x", "")).coverage;
    let model = ucd::model_fingerprint(&state);
    let text = format!("e1647-ucd\t1\nmodel\t{model:016x}\ntype\tghost\nend\n");
    let database = ucd::parse(&text).unwrap();
    let before = state.clone();
    assert_eq!(
        ucd::merge_into(&mut state, &database).unwrap_err().code,
        "E0662"
    );
    assert_eq!(state, before);
}

#[test]
fn escaped_fields_survive_write_and_parse() {
    let mut state = run(&program("", "x", &sample(&[1]))).coverage;
    state[0].groups[0].items[0].buckets[0].label = "a\tb\\c\nd".to_string();
    let text = ucd::write_string(&state);
    assert!(text.contains("a\\tb\\\\c\\nd"));
    let database = ucd::parse(&text).unwrap();
    let mut merged = state.clone();
    ucd::merge_into(&mut merged, &database).unwrap();
    assert_eq!(
        merged[0].groups[0].items[0].buckets[1].hits,
        2 * state[0].groups[0].items[0].buckets[1].hits
    );
}

/// A unit with a per-unit-instance group. `setup_extra` runs in
/// `sys.setup()`, `run_extra` in `sys.run()` after `probe.go()` samples
/// `a = 1` once per call.
fn instance_program(path: &str, setup_extra: &str, run_extra: &str, calls: usize) -> String {
    let go = "probe.go();".repeat(calls);
    format!(
        "unit probe_u {{
    event e;
    !a: uint(bits: 2);
    cover e using per_unit_instance is {{ item a; }};
    go() is {{ a = 1; emit e; }};
}};
extend sys {{
    probe: probe_u is instance;
    setup() is also {{ set_config(cover, mode, normal); covers.set_ucd_path(\"{path}\"); {setup_extra} }};
    run() is also {{ {go} {run_extra} }};
}};
"
    )
}

fn instance_hits(result: &e1647::interp::RunResult) -> Vec<u64> {
    let group = result
        .coverage
        .iter()
        .flat_map(|entry| entry.groups.iter())
        .find(|group| group.unit_instance.is_some())
        .expect("a per-unit-instance group");
    group.items[0].buckets.iter().map(|b| b.hits).collect()
}

#[test]
fn per_unit_instance_groups_read_before_the_instance_exists_merge_later() {
    let dir = temp_dir("per-instance");
    let file = path_text(&dir.join("i.ucd"));
    let writer = run(&instance_program(&file, "", "covers.write_ucd();", 2));
    assert!(writer.diagnostics.is_empty(), "{:?}", writer.diagnostics);
    assert_eq!(instance_hits(&writer), vec![0, 2, 0, 0]);
    assert!(std::fs::read_to_string(&file).unwrap().contains("\t="));

    // `sys.setup()` runs before `probe` exists, so the read defers the
    // group; the run's own sample then adds to the loaded counts.
    let reader = run(&instance_program(&file, "covers.read_ucd();", "", 1));
    assert!(reader.diagnostics.is_empty(), "{:?}", reader.diagnostics);
    assert_eq!(instance_hits(&reader), vec![0, 3, 0, 0]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_database_group_whose_instance_never_exists_is_e0662_at_the_end() {
    let dir = temp_dir("never-exists");
    let file = path_text(&dir.join("n.ucd"));
    let writer = run(&instance_program(&file, "", "covers.write_ucd();", 1));
    assert!(writer.diagnostics.is_empty(), "{:?}", writer.diagnostics);
    let text = std::fs::read_to_string(&file).unwrap();
    // Rename the recorded instance so no instance of this run matches.
    let renamed = text
        .lines()
        .map(|line| {
            if line.starts_with("group\t") && line.contains("probe") {
                line.replace("probe", "ghost")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    assert_ne!(renamed, text, "the group line names the instance");
    std::fs::write(&file, renamed).unwrap();
    let reader = run(&instance_program(&file, "covers.read_ucd();", "", 1));
    assert_eq!(codes(&reader), vec!["E0662"]);
    assert!(reader.diagnostics[0].message.contains("ghost"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_wasm_error_is_e0664_with_the_action_and_path() {
    // The `wasm32` stubs of `read_file`/`write_file` return exactly this.
    let write = ucd::unavailable_error("write", "x.ucd");
    assert_eq!(write.code, "E0664");
    assert!(
        write
            .message
            .starts_with("cannot write coverage database 'x.ucd'")
    );
    let read = ucd::unavailable_error("read", "y.ucd");
    assert_eq!(read.code, "E0664");
    assert!(read.message.contains("'y.ucd'"));
    assert!(read.message.contains("file access is unavailable"));
}

fn cli(args: &[&str], source: &std::path::Path) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .args(args)
        .arg(source)
        .output()
        .unwrap()
}

#[test]
fn cli_flags_save_and_load_a_database() {
    let dir = temp_dir("cli");
    let source = dir.join("p.e");
    std::fs::write(
        &source,
        "extend sys {
    event cg;
    v: uint(bits: 2);
    cover cg is { item v; };
    setup() is also { set_config(cover, mode, normal); };
    run() is also { v = 1; emit cg; };
};
",
    )
    .unwrap();
    let file = path_text(&dir.join("c.ucd"));
    let saved = cli(&["--ucd-save", &file], &source);
    assert!(saved.status.success(), "{saved:?}");
    assert!(std::fs::read_to_string(&file).unwrap().contains("v"));

    let loaded = cli(&[&format!("--ucd-load={file}"), "--coverage"], &source);
    assert!(loaded.status.success(), "{loaded:?}");
    let stdout = String::from_utf8_lossy(&loaded.stdout);
    assert!(stdout.contains("cover cg (cg): 2 samples"), "{stdout}");
    assert!(stdout.contains("1 \"1\": 2/1 hits"), "{stdout}");

    // Load then save accumulates, and the file stays loadable.
    let both = cli(&["--ucd-load", &file, "--ucd-save", &file], &source);
    assert!(both.status.success(), "{both:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_database_failures_are_reported() {
    let dir = temp_dir("cli-errors");
    let source = dir.join("p.e");
    std::fs::write(&source, "extend sys { run() is also { out(\"x\"); }; };\n").unwrap();
    let missing = path_text(&dir.join("missing.ucd"));
    let output = cli(&["--ucd-load", &missing], &source);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("E0663"));

    // Collection was never enabled, so a save has nothing to write.
    let target = path_text(&dir.join("out.ucd"));
    let output = cli(&["--ucd-save", &target], &source);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("E0665"));
    assert!(!dir.join("out.ucd").exists());

    let output = cli(&["--ucd-save="], &source);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires a file name"));
    let _ = std::fs::remove_dir_all(&dir);
}
