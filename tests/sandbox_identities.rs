#[test]
fn derived_json_exposes_bucket_identities_and_unsampled_combinations() {
    let source = r#"
        extend sys {
            event cg;
            !n: uint(bits: 2) = 0;
            !flag: bool = FALSE;
            cover cg is {
                item n: uint(bits: 2);
                item flag: bool;
                cross n, flag;
            };
            setup() is also { set_config(cover, mode, normal); };
            run() is also {
                n = 0; flag = FALSE; emit cg;
                n = 3; flag = TRUE; emit cg;
            };
        };
    "#;
    let response = e1647::sandbox::evaluate(source, e1647::sandbox::Operation::Run, 1);
    assert!(response.ok(), "{:?}", response.diagnostics);
    let derived = &response.coverage[0].groups[0].derived[0];
    assert_eq!(derived.bucket_identities().len(), 2);
    let unsampled = response.coverage[0].groups[0]
        .derived_unsampled_bucket_identities(0)
        .expect("finite integer/Boolean cross domain");
    assert_eq!(unsampled.len(), 6, "{unsampled:?}");
    let json = response.to_json();
    assert!(json.contains("\"bucketIds\":[[\"basic:"));
    assert!(json.contains("\"unsampled\":[[\"basic:"));
}
