//! TS-01: the type pass and the interpreter bind a shared enumerand name to
//! the same type.

use std::process::Command;

fn run(name: &str, source: &str) -> (bool, String) {
    let path = std::env::temp_dir().join(format!("e1647-bind-{name}-{}.e", std::process::id()));
    std::fs::write(&path, source).expect("write the source");
    let output = Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(&path)
        .output()
        .expect("run e1647");
    let _ = std::fs::remove_file(&path);
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    (output.status.success(), text)
}

fn program(body: &str) -> String {
    format!(
        "<'\ntype color_t : [red, green];\ntype light_t : [amber, red];\nextend sys {{\n    \
         l : light_t;\n    take(a: light_t) is {{ for each (c) in [amber..a] {{ out(c) }} }};\n    \
         give(): light_t is {{ return red }};\n    run() is also {{\n{body}\n    }};\n}};\n'>\n"
    )
}

/// Each body iterates `amber..<bound value>`, which only works when the bare
/// `red` became a `light_t` value, the type the checker requires there.
#[test]
fn the_expected_type_picks_the_enumerand_at_run_time() {
    let cases = [
        ("argument", "take(red);"),
        (
            "variable",
            "var x : light_t = red; for each (c) in [amber..x] { out(c) };",
        ),
        ("field", "l = red; for each (c) in [amber..l] { out(c) };"),
        ("result", "for each (c) in [amber..give()] { out(c) };"),
        ("bound", "for each (c) in [amber..red] { out(c) };"),
    ];
    for (name, body) in cases {
        let (ok, text) = run(name, &program(body));
        assert!(ok, "{name}: {text}");
        assert!(text.contains("amberred"), "{name}: {text}");
    }
}

#[test]
fn comparisons_ranges_and_case_arms_follow_the_other_operand() {
    let (ok, text) = run(
        "compare",
        &program(
            "l = red; if l in [amber..red] { out(\"in\") }; \
             case l { red: { out(\"case\") }; };",
        ),
    );
    assert!(ok, "{text}");
    assert!(text.contains("incase"), "{text}");
}

#[test]
fn positions_with_no_type_are_reported() {
    for (name, body) in [
        ("receiver", "out(red.as_a(int));"),
        ("both", "out(red == red);"),
        ("untyped", "var x := red;"),
    ] {
        let (ok, text) = run(name, &program(body));
        assert!(!ok && text.contains("E0741"), "{name}: {text}");
    }
}

#[test]
fn a_type_repeated_across_imports_is_reported_in_its_own_file() {
    let dir = std::env::temp_dir().join(format!("e1647-bind-dup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create the directory");
    std::fs::write(dir.join("a.e"), "<'\ntype t : [x];\n'>\n").expect("write a.e");
    std::fs::write(dir.join("b.e"), "<'\n\ntype t : [y];\n'>\n").expect("write b.e");
    std::fs::write(dir.join("top.e"), "<'\nimport a;\nimport b;\n'>\n").expect("write top.e");
    let output = Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(dir.join("top.e"))
        .output()
        .expect("run e1647");
    let _ = std::fs::remove_dir_all(&dir);
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("b.e:3:") && text.contains("E0201"), "{text}");
}

#[test]
fn diagnostics_from_imported_files_name_that_file() {
    let dir = std::env::temp_dir().join(format!("e1647-bind-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create the directory");
    let cases = [
        // well-formedness, type pass, run time
        ("E0203", "<'\n\nstruct s { f: missing_t; };\n'>\n"),
        (
            "E0220",
            "<'\n\nextend sys { m() is { var x: int = \"s\" }; };\n'>\n",
        ),
        (
            "E0745",
            "<'\n\nextend sys { run() is also { nothing() }; };\n'>\n",
        ),
        (
            "E0404",
            "<'\n\nextend sys { run() is also { var l: list of int; print l[1] }; };\n'>\n",
        ),
    ];
    for (code, lib) in cases {
        std::fs::write(dir.join("lib.e"), lib).expect("write lib.e");
        std::fs::write(dir.join("top.e"), "<'\nimport lib;\n'>\n").expect("write top.e");
        let output = Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(dir.join("top.e"))
            .output()
            .expect("run e1647");
        let text = String::from_utf8_lossy(&output.stderr);
        assert!(text.contains("lib.e:3:") && text.contains(code), "{text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
