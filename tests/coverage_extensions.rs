//! Item `using also` extension overrides (14.6): positive, invalid-placement
//! and interaction fixtures under `tests/fixtures/coverage-extensions`.
//! Each `.e` fixture has `.expected` diagnostics, `.out` program output and
//! a `.coverage` summary of the reported coverage view.

use std::{fs, path::Path};

fn coverage_summary(coverage: Vec<e1647::coverage::TypeCoverage>) -> String {
    let mut report = String::new();
    for entry in coverage {
        for group in entry.groups {
            let grade = group
                .grade()
                .map_or("none".to_owned(), |grade| format!("{grade:.3}"));
            let suffix = group
                .unit_instance
                .as_ref()
                .map_or(String::new(), |path| format!("@{path}"));
            report.push_str(&format!(
                "{}.{}{suffix} samples={} grade={}\n",
                entry.type_name, group.name, group.samples, grade
            ));
            for item in &group.items {
                let grade = item
                    .grade()
                    .map_or("none".to_owned(), |grade| format!("{grade:.3}"));
                report.push_str(&format!(
                    "{} buckets={} graded={} grade={} samples={} weight={} per_instance={}\n",
                    item.name,
                    item.buckets.len(),
                    item.graded_bucket_count(),
                    grade,
                    item.samples,
                    item.weight,
                    item.per_instance
                ));
                for bucket in &item.buckets {
                    report.push_str(&format!(
                        "  {} [{}..{}] goal={} hits={} excluded={}\n",
                        bucket.label,
                        bucket.lo,
                        bucket.hi,
                        bucket.goal,
                        bucket.hits,
                        bucket.excluded
                    ));
                }
            }
            for item in &group.derived {
                report.push_str(&format!(
                    "{} samples={} total={:?} goal={} weight={} grade={:?}\n",
                    item.name,
                    item.samples,
                    item.total_combos,
                    item.goal,
                    item.weight,
                    item.grade()
                ));
                for (label, hits) in &item.combos {
                    report.push_str(&format!("  {label} hits={hits}\n"));
                }
            }
        }
    }
    report
}

#[test]
fn coverage_extension_fixtures() {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/coverage-extensions");
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "e"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    for path in paths {
        let parsed = e1647::parser::parse(&fs::read_to_string(&path).unwrap());
        let mut diagnostics = parsed.diagnostics;
        let mut output = String::new();
        let mut coverage = Vec::new();
        if diagnostics.is_empty() {
            let elaborated = e1647::elab::elaborate(&parsed.declarations);
            diagnostics = elaborated.diagnostics.clone();
            if diagnostics.is_empty() {
                diagnostics = e1647::typing::check_types(&elaborated);
            }
            if diagnostics.is_empty() {
                let result = e1647::interp::run(&elaborated, 1);
                diagnostics = result.diagnostics;
                output = result.output;
                coverage = result.coverage;
            }
        }
        let diagnostics = if diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            diagnostics
                .iter()
                .map(|diagnostic| format!("{}\n", diagnostic.render()))
                .collect()
        };
        let summary = coverage_summary(coverage);
        assert_eq!(
            diagnostics,
            fs::read_to_string(path.with_extension("expected")).unwrap(),
            "{path:?}"
        );
        assert_eq!(
            output,
            fs::read_to_string(path.with_extension("out")).unwrap(),
            "{path:?}"
        );
        assert_eq!(
            summary,
            fs::read_to_string(path.with_extension("coverage")).unwrap(),
            "{path:?}"
        );
    }
}
