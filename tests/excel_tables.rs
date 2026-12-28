//! STD-02: `excel_to_table` and `table_manager.read_table_from_excel` over
//! the project's own `.xlsx` reader. The workbooks are written by
//! `tests/data/make_xlsx.py`.

use std::{fs, path::PathBuf};

fn data(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    // e string literals treat a backslash as an escape.
    path.display().to_string().replace('\\', "/")
}

/// Parse and run `body` as the statements of `sys.run()`; the output and
/// the diagnostics.
fn run(body: &str) -> (String, Vec<String>) {
    let source = format!("extend sys {{\n    run() is also {{\n{body}\n    }};\n}};\n");
    let parsed = e1647::parser::parse(&source);
    if !parsed.diagnostics.is_empty() {
        let rendered = parsed.diagnostics.iter().map(|d| d.render()).collect();
        return (String::new(), rendered);
    }
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    let rendered = result.diagnostics.iter().map(|d| d.render()).collect();
    (result.output, rendered)
}

#[test]
fn reads_every_compression_form() {
    for name in ["regs", "regs-stored", "regs-blocks", "regs-fixed"] {
        // The default extension is .xlsx.
        let file = data(name);
        let (output, diagnostics) = run(&format!(
            r#"var t: table = table_manager.read_table_from_excel("{file}", "Sheet1", "regs");
            out(t.get_columns_num(), " ", t.get_rows_num(), "\n");
            for i from 0 to t.get_rows_num() - 1 {{
                var r: table_row = t.get_row(i);
                out(r.get_data(1), "|", r.get_data(2), "|", r.get_data(3), "|", r.get_csv_line_num(), "\n");
            }};
            out(t.get_excel_sheet_name(), " csv='", t.get_csv_file_name(), "'\n");
            var f: table = table_manager.read_table_from_excel("{file}", "Sheet1", "flags");
            out(f.get_row(0).get_data(1), " ", f.get_row(0).get_data(2), "\n");
            var big: table = table_manager.read_table_from_excel("{file}", "Big data", "big");
            out(big.get_rows_num(), " ", big.get_row(399).get_data(2), "\n");
            var tables: list of table = table_manager.read_all_tables_from_excel("{file}", "Sheet1");
            out(tables.size(), "\n");
            var none: table = table_manager.read_table_from_excel("{file}", "Sheet1", "absent", FALSE);
            out(none == NULL, "\n");"#
        ));
        assert_eq!(diagnostics, Vec::<String>::new(), "{name}");
        assert_eq!(
            output,
            "3 2\nctrl|8|a & b <c> A|3\nstat|4||4\nSheet1 csv=''\nirq TRUE\n400 17\n2\nTRUE\n",
            "{name}"
        );
    }
}

#[test]
fn excel_to_table_expands_worksheet_rows() {
    let file = data("regs.xlsx");
    let (output, diagnostics) = run(&format!(
        r#"table from excel_to_table("{file}", "Sheet1", "regs") using filter = table_column("name") == "ctrl" with {{
            out("<#name> <#width>\n");
        }};"#
    ));
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(output, "ctrl 8\n");
}

#[test]
fn reports_each_failure() {
    let directory = std::env::temp_dir().join(format!("e1647-xlsx-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let workbook = fs::read(data("regs-stored.xlsx")).unwrap();
    let write = |name: &str, bytes: &[u8]| {
        let path = directory.join(name);
        fs::write(&path, bytes).unwrap();
        path.display().to_string().replace('\\', "/")
    };
    let mut damaged = workbook.clone();
    let at = damaged
        .windows(7)
        .position(|window| window == b"<sheets")
        .unwrap();
    damaged[at + 1] = b'S';
    let cases = [
        (
            data("regs.xlsx"),
            "Nope",
            "no sheet 'Nope' in the workbook (sheets: Sheet1, Big data)",
        ),
        (data("regs.xlsx"), "Sheet1", "no table 'absent'"),
        (
            data("regs.xls"),
            "Sheet1",
            "the legacy binary .xls format is not supported",
        ),
        (data("missing.xlsx"), "Sheet1", "cannot read"),
        (
            write("text.xlsx", b"name,width\n"),
            "Sheet1",
            "not an .xlsx (ZIP) workbook",
        ),
        (
            write("crc.xlsx", &damaged),
            "Sheet1",
            "fails its length or CRC check",
        ),
        (
            write("cut.xlsx", &workbook[workbook.len() - 100..]),
            "Sheet1",
            "damaged ZIP archive",
        ),
    ];
    for (file, sheet, expected) in cases {
        let (_, runtime) = run(&format!(
            r#"var t: table = table_manager.read_table_from_excel("{file}", "{sheet}", "absent");"#
        ));
        assert!(
            runtime.len() == 1 && runtime[0].contains("E0401") && runtime[0].contains(expected),
            "{file}: {runtime:?}"
        );
        let (_, expansion) = run(&format!(
            r#"table from excel_to_table("{file}", "{sheet}", "absent") with {{ out("x"); }};"#
        ));
        assert!(
            expansion[0].contains("E0136") && expansion[0].contains(expected),
            "{file}: {expansion:?}"
        );
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn checks_argument_counts() {
    let (_, diagnostics) = run(r#"table_manager.read_table_from_excel("f", "s");"#);
    assert!(diagnostics[0].contains("E0402"), "{diagnostics:?}");
    let (_, diagnostics) = run(r#"table from excel_to_table("f", "s") with { out("x"); };"#);
    assert!(
        diagnostics[0].contains("expects 3 argument(s)"),
        "{diagnostics:?}"
    );
}
