//! TS-11: unresolved and ambiguous names are diagnosed before execution,
//! and a shared enumerand binds to the same declaration in the type pass
//! and at run time.

use e1647::resolve::uses::UseTarget;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn name_diagnostic_fixtures_match_expected() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/name-diagnostics");
    let mut checked = 0;
    for entry in fs::read_dir(&directory).unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|extension| extension != "e") {
            continue;
        }
        let parsed = e1647::parser::parse(&fs::read_to_string(&path).unwrap());
        let elaborated = parsed.elaborate();
        let mut diagnostics = parsed.diagnostics.clone();
        diagnostics.extend(elaborated.diagnostics.iter().cloned());
        diagnostics.extend(e1647::typing::check_types(&elaborated));
        diagnostics.sort_by_key(|diagnostic| (diagnostic.start.byte, diagnostic.code));
        let actual: String = if diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            diagnostics
                .iter()
                .map(|diagnostic| format!("{}\n", diagnostic.render()))
                .collect()
        };
        let expected = fs::read_to_string(path.with_extension("expected")).unwrap();
        assert_eq!(actual, expected, "{}", path.display());
        checked += 1;
    }
    assert!(checked >= 5, "{checked}");
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("e1647-names-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for (file, text) in files {
            fs::write(dir.join(file), text).unwrap();
        }
        Self(dir)
    }

    fn run(&self, file: &str) -> (bool, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(self.0.join(file))
            .output()
            .expect("run e1647");
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        (output.status.success(), text)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Names declared in imported files resolve through the loaded modules; an
/// enumerand two imports declare is ambiguous, and a name no loaded file
/// declares (the import is missing) is unresolved in the file that uses it.
#[test]
fn imported_names_resolve_through_module_scopes() {
    let files = Scratch::new(
        "imports",
        &[
            (
                "colors.e",
                "<'\ntype color_t: [red, green];\ndefine LIMIT 3;\n'>\n",
            ),
            (
                "lights.e",
                "<'\ntype light_t: [amber, red];\nextend sys { count(): uint is { return 2; }; };\n'>\n",
            ),
            (
                "good.e",
                "<'\nimport colors;\nimport lights;\nextend sys { run() is also { \
                 var c: color_t = red; var n: uint = count() + LIMIT; print c, green, amber, n; }; };\n'>\n",
            ),
            (
                "shared.e",
                "<'\nimport colors;\nimport lights;\nextend sys { run() is also { print red; }; };\n'>\n",
            ),
            (
                "missing.e",
                "<'\nimport colors;\nextend sys { run() is also { print amber; }; };\n'>\n",
            ),
            ("absent.e", "<'\nimport nowhere;\n'>\n"),
        ],
    );
    let (ok, text) = files.run("good.e");
    assert!(ok, "{text}");
    for (file, code) in [
        ("shared.e", "E0741"),
        ("missing.e", "E0745"),
        ("absent.e", "E0205"),
    ] {
        let (ok, text) = files.run(file);
        assert!(!ok && text.contains(code), "{file}: {text}");
        assert!(text.contains(&format!("{file}:")), "{file}: {text}");
    }
}

/// `x` is the first enumerand of `a_t` and the second of `b_t`, so reading
/// it as `a_t`'s (the first declaring type) changes each result below.
const SHARED: &str = "<'
type a_t: [x, y];
type b_t: [z, x];
struct item_s { k: b_t; };
struct s {
    f: b_t;
    g: list of b_t;
    KEEP
};
extend sys {
    p: s;
    take(v: list of b_t) is { print v.has(it == z), v[0] == p.f; };
    run() is also {
        var v: b_t = x;
        var l: list of b_t = {z; x; z};
        BODY
    };
};
'>
";

/// Each form of the enumerand audit: the type pass binds every `x` to
/// `b_t`'s enumerand, and the run takes the same one.
#[test]
fn audited_forms_bind_one_enumerand_in_both_stages() {
    // (keep constraints, run statements, expected output)
    let forms: &[(&str, &str, &str)] = &[
        ("", "print v in [x];", "TRUE\n"),
        ("", "print v in [x, z];", "TRUE\n"),
        ("", "print v in [x..x];", "TRUE\n"),
        ("", "print v in {x};", "TRUE\n"),
        ("", "print v in {z; x};", "TRUE\n"),
        ("", "print x in l;", "TRUE\n"),
        ("", "print x in [v];", "TRUE\n"),
        ("", "print l == {z; x; z};", "TRUE\n"),
        ("", "print {z; x; z} != l;", "FALSE\n"),
        ("", "print l.is_a_permutation({x; z; z});", "TRUE\n"),
        ("", "l.add(x); print l.count(it == v);", "2\n"),
        ("", "take({x; x});", "FALSE TRUE\n"),
        (
            "",
            "l.insert(0, x); l.push0(x); l.add0({x}); print l.count(it == v);",
            "4\n",
        ),
        ("", "l.resize(5, x); print l.count(it == v);", "3\n"),
        ("", "print (v) in_table { x; };", "TRUE\n"),
        ("", "print (v) in_table { [x, z]; };", "TRUE\n"),
        ("keep f in [x..x];", "print p.f == v;", "TRUE\n"),
        ("keep f not in [x];", "print p.f == v;", "FALSE\n"),
        ("", "print v == (TRUE ? x : z);", "TRUE\n"),
        (
            "",
            "var k: list(key: k) of item_s = {new item_s with { k = x; }}; print k.key_exists(x);",
            "TRUE\n",
        ),
        ("keep f == x;", "print p.f == v;", "TRUE\n"),
        ("keep x == f;", "print p.f == v;", "TRUE\n"),
        ("keep f in [x];", "print p.f == v;", "TRUE\n"),
        ("keep f in {x};", "print p.f == v;", "TRUE\n"),
        ("keep f == (TRUE ? x : z);", "print p.f == v;", "TRUE\n"),
        (
            "keep soft f == select { 100: x; };",
            "print p.f == v;",
            "TRUE\n",
        ),
        ("keep g == {x; x};", "print p.g == {v; v};", "TRUE\n"),
        (
            "keep x in g; keep g.size() == 1;",
            "print p.g == {v};",
            "TRUE\n",
        ),
        (
            "keep g.size() == 2; keep g.is_a_permutation({x; z});",
            "print p.g.has(it == v);",
            "TRUE\n",
        ),
    ];
    for (position, (keep, body, expected)) in forms.iter().enumerate() {
        let source = SHARED.replace("KEEP", keep).replace("BODY", body);
        let parsed = e1647::parser::parse(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let elaborated = parsed.elaborate();
        assert_eq!(e1647::typing::check_types(&elaborated), [], "{keep} {body}");
        let table = e1647::typing::bind_value_uses(&elaborated);
        let owners: BTreeSet<&str> = table
            .uses()
            .iter()
            .filter(|used| used.name == "x")
            .map(|used| match &used.target {
                UseTarget::Resolved(id) => elaborated.names.enumerand_owner(*id).unwrap_or("?"),
                _ => "unbound",
            })
            .collect();
        assert_eq!(owners, BTreeSet::from(["b_t"]), "{keep} {body}");
        let files = Scratch::new(&format!("shared-{position}"), &[("form.e", &source)]);
        let (ok, text) = files.run("form.e");
        assert!(ok, "{keep} {body}: {text}");
        assert_eq!(text, *expected, "{keep} {body}");
    }
}
