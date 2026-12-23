//! LANG-11: the read-only `files.*` queries and the E0540 non-goal
//! diagnostic for the file-mutating names.

use std::fs;

fn run(source: &str) -> (String, Vec<String>) {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    (
        result.output,
        result.diagnostics.iter().map(|d| d.render()).collect(),
    )
}

fn program(body: &str) -> String {
    format!("extend sys {{ run() is also {{ {body} }}; }};")
}

#[test]
fn queries_report_file_system_state() {
    let dir = std::env::temp_dir().join(format!("e1647-files-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("data.txt");
    fs::write(&file, b"12345").unwrap();
    let file = file.to_str().unwrap().to_owned();
    let dir_text = dir.to_str().unwrap().to_owned();
    let missing = format!("{dir_text}/absent.bin");
    let body = format!(
        "out(files.file_exists(\"{file}\"), files.file_exists(\"{missing}\"), \"\\n\");\
         out(files.file_is_regular(\"{file}\"), files.file_is_regular(\"{dir_text}\"), \"\\n\");\
         out(files.file_is_dir(\"{dir_text}\"), files.file_is_dir(\"{file}\"), \"\\n\");\
         out(files.file_is_link(\"{file}\"), files.file_is_link(\"{missing}\"), \"\\n\");\
         out(files.file_is_readable(\"{file}\"), files.file_is_readable(\"{missing}\"), \"\\n\");\
         out(files.file_is_writable(\"{file}\"), files.file_is_writable(\"{missing}\"), \"\\n\");\
         out(files.file_size(\"{file}\"), \"\\n\");"
    );
    let (output, diagnostics) = run(&program(&body));
    fs::remove_dir_all(&dir).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        output,
        "TRUEFALSE\nTRUEFALSE\nTRUEFALSE\nFALSEFALSE\nTRUEFALSE\nTRUEFALSE\n5\n"
    );
}

#[test]
fn extension_is_textual() {
    let (output, diagnostics) = run(&program(
        "out(files.file_extension(\"a/b.tar.gz\"), \"|\", files.file_extension(\"dir.d/name\"), \"|\", files.file_extension(\"x.\"), \"|\\n\");",
    ));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(output, "gz|||\n");
}

#[test]
fn queries_reject_wrong_arguments() {
    for body in [
        "out(files.file_exists());",
        "out(files.file_exists(1));",
        "out(files.file_size(\"a\", \"b\"));",
    ] {
        let (_, diagnostics) = run(&program(body));
        assert!(
            diagnostics.iter().any(|d| d.contains("E0402")),
            "{body}: {diagnostics:?}"
        );
    }
}

#[test]
fn size_of_missing_file_is_a_runtime_error() {
    let (_, diagnostics) = run(&program(
        "out(files.file_size(\"/nonexistent-e1647/none\"));",
    ));
    assert!(
        diagnostics
            .iter()
            .any(|d| d.contains("E0401") && d.contains("files.file_size")),
        "{diagnostics:?}"
    );
}

#[test]
fn mutating_routines_are_a_documented_non_goal() {
    for name in [
        "file_delete",
        "file_copy",
        "file_rename",
        "file_append",
        "file_age",
        "write_string_list",
        "new_temp_file",
        "add_file_type",
        "get_file_type",
    ] {
        let (_, diagnostics) = run(&program(&format!("files.{name}(\"x\");")));
        assert!(
            diagnostics
                .iter()
                .any(|d| d.contains("E0540") && d.contains(name)),
            "{name}: {diagnostics:?}"
        );
    }
}

#[test]
fn unknown_files_member_stays_e0405() {
    let (_, diagnostics) = run(&program("files.no_such_routine(\"x\");"));
    assert!(
        diagnostics.iter().any(|d| d.contains("E0405")),
        "{diagnostics:?}"
    );
}
