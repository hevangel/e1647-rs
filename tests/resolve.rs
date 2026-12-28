//! TS-01 resolver tests: binding results for types, members, enumerands and
//! module scope, plus a differential check against the checker's E0203.

use e1647::check::check_declarations;
use e1647::parser::parse;
use e1647::resolve::{BindingKind, Namespace, Resolution, ResolveModel};
use std::collections::BTreeSet;
use std::fs;

fn model(source: &str) -> ResolveModel {
    // Parsing includes the checker's diagnostics; resolver tests inspect
    // the model directly, including for deliberately invalid sources.
    let parsed = parse(source);
    ResolveModel::from_declarations(&parsed.declarations)
}

fn resolved(resolution: Resolution) -> u32 {
    match resolution {
        Resolution::Resolved(id) => id.0,
        other => panic!("expected a resolved binding, got {other:?}"),
    }
}

#[test]
fn extend_members_join_the_base_type_regardless_of_order() {
    let m = model("extend pkt { extra: uint; }; struct pkt { len: uint; };");
    assert!(matches!(
        m.resolve_declared("pkt", Namespace::Value, "extra"),
        Resolution::Resolved(_)
    ));
    assert!(matches!(
        m.resolve_declared("pkt", Namespace::Value, "len"),
        Resolution::Resolved(_)
    ));
    assert!(m.unresolved_type_references().is_empty());
}

#[test]
fn extend_of_undeclared_type_is_unresolved() {
    let parsed = parse("extend ghost { x: uint; };");
    let m = ResolveModel::from_declarations(&parsed.declarations);
    let bad = m.unresolved_type_references();
    assert_eq!(bad.len(), 1);
    assert_eq!(bad[0].name, "ghost");
}

#[test]
fn inherited_member_resolves_through_like_but_not_as_declared() {
    let m = model(
        "struct base { id: uint; static count: uint; }; struct derived like base { tag: uint; };",
    );
    let base_id = resolved(m.resolve_declared("base", Namespace::Value, "id"));
    assert_eq!(
        resolved(m.resolve_member("derived", Namespace::Value, "id")),
        base_id
    );
    assert_eq!(
        m.resolve_declared("derived", Namespace::Value, "id"),
        Resolution::Unresolved
    );
    assert_eq!(
        m.resolve_declared("derived", Namespace::Value, "count"),
        Resolution::Unresolved
    );
}

#[test]
fn derived_member_shadows_the_inherited_one() {
    let m = model("struct a { v: uint; }; struct b like a { v: int; };");
    let own = resolved(m.resolve_declared("b", Namespace::Value, "v"));
    let inherited = resolved(m.resolve_declared("a", Namespace::Value, "v"));
    assert_ne!(own, inherited);
    assert_eq!(resolved(m.resolve_member("b", Namespace::Value, "v")), own);
}

#[test]
fn like_cycles_terminate() {
    let m = model("struct a like b { }; struct b like a { };");
    assert_eq!(
        m.resolve_member("a", Namespace::Value, "nothing"),
        Resolution::Unresolved
    );
}

#[test]
fn methods_and_fields_use_separate_namespaces() {
    let m = model("struct s { size: uint; size(): uint is { return 1; }; };");
    let field = resolved(m.resolve_declared("s", Namespace::Value, "size"));
    let method = resolved(m.resolve_declared("s", Namespace::Method, "size"));
    assert_ne!(field, method);
    assert_eq!(
        m.binding(e1647::resolve::BindingId(method)).unwrap().kind,
        BindingKind::Method
    );
}

#[test]
fn enumerands_resolve_in_type_context_and_flag_cross_type_ambiguity() {
    let m = model("type color: [red, green]; type light: [red, off]; struct s { m: [lo, hi]; };");
    assert!(matches!(
        m.resolve_enumerand_in("color", "red"),
        Resolution::Resolved(_)
    ));
    assert_eq!(
        m.resolve_enumerand_in("color", "off"),
        Resolution::Unresolved
    );
    assert!(matches!(m.resolve_enumerand("red"), Resolution::Ambiguous(ids) if ids.len() == 2));
    assert!(matches!(
        m.resolve_enumerand("green"),
        Resolution::Resolved(_)
    ));
    assert!(matches!(m.resolve_enumerand("hi"), Resolution::Resolved(_)));
    assert_eq!(m.resolve_enumerand("blue"), Resolution::Unresolved);
    // A plain field is not an enumerand.
    assert_eq!(m.resolve_enumerand_in("s", "m"), Resolution::Unresolved);
}

#[test]
fn module_scope_reports_duplicate_and_missing_types() {
    let m = model("struct a { x: nowhere; }; struct a { y: uint; };");
    assert!(matches!(m.resolve_type("a"), Resolution::Ambiguous(ids) if ids.len() == 2));
    assert_eq!(m.resolve_type("nowhere"), Resolution::Unresolved);
    let names: Vec<_> = m
        .unresolved_type_references()
        .iter()
        .map(|r| r.name.clone())
        .collect();
    assert_eq!(names, vec!["nowhere".to_owned()]);
}

#[test]
fn template_formals_and_builtins_are_not_unresolved() {
    let m = model("template struct box of (<t'type>) { v: uint; w: string; };");
    assert!(m.unresolved_type_references().is_empty());
}

#[test]
fn lowercase_named_type_in_method_signature_is_a_reference() {
    let m = model("struct s { f(p: missing): other is { return 1; }; };");
    let names: BTreeSet<_> = m
        .unresolved_type_references()
        .iter()
        .map(|r| r.name.clone())
        .collect();
    assert_eq!(
        names,
        ["missing".to_owned(), "other".to_owned()]
            .into_iter()
            .collect()
    );
}

fn only_method_scope(m: &ResolveModel, ty: &str, method: &str) -> e1647::resolve::ScopeId {
    let scopes = m.method_scopes(ty, method);
    assert_eq!(scopes.len(), 1, "{ty}.{method}: {scopes:?}");
    scopes[0]
}

#[test]
fn parameters_shadow_fields_and_fall_back_to_members() {
    let m = model("struct s { v: uint; w: uint; f(v: int) is { return; }; };");
    let scope = only_method_scope(&m, "s", "f");
    let param = resolved(m.resolve(scope, Namespace::Value, "v"));
    let field = resolved(m.resolve_declared("s", Namespace::Value, "v"));
    assert_ne!(param, field);
    assert_eq!(
        resolved(m.resolve(scope, Namespace::Value, "w")),
        resolved(m.resolve_declared("s", Namespace::Value, "w"))
    );
    assert_eq!(
        m.resolve(scope, Namespace::Value, "nothing"),
        Resolution::Unresolved
    );
}

#[test]
fn locals_are_block_scoped_and_shadow_parameters() {
    let m = model(
        "struct s { f(p: int) is { var x: int = 1; if p == 1 { var p: uint = 2; var y: int = 3; }; }; };",
    );
    let scope = only_method_scope(&m, "s", "f");
    // Method scope: parameter `p` and local `x`; `y` lives in the if block.
    assert!(matches!(
        m.resolve(scope, Namespace::Value, "x"),
        Resolution::Resolved(_)
    ));
    assert_eq!(
        m.resolve(scope, Namespace::Value, "y"),
        Resolution::Unresolved
    );
    let outer_p = resolved(m.resolve(scope, Namespace::Value, "p"));
    let blocks = m.child_scopes(scope);
    assert_eq!(blocks.len(), 1);
    let inner_p = resolved(m.resolve(blocks[0], Namespace::Value, "p"));
    assert_ne!(inner_p, outer_p);
    assert!(matches!(
        m.resolve(blocks[0], Namespace::Value, "y"),
        Resolution::Resolved(_)
    ));
    assert_eq!(
        resolved(m.resolve(blocks[0], Namespace::Value, "x")),
        resolved(m.resolve(scope, Namespace::Value, "x"))
    );
}

#[test]
fn for_each_binds_it_or_the_named_variable_and_index() {
    let m = model(
        "struct s { l: list of int; f() is { for each in l { var a: int = 1; }; for each (e) using index (i) in l { }; for k from 0 to 3 { }; }; };",
    );
    let scope = only_method_scope(&m, "s", "f");
    let blocks = m.child_scopes(scope);
    assert_eq!(blocks.len(), 3);
    assert!(matches!(
        m.resolve(blocks[0], Namespace::Value, "it"),
        Resolution::Resolved(_)
    ));
    assert!(matches!(
        m.resolve(blocks[0], Namespace::Value, "a"),
        Resolution::Resolved(_)
    ));
    assert_eq!(
        m.resolve(blocks[1], Namespace::Value, "it"),
        Resolution::Unresolved
    );
    for name in ["e", "i"] {
        assert!(matches!(
            m.resolve(blocks[1], Namespace::Value, name),
            Resolution::Resolved(_)
        ));
    }
    assert!(matches!(
        m.resolve(blocks[2], Namespace::Value, "k"),
        Resolution::Resolved(_)
    ));
    // Loop variables do not leak into the method scope.
    assert_eq!(
        m.resolve(scope, Namespace::Value, "it"),
        Resolution::Unresolved
    );
    assert_eq!(
        m.resolve(scope, Namespace::Value, "k"),
        Resolution::Unresolved
    );
    // Fields stay visible inside loop bodies.
    assert!(matches!(
        m.resolve(blocks[0], Namespace::Value, "l"),
        Resolution::Resolved(_)
    ));
}

#[test]
fn local_variable_types_are_type_references() {
    let m = model("struct s { f() is { var x: ghost = 1; var y: s = 1; }; };");
    let names: Vec<_> = m
        .unresolved_type_references()
        .iter()
        .map(|r| r.name.clone())
        .collect();
    assert_eq!(names, vec!["ghost".to_owned()]);
}

#[test]
fn extension_bodies_each_get_a_method_scope() {
    let m = model("struct s { f() is { }; }; extend s { f() is also { var z: int = 1; }; };");
    assert_eq!(m.method_scopes("s", "f").len(), 2);
}

/// Differential: over every fixture that parses, each type name the
/// resolver leaves unresolved in a field/signature position is also an
/// E0203 from the checker (the checker now draws its universe from the
/// resolver, so this guards the wiring and the reference collection).
#[test]
fn resolver_unresolved_types_are_a_subset_of_checker_unknown_types() {
    let mut checked = 0;
    let mut stack = vec![std::path::PathBuf::from("tests/fixtures")];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("e") {
                continue;
            }
            let Ok(source) = fs::read_to_string(&path) else {
                continue;
            };
            let parsed = parse(&source);
            if !parsed.diagnostics.is_empty() {
                continue;
            }
            let model = ResolveModel::from_declarations(&parsed.declarations);
            let diags = check_declarations(&parsed.declarations);
            let flagged: BTreeSet<_> = diags
                .iter()
                .filter(|d| d.code == "E0203")
                .map(|d| (d.start.byte, d.end.byte))
                .collect();
            for reference in model.unresolved_type_references() {
                assert!(
                    flagged.contains(&(reference.span.0.byte, reference.span.1.byte)),
                    "{}: '{}' unresolved by resolver but not E0203",
                    path.display(),
                    reference.name
                );
            }
            checked += 1;
        }
    }
    assert!(checked > 50, "only {checked} fixtures compared");
}

fn uses<'a>(m: &'a ResolveModel, name: &str) -> Vec<&'a e1647::resolve::Reference> {
    m.references()
        .filter(|r| r.namespace != Namespace::Type && r.name == name)
        .collect()
}

fn kind_of(m: &ResolveModel, resolution: &Resolution) -> Option<BindingKind> {
    match resolution {
        Resolution::Resolved(id) => m.binding(*id).map(|b| b.kind),
        _ => None,
    }
}

#[test]
fn expression_uses_resolve_to_params_locals_and_fields() {
    let m = model(
        "struct s { f: uint; g(p: uint): uint is { var l: uint = p; return l + f + other; }; };",
    );
    let p = uses(&m, "p");
    assert_eq!(p.len(), 1);
    assert_eq!(kind_of(&m, &p[0].resolution), Some(BindingKind::Value));
    let binding = match &p[0].resolution {
        Resolution::Resolved(id) => m.binding(*id).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(binding.name, "p");
    assert_ne!(binding.declaring_scope, m.root());
    assert_eq!(uses(&m, "l").len(), 1);
    assert!(matches!(
        uses(&m, "f")[0].resolution,
        Resolution::Resolved(_)
    ));
    assert_eq!(uses(&m, "other")[0].resolution, Resolution::Unresolved);
}

#[test]
fn a_local_is_visible_only_after_its_declaration() {
    let m = model(
        "struct s { x: uint; f() is { var a := x; var x: uint = 1; var b := x; var x2 := x2; }; };",
    );
    let x = uses(&m, "x");
    assert_eq!(x.len(), 2);
    let field = m.resolve_declared("s", Namespace::Value, "x");
    assert_eq!(x[0].resolution, field, "use before the local is the field");
    assert_ne!(x[1].resolution, field, "use after the local is the local");
    // A declaration's own initializer does not see the declared name.
    assert_eq!(uses(&m, "x2")[0].resolution, Resolution::Unresolved);
}

#[test]
fn inherited_field_and_method_uses_resolve_through_like() {
    let m = model(
        "struct base { id: uint; h(): uint is { return 1; }; };\n\
         struct d like base { f(): uint is { return id + h(); }; };",
    );
    let id = resolved(m.resolve_declared("base", Namespace::Value, "id"));
    assert_eq!(resolved(uses(&m, "id")[0].resolution.clone()), id);
    let h = resolved(m.resolve_declared("base", Namespace::Method, "h"));
    let call = m
        .references()
        .find(|r| r.name == "h" && r.namespace == Namespace::Method)
        .unwrap();
    assert_eq!(resolved(call.resolution.clone()), h);
}

#[test]
fn loop_and_evaluate_bindings_are_visible_only_inside() {
    let m = model(
        "struct s { l: list of uint; f() is { for each (k) in l { print k; }; print k; \
         var v := evaluate { value = 3 }; print v; }; };",
    );
    let k = uses(&m, "k");
    assert_eq!(k.len(), 2);
    assert!(matches!(k[0].resolution, Resolution::Resolved(_)));
    assert_eq!(k[1].resolution, Resolution::Unresolved);
    // The list is evaluated outside the loop bindings and resolves to the field.
    let list = uses(&m, "l");
    assert_eq!(
        list[0].resolution,
        m.resolve_declared("s", Namespace::Value, "l")
    );
}

#[test]
fn bare_enumerand_uses_fall_back_to_the_enumerand_index() {
    let m = model("type color: [red, green]; struct s { f(): bool is { return red == green; }; };");
    for name in ["red", "green"] {
        let reference = &uses(&m, name)[0];
        assert_eq!(
            kind_of(&m, &reference.resolution),
            Some(BindingKind::Enumerand),
            "{name}"
        );
    }
}

#[test]
fn static_access_resolves_in_the_named_type_only() {
    let m = model(
        "struct base { static n: uint; }; struct d like base { static m: uint; };\n\
         struct u { f() is { print base::n; print d::m; print d::n; }; };",
    );
    let found: Vec<(String, bool)> = m
        .references()
        .filter(|r| r.name.contains("::"))
        .map(|r| {
            (
                r.name.clone(),
                matches!(r.resolution, Resolution::Resolved(_)),
            )
        })
        .collect();
    assert_eq!(
        found,
        vec![
            ("base::n".to_owned(), true),
            ("d::m".to_owned(), true),
            ("d::n".to_owned(), false)
        ]
    );
}

#[test]
fn declaration_kinds_are_recorded_for_type_bindings() {
    let m = model("type t: [a]; struct s {}; unit u {};");
    let kind = |name: &str| match m.resolve_type(name) {
        Resolution::Resolved(id) => m.declaration_kind(id),
        _ => None,
    };
    assert_eq!(kind("t"), Some(e1647::ast::DeclarationKind::Type));
    assert_eq!(kind("s"), Some(e1647::ast::DeclarationKind::Struct));
    assert_eq!(kind("u"), Some(e1647::ast::DeclarationKind::Unit));
}

/// Every fixture builds a model without panicking, and bare-ident uses
/// are recorded broadly enough to be meaningful.
#[test]
fn fixtures_record_expression_uses() {
    let mut files = 0;
    let mut resolved_uses = 0;
    let mut stack = vec![std::path::PathBuf::from("tests/fixtures")];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("e")
                && let Ok(source) = fs::read_to_string(&path)
            {
                let parsed = parse(&source);
                let m = ResolveModel::from_declarations(&parsed.declarations);
                resolved_uses += m
                    .references()
                    .filter(|r| {
                        r.namespace != Namespace::Type
                            && matches!(r.resolution, Resolution::Resolved(_))
                    })
                    .count();
                files += 1;
            }
        }
    }
    assert!(
        files > 50 && resolved_uses > 200,
        "{files} files, {resolved_uses} uses"
    );
}

fn loaded(entry: &str, files: &[(&str, &str)]) -> e1647::imports::Loaded {
    let map: std::collections::BTreeMap<_, _> = files.iter().copied().collect();
    e1647::imports::load(entry, map[entry], |_, candidate| {
        map.get(candidate)
            .map(|text| (candidate.to_owned(), (*text).to_owned()))
    })
}

fn module_index(m: &ResolveModel, file: &str) -> usize {
    (0..m.module_count())
        .find(|&i| m.module_file(i) == Some(file))
        .unwrap_or_else(|| panic!("no module {file}"))
}

#[test]
fn imports_become_module_scopes_with_edges() {
    let l = loaded(
        "main.e",
        &[
            ("main.e", "import a, b; struct m { x: a; y: b; };"),
            ("a.e", "import c; struct a { z: c; };"),
            ("b.e", "import c; struct b { };"),
            ("c.e", "struct c { };"),
        ],
    );
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    let m = ResolveModel::from_loaded(&l);
    assert_eq!(m.module_count(), 4);
    let (main, a, b, c) = (
        module_index(&m, "main.e"),
        module_index(&m, "a.e"),
        module_index(&m, "b.e"),
        module_index(&m, "c.e"),
    );
    assert_eq!(m.module_imports(main), [a, b]);
    assert_eq!(m.module_closure(main), vec![main, a, b, c]);
    assert_eq!(m.module_closure(c), vec![c]);
    // The importing file sees imported types; the library does not see
    // the importer's.
    for name in ["a", "b", "m"] {
        assert!(matches!(
            m.resolve_type_in_module(main, name),
            Resolution::Resolved(_)
        ));
    }
    assert!(matches!(
        m.resolve_type_in_module(a, "c"),
        Resolution::Resolved(_)
    ));
    assert_eq!(m.resolve_type_in_module(a, "m"), Resolution::Unresolved);
    assert_eq!(
        m.resolve_type_in_module(main, "ghost"),
        Resolution::Unresolved
    );
    assert!(m.type_visibility_gaps().is_empty());
    assert!(m.unresolved_type_references().is_empty());
}

#[test]
fn a_file_that_does_not_import_the_declaring_file_has_a_visibility_gap() {
    // `b.e` uses `c`, which only `main.e` imports: the merged program
    // resolves it, the module graph does not.
    let l = loaded(
        "main.e",
        &[
            ("main.e", "import b, c; struct m { };"),
            ("b.e", "struct b { z: c; };"),
            ("c.e", "struct c { };"),
        ],
    );
    let m = ResolveModel::from_loaded(&l);
    assert!(m.unresolved_type_references().is_empty());
    let gaps = m.type_visibility_gaps();
    assert_eq!(gaps.len(), 1);
    assert_eq!(m.module_file(gaps[0].0), Some("b.e"));
    assert_eq!(gaps[0].1.name, "c");
    let b = module_index(&m, "b.e");
    assert_eq!(m.resolve_type_in_module(b, "c"), Resolution::Unresolved);
}

#[test]
fn own_declaration_shadows_an_imported_one_of_the_same_name() {
    let l = loaded(
        "main.e",
        &[
            (
                "main.e",
                "import lib; struct pkt { }; struct user { p: pkt; };",
            ),
            ("lib.e", "struct pkt { };"),
        ],
    );
    let m = ResolveModel::from_loaded(&l);
    // The merged universe sees two `pkt` declarations.
    assert!(matches!(m.resolve_type("pkt"), Resolution::Ambiguous(_)));
    let (main, lib) = (module_index(&m, "main.e"), module_index(&m, "lib.e"));
    let own = resolved(m.resolve_type_in_module(main, "pkt"));
    assert_eq!(m.module_of_type(e1647::resolve::BindingId(own)), Some(main));
    let theirs = resolved(m.resolve_type_in_module(lib, "pkt"));
    assert_eq!(
        m.module_of_type(e1647::resolve::BindingId(theirs)),
        Some(lib)
    );
    assert_ne!(own, theirs);
}

#[test]
fn same_name_in_two_imports_is_ambiguous_in_the_importer() {
    let l = loaded(
        "main.e",
        &[
            ("main.e", "import a, b; struct m { };"),
            ("a.e", "struct t { };"),
            ("b.e", "struct t { };"),
        ],
    );
    let m = ResolveModel::from_loaded(&l);
    let main = module_index(&m, "main.e");
    assert!(matches!(
        m.resolve_type_in_module(main, "t"),
        Resolution::Ambiguous(ids) if ids.len() == 2
    ));
}

#[test]
fn single_file_builds_have_no_modules() {
    let m = model("struct s { };");
    assert_eq!(m.module_count(), 0);
    assert!(m.type_visibility_gaps().is_empty());
}

/// Differential over the import fixtures: the module model sees no gap
/// the checker would have to report, and the merged unresolved set is
/// unchanged by routing through `from_loaded`.
#[test]
fn import_fixtures_agree_with_the_merged_universe() {
    let dir = std::path::Path::new("tests/fixtures/wasm-api/bundle");
    let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
    let main = read("main.e");
    let l = e1647::imports::load("main.e", &main, |_, candidate| {
        fs::read_to_string(dir.join(candidate))
            .ok()
            .map(|text| (candidate.to_owned(), text))
    });
    assert!(l.modules.len() >= 2, "{:?}", l.files);
    let modular = ResolveModel::from_loaded(&l);
    let merged = ResolveModel::from_declarations(&l.declarations);
    assert_eq!(modular.declared_type_names(), merged.declared_type_names());
    assert_eq!(
        modular.unresolved_type_references().len(),
        merged.unresolved_type_references().len()
    );
    assert!(modular.type_visibility_gaps().is_empty());
}

/// The set `check.rs` used for bare enumerand names before the resolver
/// owned it: enumerals of `type` declarations plus inline enumerals of
/// fields (including those in `when` blocks).
fn legacy_enumerals(declarations: &[e1647::ast::Declaration]) -> BTreeSet<String> {
    use e1647::ast::{DeclarationKind, Member, TypeExpr};
    fn fields(members: &[Member], out: &mut BTreeSet<String>) {
        for member in members {
            match member {
                Member::Field(field) => {
                    if let TypeExpr::InlineEnum { names, .. } = &field.ty {
                        out.extend(names.iter().cloned());
                    }
                }
                Member::When(when) => fields(&when.members, out),
                _ => {}
            }
        }
    }
    let mut out = BTreeSet::new();
    for declaration in declarations {
        if declaration.kind == DeclarationKind::Type {
            for member in &declaration.members {
                if let Member::Enumeral(enumeral) = member {
                    out.insert(enumeral.name.clone());
                }
            }
        }
        fields(&declaration.members, &mut out);
    }
    out
}

fn for_each_fixture_source(mut f: impl FnMut(&std::path::Path, &str)) {
    let mut stack = vec![
        std::path::PathBuf::from("tests/fixtures"),
        std::path::PathBuf::from("examples"),
    ];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("e")
                && let Ok(source) = fs::read_to_string(&path)
            {
                f(&path, &source);
            }
        }
    }
}

#[test]
fn resolver_enumerand_names_match_the_checker_enumeral_set() {
    let mut files = 0;
    for_each_fixture_source(|path, source| {
        let parsed = parse(source);
        let m = ResolveModel::from_declarations(&parsed.declarations);
        let legacy = legacy_enumerals(&parsed.declarations);
        let resolver: BTreeSet<String> =
            m.enumerand_names().into_iter().map(str::to_owned).collect();
        assert_eq!(resolver, legacy, "{}", path.display());
        files += 1;
    });
    assert!(files > 100, "{files}");
}

/// Differential: the composed-type enumeral lookups in `typing.rs` used a
/// local table (last declaring type wins, ambiguous when two types
/// declare a name). The resolver-backed view must agree on every name, on
/// ambiguity, and on which types count as enumeral types.
#[test]
fn composed_enumeral_lookups_match_the_former_typing_table() {
    use e1647::ast::DeclarationKind;
    use std::collections::BTreeMap;
    let mut files = 0;
    let mut names_checked = 0;
    for_each_fixture_source(|path, source| {
        let parsed = parse(source);
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let mut table: BTreeMap<String, String> = BTreeMap::new();
        let mut ambiguous: BTreeSet<String> = BTreeSet::new();
        for t in &elaborated.types {
            if t.kind == DeclarationKind::Type {
                for enumeral in &t.enumerals {
                    if let Some(previous) = table.insert(enumeral.name.clone(), t.name.clone())
                        && previous != t.name
                    {
                        ambiguous.insert(enumeral.name.clone());
                    }
                }
            }
        }
        let m = ResolveModel::from_composed_types(&elaborated.types);
        for (name, ty) in &table {
            assert_eq!(
                m.enumerand_type_name(name),
                (!ambiguous.contains(name)).then_some(ty.as_str()),
                "{}: {name}",
                path.display()
            );
            assert_eq!(
                m.is_enumerand_ambiguous(name),
                ambiguous.contains(name),
                "{}: {name}",
                path.display()
            );
            names_checked += 1;
        }
        assert_eq!(
            m.composed_enumerand_names().count(),
            table.len(),
            "{}",
            path.display()
        );
        for t in &elaborated.types {
            // Not `table.values()`: a type loses its entry when a later one
            // declares the same names (two sequences both declare MAIN).
            assert_eq!(
                m.is_enumeral_type(&t.name),
                t.kind == DeclarationKind::Type && !t.enumerals.is_empty(),
                "{}: {}",
                path.display(),
                t.name
            );
        }
        assert_eq!(m.enumerand_type_name("not_an_enumeral"), None);
        files += 1;
    });
    assert!(
        files > 100 && names_checked > 50,
        "{files} files {names_checked} names"
    );
}

#[test]
fn enumerands_declared_by_two_types_bind_by_the_expected_type() {
    let parsed = parse("type a: [x, y]; type b: [y, z];");
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    let m = ResolveModel::from_composed_types(&elaborated.types);
    assert!(m.is_enumerand_ambiguous("y"));
    assert!(!m.is_enumerand_ambiguous("x"));
    assert_eq!(m.enumerand_type_name("y"), None);
    assert_eq!(m.bind_enumerand("y", Some("b")), Some("b"));
    assert_eq!(m.bind_enumerand("y", Some("a")), Some("a"));
    assert_eq!(m.bind_enumerand("y", None), Some("a"));
    assert_eq!(m.enumerand_type_name("x"), Some("a"));
    assert!(m.is_enumeral_type("a") && m.is_enumeral_type("b"));
}

// ---- Slice 4: elaboration queries resolve through the binding model ----

use e1647::ast::{Declaration, DeclarationKind, Member, TypeExpr};

/// Every parseable `.e` file under the fixture and example trees.
fn fixture_programs() -> Vec<(std::path::PathBuf, Vec<Declaration>)> {
    fixture_programs_with(false)
}

/// As [`fixture_programs`]; `invalid` also keeps files whose parse or
/// check reported diagnostics (the negative fixtures).
fn fixture_programs_with(invalid: bool) -> Vec<(std::path::PathBuf, Vec<Declaration>)> {
    let mut out = Vec::new();
    let mut stack = vec![
        std::path::PathBuf::from("tests/fixtures"),
        std::path::PathBuf::from("examples"),
    ];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("e") {
                continue;
            }
            let Ok(source) = fs::read_to_string(&path) else {
                continue;
            };
            let parsed = parse(&source);
            if invalid || parsed.diagnostics.is_empty() {
                out.push((path, parsed.declarations));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The elaborator's former declaration scans, kept as the oracle.
fn scan_underlying<'d>(name: &str, declarations: &'d [Declaration]) -> Option<&'d TypeExpr> {
    declarations
        .iter()
        .find(|d| d.kind == DeclarationKind::Type && d.name == name)
        .and_then(|d| d.underlying.as_ref())
}

fn scan_enumerated(name: &str, declarations: &[Declaration]) -> bool {
    declarations.iter().any(|d| {
        d.kind == DeclarationKind::Type
            && d.name == name
            && d.members.iter().any(|m| matches!(m, Member::Enumeral(_)))
    })
}

fn scan_kind(name: &str, is_struct: bool, declarations: &[Declaration]) -> bool {
    declarations.iter().any(|d| {
        d.name == name
            && if is_struct {
                matches!(d.kind, DeclarationKind::Struct | DeclarationKind::Unit)
            } else {
                d.kind == DeclarationKind::Unit
            }
    })
}

#[test]
fn declaration_category_queries_match_the_former_scans() {
    let programs = fixture_programs();
    assert!(programs.len() > 50, "only {} programs", programs.len());
    let mut names_checked = 0;
    for (path, declarations) in &programs {
        let model = ResolveModel::from_declarations(declarations);
        let mut names: BTreeSet<&str> = declarations.iter().map(|d| d.name.as_str()).collect();
        names.insert("no_such_type_anywhere");
        for name in names {
            assert_eq!(
                model.type_underlying(name),
                scan_underlying(name, declarations),
                "{}: underlying of {name}",
                path.display()
            );
            assert_eq!(
                model.type_is_enumerated(name),
                scan_enumerated(name, declarations),
                "{}: enumerated {name}",
                path.display()
            );
            for is_struct in [true, false] {
                assert_eq!(
                    model.type_declared_as(name, |kind| if is_struct {
                        matches!(kind, DeclarationKind::Struct | DeclarationKind::Unit)
                    } else {
                        kind == DeclarationKind::Unit
                    }),
                    scan_kind(name, is_struct, declarations),
                    "{}: kind of {name} (struct={is_struct})",
                    path.display()
                );
            }
            names_checked += 1;
        }
    }
    assert!(names_checked > 100, "only {names_checked} names compared");
}

#[test]
fn composed_member_and_enumerand_queries_match_the_former_scans() {
    let mut fields_checked = 0;
    let mut enumerands_checked = 0;
    for (path, declarations) in fixture_programs() {
        let elaborated = e1647::elab::elaborate(&declarations);
        let types = &elaborated.types;
        let mut fields = ResolveModel::new();
        fields.note_composed_types(types);
        let enums = ResolveModel::from_composed_types(types);
        // What elaboration reads before the composed layer is adopted.
        let declared = ResolveModel::from_declarations(&declarations);
        let type_names: BTreeSet<&str> = types.iter().map(|t| t.name.as_str()).collect();
        let mut words: BTreeSet<&str> = types
            .iter()
            .flat_map(|t| t.enumerals.iter().map(|e| e.name.as_str()))
            .collect();
        words.insert("no_such_enumerand");
        let mut field_names: BTreeSet<&str> = types
            .iter()
            .flat_map(|t| t.fields.iter().map(|f| f.name.as_str()))
            .collect();
        field_names.insert("no_such_field");
        for word in &words {
            let oracle: Vec<&str> = types
                .iter()
                .filter(|t| {
                    t.kind == DeclarationKind::Type && t.enumerals.iter().any(|e| e.name == *word)
                })
                .map(|t| t.name.as_str())
                .collect();
            assert_eq!(
                enums.composed_enumerand_owners(word).collect::<Vec<_>>(),
                oracle,
                "{}: owners of {word}",
                path.display()
            );
        }
        for name in type_names {
            for field in &field_names {
                let oracle = types
                    .iter()
                    .find(|t| t.name == name)
                    .and_then(|t| t.fields.iter().find(|f| f.name == *field))
                    .map(|f| &f.ty);
                assert_eq!(
                    fields.composed_field_type(name, field),
                    oracle,
                    "{}: {name}.{field}",
                    path.display()
                );
                fields_checked += 1;
            }
            for word in &words {
                let oracle = types.iter().any(|t| {
                    t.name == name
                        && t.kind == DeclarationKind::Type
                        && t.enumerals.iter().any(|e| e.name == *word)
                });
                assert_eq!(
                    elaborated.names.type_has_enumerand(name, word),
                    oracle,
                    "{}: {name}::{word}",
                    path.display()
                );
                if declared.resolve_type(name) != Resolution::Unresolved {
                    assert_eq!(
                        declared.type_has_enumerand(name, word),
                        oracle,
                        "{}: declared {name}::{word}",
                        path.display()
                    );
                }
                // The runtime's enumerand numbering (slice 5).
                let first_position = types
                    .iter()
                    .find(|t| t.name == name && t.kind == DeclarationKind::Type)
                    .and_then(|t| t.enumerals.iter().position(|e| e.name == *word));
                assert_eq!(
                    enums.enumerand_ordinal(name, word),
                    first_position,
                    "{}: ordinal of {name}::{word}",
                    path.display()
                );
                enumerands_checked += 1;
            }
        }
    }
    assert!(
        fields_checked > 500,
        "only {fields_checked} fields compared"
    );
    assert!(
        enumerands_checked > 100,
        "only {enumerands_checked} enumerands compared"
    );
}

// ---- Reference sites beyond statements and field types ----

fn type_refs<'a>(m: &'a ResolveModel, name: &str) -> Vec<&'a e1647::resolve::Reference> {
    m.references()
        .filter(|r| r.namespace == Namespace::Type && r.name == name)
        .collect()
}

#[test]
fn keep_constraints_record_value_uses_but_bind_constraints_do_not() {
    let m = model("struct s { a: uint; b: uint; keep a == b + missing; keep bind(a, b); };");
    assert_eq!(uses(&m, "a").len(), 1);
    assert_eq!(uses(&m, "b").len(), 1);
    assert!(matches!(
        uses(&m, "a")[0].resolution,
        Resolution::Resolved(_)
    ));
    assert_eq!(uses(&m, "missing").len(), 1);
    assert_eq!(uses(&m, "missing")[0].resolution, Resolution::Unresolved);
}

#[test]
fn coverage_groups_record_event_item_type_and_sampled_expression_uses() {
    let m = model(
        "type mode_t: [fast, slow]; unit u { sample_e: event; v: uint; \
         cover sample_e is { item x: mode_t = v; item y: nowhere_t = v; }; };",
    );
    assert!(matches!(
        uses(&m, "sample_e")[0].resolution,
        Resolution::Resolved(_)
    ));
    assert_eq!(uses(&m, "v").len(), 2);
    assert!(
        uses(&m, "v")
            .iter()
            .all(|r| matches!(r.resolution, Resolution::Resolved(_)))
    );
    assert!(matches!(
        type_refs(&m, "mode_t")[0].resolution,
        Resolution::Resolved(_)
    ));
    assert_eq!(
        type_refs(&m, "nowhere_t")[0].resolution,
        Resolution::Unresolved
    );
}

#[test]
fn expect_rules_record_operand_and_else_body_uses() {
    let m = model(
        "unit u { ready: bool; ev: event; \
         expect @ev => {true(ready); true(absent)} else { dut_error(ready); }; };",
    );
    assert!(uses(&m, "ready").len() >= 2);
    assert!(
        uses(&m, "ready")
            .iter()
            .all(|r| matches!(r.resolution, Resolution::Resolved(_)))
    );
    assert_eq!(uses(&m, "absent")[0].resolution, Resolution::Unresolved);
}

#[test]
fn typeof_arguments_are_value_uses_in_the_declaring_scope() {
    let m = model("struct s { head: uint; g(): uint is { var t: typeof(head); return 0; }; };");
    let first = uses(&m, "head");
    assert_eq!(first.len(), 1);
    assert!(matches!(first[0].resolution, Resolution::Resolved(_)));
}

#[test]
fn numeric_type_and_type_declarations_reference_their_base() {
    let m = model(
        "struct impl_s { v: uint; }; numeric_type nt: impl_s; numeric_type bad: nope_s; type alias: impl_s;",
    );
    let impl_refs = type_refs(&m, "impl_s");
    assert_eq!(impl_refs.len(), 2);
    assert!(
        impl_refs
            .iter()
            .all(|r| matches!(r.resolution, Resolution::Resolved(_)))
    );
    assert_eq!(
        type_refs(&m, "nope_s")[0].resolution,
        Resolution::Unresolved
    );
}

// ---- Resolver-owned unknown-type diagnostics ----

fn unknown_type_messages(
    diagnostics: &[e1647::diagnostic::Diagnostic],
) -> BTreeSet<(usize, usize, String)> {
    diagnostics
        .iter()
        .filter(|d| d.code == "E0203")
        .filter(|d| {
            (d.message.starts_with("unknown type '") && !d.message.ends_with("in like clause"))
                || d.message.starts_with("unknown template '")
        })
        .map(|d| (d.start.byte, d.end.byte, d.message.clone()))
        .collect()
}

/// Differential: the resolver's unknown-type and unknown-template
/// diagnostics equal the checker's (which still emits them at its own call
/// sites) in span and message over every fixture, including the negative
/// ones. The checker has not adopted them yet because it emits in
/// walk order and a span-keyed lookup is unsound across merged imports.
#[test]
fn resolver_unknown_type_diagnostics_are_the_checker_unknown_type_errors() {
    let mut with_errors = 0;
    for (path, declarations) in fixture_programs_with(true) {
        let model = ResolveModel::from_declarations(&declarations);
        let resolver: BTreeSet<_> = unknown_type_messages(&model.unknown_type_diagnostics());
        let checker = unknown_type_messages(&check_declarations(&declarations));
        assert_eq!(resolver, checker, "{}", path.display());
        if !checker.is_empty() {
            with_errors += 1;
        }
    }
    assert!(
        with_errors >= 3,
        "only {with_errors} fixtures had unknown types"
    );
}

#[test]
fn duplicate_type_diagnostics_are_the_checker_e0201_set() {
    let m = model(
        "struct a {}; struct a {}; struct b {}; extend b { x: uint; }; extend b { y: uint; };",
    );
    let diagnostics = m.duplicate_type_diagnostics();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "E0201");
    assert_eq!(diagnostics[0].message, "duplicate declaration 'a'");
    let mut flagged = 0;
    for (path, declarations) in fixture_programs_with(true) {
        let model = ResolveModel::from_declarations(&declarations);
        let from_checker: Vec<_> = check_declarations(&declarations)
            .into_iter()
            .filter(|d| d.code == "E0201")
            .collect();
        assert_eq!(
            model.duplicate_type_diagnostics(),
            from_checker,
            "{}",
            path.display()
        );
        flagged += from_checker.len();
    }
    assert!(flagged >= 1, "no fixture exercised E0201");
}

/// The runtime view of composed types (TS-01 slice 5): type, field,
/// method and event lookups answer exactly what the former linear scans
/// over the elaborated lists answered, on every fixture and example,
/// including for names that are not declared.
#[test]
fn composed_type_and_member_lookups_match_the_former_scans() {
    use e1647::resolve::Namespace;
    let mut types_checked = 0;
    let mut members_checked = 0;
    for_each_fixture_source(|path, source| {
        let parsed = parse(source);
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let types = &elaborated.types;
        let m = ResolveModel::from_composed_types(types);
        for ty in types {
            assert_eq!(
                m.composed_type_index(&ty.name),
                types.iter().position(|t| t.name == ty.name),
                "{}: {}",
                path.display(),
                ty.name
            );
            types_checked += 1;
            let first = types.iter().find(|t| t.name == ty.name).unwrap();
            let probes: Vec<&str> = first
                .fields
                .iter()
                .map(|f| f.name.as_str())
                .chain(first.methods.iter().map(|f| f.name.as_str()))
                .chain(first.events.iter().map(|f| f.name.as_str()))
                .chain(["no_such_member"])
                .collect();
            for probe in probes {
                assert_eq!(
                    m.composed_member_index(&ty.name, Namespace::Value, probe),
                    first.fields.iter().position(|f| f.name == probe),
                    "{}: {}.{probe} field",
                    path.display(),
                    ty.name
                );
                assert_eq!(
                    m.composed_member_index(&ty.name, Namespace::Method, probe),
                    first.methods.iter().position(|f| f.name == probe),
                    "{}: {}.{probe} method",
                    path.display(),
                    ty.name
                );
                assert_eq!(
                    m.composed_member_index(&ty.name, Namespace::Event, probe),
                    first.events.iter().position(|f| f.name == probe),
                    "{}: {}.{probe} event",
                    path.display(),
                    ty.name
                );
                members_checked += 1;
            }
            for port in &ty.ports {
                assert_eq!(
                    m.composed_port_index(&ty.name, &port.name),
                    first.ports.iter().position(|p| p.name == port.name),
                    "{}: {}.{} port",
                    path.display(),
                    ty.name,
                    port.name
                );
            }
        }
        assert_eq!(m.composed_type_index("no_such_type"), None);
        assert_eq!(
            m.composed_member_index("no_such_type", Namespace::Value, "x"),
            None
        );
    });
    assert!(
        types_checked > 100 && members_checked > 200,
        "{types_checked} types {members_checked} members"
    );
}

#[test]
fn composed_model_numbers_enumerands_like_the_enumeral_model() {
    let parsed = parse("type color: [red, green, blue]; struct s { c: color; };");
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    let m = ResolveModel::from_composed_types(&elaborated.types);
    assert_eq!(m.enumerand_ordinal("color", "green"), Some(1));
    assert_eq!(m.enumerand_ordinal("s", "green"), None);
    assert_eq!(m.composed_type_index("s"), Some(1));
}

/// The static registries in the composed model (TS-01 slice 5): positions
/// match the former scans and statics stay apart from instance members.
#[test]
fn composed_static_lookups_match_the_former_scans() {
    use e1647::resolve::Namespace;
    let mut checked = 0;
    for_each_fixture_source(|path, source| {
        let parsed = parse(source);
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let mut m = ResolveModel::from_composed_types(&elaborated.types);
        m.declare_composed_statics(
            &elaborated.static_fields,
            &elaborated.static_methods,
            &elaborated.static_events,
        );
        // Every static owner is covered, composed type or not.
        for owner in elaborated
            .static_fields
            .keys()
            .chain(elaborated.static_methods.keys())
        {
            let fields = elaborated.static_fields.get(owner);
            for (position, field) in fields.into_iter().flatten().enumerate() {
                let first = fields
                    .into_iter()
                    .flatten()
                    .position(|f| f.name == field.name);
                assert_eq!(
                    m.composed_static_index(owner, Namespace::Value, &field.name),
                    first,
                    "{}: {owner} static {position}",
                    path.display()
                );
            }
        }
        for (owner, events) in &elaborated.static_events {
            for event in events {
                assert_eq!(
                    m.composed_static_index(owner, Namespace::Event, &event.name),
                    events.iter().position(|e| e.name == event.name),
                    "{}: {owner} static event",
                    path.display()
                );
            }
        }
        for ty in &elaborated.types {
            let fields = elaborated.static_fields.get(&ty.name);
            let methods = elaborated.static_methods.get(&ty.name);
            let probes: Vec<&str> = fields
                .into_iter()
                .flatten()
                .map(|f| f.name.as_str())
                .chain(methods.into_iter().flatten().map(|f| f.name.as_str()))
                .chain(ty.fields.iter().map(|f| f.name.as_str()))
                .chain(["no_such_member"])
                .collect();
            for probe in probes {
                assert_eq!(
                    m.composed_static_index(&ty.name, Namespace::Value, probe),
                    fields.and_then(|list| list.iter().position(|f| f.name == probe)),
                    "{}: {}.{probe} static field",
                    path.display(),
                    ty.name
                );
                assert_eq!(
                    m.composed_static_index(&ty.name, Namespace::Method, probe),
                    methods.and_then(|list| list.iter().position(|f| f.name == probe)),
                    "{}: {}.{probe} static method",
                    path.display(),
                    ty.name
                );
                assert_eq!(
                    m.composed_member_index(&ty.name, Namespace::Value, probe),
                    ty.fields.iter().position(|f| f.name == probe),
                    "{}: {}.{probe} instance field",
                    path.display(),
                    ty.name
                );
                checked += 1;
            }
        }
    });
    assert!(checked > 200, "{checked}");
}

/// The interpreter answers "the type named N of kind K" as "the type named
/// N, if it is of kind K". That equals the former scan when composed type
/// names are unique, which holds for every source without `E0201`.
#[test]
fn composed_type_names_are_unique_without_e0201() {
    let mut checked = 0;
    for_each_fixture_source(|path, source| {
        let parsed = parse(source);
        let model = ResolveModel::from_declarations(&parsed.declarations);
        if !model.duplicate_type_diagnostics().is_empty() {
            return;
        }
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let mut seen = std::collections::BTreeSet::new();
        for ty in &elaborated.types {
            assert!(seen.insert(&ty.name), "{}: {}", path.display(), ty.name);
            checked += 1;
        }
    });
    assert!(checked > 100, "{checked}");
}

/// Uses inside `when` views resolve in the view's scope, and temporal event
/// paths are recorded as uses.
#[test]
fn when_view_and_event_path_uses_are_recorded() {
    let m = model(
        "struct s { kind: [a, b]; event tick; when a s { x: uint; keep x > 1; \
         event seen is @tick; expect @seen => {@tick} @tick; }; \
         run() is also { wait @tick; }; };",
    );
    let resolved_uses = |name: &str| {
        uses(&m, name)
            .iter()
            .filter(|r| matches!(r.resolution, Resolution::Resolved(_)))
            .count()
    };
    assert_eq!(resolved_uses("x"), 1, "constraint inside the view");
    assert_eq!(resolved_uses("seen"), 1, "view event in a view expect");
    assert!(resolved_uses("tick") >= 4, "{}", resolved_uses("tick"));
    let m = model(
        "struct s { static event done; expect {@s::done; @s::done} => cycle @s::done; \
         event f is @missing; };",
    );
    assert!(matches!(
        uses(&m, "s::done")[0].resolution,
        Resolution::Resolved(_)
    ));
    assert_eq!(uses(&m, "missing")[0].resolution, Resolution::Unresolved);
}

/// One model per program (TS-01): elaboration returns the model it was
/// handed, declaration ids unchanged, and every composed member (inherited,
/// `when`-view and template-instance copies included) carries the id of the
/// declaration it came from.
#[test]
fn composed_members_keep_their_declaration_binding_ids() {
    use e1647::resolve::{BindingId, Namespace};
    let mut adopted = 0;
    let mut synthesized = Vec::new();
    for (path, declarations) in fixture_programs() {
        let model = ResolveModel::from_declarations(&declarations);
        let declared: Vec<_> = model.bindings().cloned().collect();
        let elaborated = e1647::elab::elaborate_with(&declarations, model);
        let shared = &elaborated.names;
        assert!(
            declared.iter().zip(shared.bindings()).all(|(a, b)| a == b),
            "{}: elaboration changed a declaration binding",
            path.display()
        );
        for ty in &elaborated.types {
            let members = ty
                .fields
                .iter()
                .map(|f| (Namespace::Value, &f.name, f.name_span))
                .chain(
                    ty.methods
                        .iter()
                        .map(|m| (Namespace::Method, &m.name, m.name_span)),
                )
                .chain(
                    ty.events
                        .iter()
                        .map(|e| (Namespace::Event, &e.name, e.name_span)),
                );
            for (namespace, name, span) in members {
                let id: BindingId = shared
                    .composed_member_binding(&ty.name, namespace, name)
                    .unwrap_or_else(|| panic!("{}: {}.{name}", path.display(), ty.name));
                let binding = shared.binding(id).unwrap();
                assert_eq!(&binding.name, name);
                // A member declared in source keeps that declaration's id.
                if declared.iter().any(|b| b.name == *name && b.span == span) {
                    if (id.0 as usize) < declared.len() {
                        adopted += 1;
                    } else {
                        synthesized.push(format!("{}: {}.{name}", path.display(), ty.name));
                    }
                }
            }
        }
    }
    assert!(synthesized.is_empty(), "lost identity: {synthesized:#?}");
    assert!(adopted > 500, "only {adopted} members compared");
}

#[test]
fn inherited_when_and_template_members_share_one_binding() {
    use e1647::resolve::Namespace;
    let parsed = parse(
        "struct base { kind: [a, b]; x: int; f() is { }; event e; };\n\
         struct derived like base { };\n\
         extend base { when a'kind base { y: int; }; };\n\
         template struct box of (<t'type>) { item: <t'type>; };\n\
         struct user { a: box of (int); b: box of (bool); };",
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    let names = &elaborated.names;
    for (namespace, member) in [
        (Namespace::Value, "x"),
        (Namespace::Method, "f"),
        (Namespace::Event, "e"),
    ] {
        let base = names.composed_member_binding("base", namespace, member);
        assert!(base.is_some(), "{member}");
        assert_eq!(
            names.composed_member_binding("derived", namespace, member),
            base,
            "{member}"
        );
    }
    let items: Vec<_> = elaborated
        .types
        .iter()
        .filter(|ty| ty.name != "user" && ty.fields.iter().any(|f| f.name == "item"))
        .map(|ty| names.composed_member_binding(&ty.name, Namespace::Value, "item"))
        .collect();
    assert!(items.len() >= 2, "{items:?}");
    assert!(items.windows(2).all(|pair| pair[0] == pair[1]), "{items:?}");
}

/// Template declarations by name (TS-01): the model's index names the
/// declaration the former scan found.
#[test]
fn template_declaration_lookups_match_the_former_scan() {
    let mut checked = 0;
    for_each_fixture_source(|path, source| {
        let parsed = parse(source);
        let declarations = &parsed.declarations;
        let model = ResolveModel::from_declarations(declarations);
        for declaration in declarations {
            let former = declarations.iter().find(|candidate| {
                candidate.name == declaration.name
                    && !candidate.template_params.is_empty()
                    && candidate.template_extend.is_none()
            });
            let found = model.template_declaration(declarations, &declaration.name);
            assert_eq!(
                found.map(|d| d.name_span),
                former.map(|d| d.name_span),
                "{}: {}",
                path.display(),
                declaration.name
            );
            checked += usize::from(former.is_some());
        }
    });
    assert!(checked > 10, "{checked}");
}

/// Inline field enumerals (TS-01): the model names the field the former
/// scan over the composed types found.
#[test]
fn inline_enumerand_lookups_match_the_former_scan() {
    let mut checked = 0;
    for_each_fixture_source(|path, source| {
        let parsed = parse(source);
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let types = &elaborated.types;
        let inline = |ty: usize, field: usize| match &types[ty].fields[field].ty {
            e1647::ast::TypeExpr::InlineEnum { names, .. } => Some(names),
            _ => None,
        };
        let positions: Vec<(usize, usize)> = (0..types.len())
            .flat_map(|ty| (0..types[ty].fields.len()).map(move |field| (ty, field)))
            .collect();
        for &(ty, field) in &positions {
            for name in inline(ty, field).into_iter().flatten() {
                let former = positions
                    .iter()
                    .find(|&&(t, f)| inline(t, f).is_some_and(|names| names.contains(name)))
                    .copied();
                assert_eq!(
                    elaborated.names.inline_enumerand_field(name),
                    former,
                    "{}: {name}",
                    path.display()
                );
                checked += 1;
            }
        }
    });
    assert!(checked > 0);
}

#[test]
fn parse_hands_its_model_to_elaboration() {
    let parsed = e1647::parser::parse(
        "<'\nstruct base_s { f: int; };\nstruct derived_s like base_s { g: int; };\n'>",
    );
    assert!(parsed.diagnostics.is_empty());
    assert!(parsed.names.is_some());
    let elaborated = parsed.elaborate();
    assert_eq!(elaborated.names.pending_type_index("derived_s"), Some(1));
    assert_eq!(
        elaborated.names.pending_field_index("derived_s", "g"),
        Some(1)
    );
}

#[test]
fn annotation_module_scope_is_read_from_the_model() {
    let files = [
        ("lib.e", "<'\nannotation @note { text: string; };\n'>"),
        (
            "main.e",
            "<'\nimport lib;\n@note(text = \"ok\")\nstruct s { f: int; };\n'>",
        ),
    ];
    let load = |entry: &str, source: &str| {
        e1647::imports::load(entry, source, |_, candidate| {
            files
                .iter()
                .find(|(file, _)| *file == candidate)
                .map(|(file, text)| ((*file).to_owned(), (*text).to_owned()))
        })
    };
    let check = |loaded: &e1647::imports::Loaded| {
        let names = ResolveModel::from_loaded(loaded);
        e1647::check::check_declarations_with(&loaded.declarations, &names)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>()
    };
    let loaded = load("main.e", files[1].1);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    assert!(check(&loaded).is_empty());
    // Declared and used in one module.
    let loaded = load(
        "own.e",
        "<'\nannotation @note { text: string; };\n@note(text = \"no\")\nstruct s { f: int; };\n'>",
    );
    assert_eq!(check(&loaded), ["E0321"]);
}
