use e1647::ast::DeclarationKind;
use e1647::elab::{Elaborated, ElaboratedType, elaborate};
use e1647::parser::parse;

fn elaborated(source: &str) -> Elaborated {
    let parsed = parse(source);
    assert!(
        parsed.diagnostics.is_empty(),
        "parse diagnostics: {:?}",
        parsed
            .diagnostics
            .iter()
            .map(|d| d.render())
            .collect::<Vec<_>>()
    );
    let result = elaborate(&parsed.declarations);
    assert!(
        result.diagnostics.is_empty(),
        "elaboration diagnostics: {:?}",
        result
            .diagnostics
            .iter()
            .map(|d| d.render())
            .collect::<Vec<_>>()
    );
    result
}

fn field_names(elaborated_type: &ElaboratedType) -> Vec<&str> {
    elaborated_type
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect()
}

fn find<'a>(result: &'a Elaborated, name: &str) -> &'a ElaboratedType {
    result
        .types
        .iter()
        .find(|ty| ty.name == name)
        .unwrap_or_else(|| panic!("type '{name}' not elaborated"))
}

#[test]
fn like_chain_composes_base_members_first() {
    let result = elaborated(
        "struct packet { addr: uint; };\n\
         struct frame like packet { crc: uint; };\n\
         struct ack_frame like frame { tag: uint; };\n",
    );
    let ack = find(&result, "ack_frame");
    assert_eq!(field_names(ack), vec!["addr", "crc", "tag"]);
    assert_eq!(ack.base.as_deref(), Some("frame"));
    let frame = find(&result, "frame");
    assert_eq!(field_names(frame), vec!["addr", "crc"]);
}

#[test]
fn extends_append_in_source_order_after_like_members() {
    let result = elaborated(
        "struct packet { addr: uint; };\n\
         extend packet { keep addr < 10; };\n\
         struct frame like packet { crc: uint; };\n\
         extend frame { len: uint; };\n",
    );
    let packet = find(&result, "packet");
    assert_eq!(field_names(packet), vec!["addr"]);
    assert_eq!(packet.constraints.len(), 1);
    let frame = find(&result, "frame");
    assert_eq!(field_names(frame), vec!["addr", "crc", "len"]);
    // The like chain also carries packet's composed constraints.
    assert_eq!(frame.constraints.len(), 1);
}

#[test]
fn extends_before_their_target_compose_the_same() {
    // e is order-independent: the extend may precede its target.
    let forward = elaborated("extend packet { extra: uint; };\nstruct packet { addr: uint; };\n");
    let backward = elaborated("struct packet { addr: uint; };\nextend packet { extra: uint; };\n");
    assert_eq!(field_names(find(&forward, "packet")), vec!["addr", "extra"]);
    assert_eq!(
        field_names(find(&backward, "packet")),
        field_names(find(&forward, "packet"))
    );
}

#[test]
fn when_members_are_carried_ancestor_first() {
    let result = elaborated(
        "type mode_e: [IDLE, BUSY];\n\
         struct base_s { mode: mode_e; when BUSY'kind base_s { fill: uint; } };\n\
         struct derived like base_s { tag: uint; };\n",
    );
    let base = find(&result, "base_s");
    assert_eq!(base.whens.len(), 1);
    assert_eq!(base.whens[0].modifiers[0].value, "BUSY");
    let derived = find(&result, "derived");
    assert_eq!(derived.whens.len(), 1, "the base's when is inherited");
}

#[test]
fn like_cycle_is_reported_once_per_type() {
    let parsed = parse("struct a like b { x: uint; };\nstruct b like a { y: uint; };\n");
    assert!(parsed.diagnostics.is_empty());
    let result = elaborate(&parsed.declarations);
    let codes: Vec<&str> = result.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(codes, vec!["E0301", "E0301"]);
}

#[test]
fn duplicate_field_across_extend_blocks_is_reported_once() {
    let parsed = parse("struct s { a: uint; };\nextend s { b: uint; };\nextend s { b: uint; };\n");
    assert!(parsed.diagnostics.is_empty());
    let result = elaborate(&parsed.declarations);
    let rendered: Vec<String> = result.diagnostics.iter().map(|d| d.render()).collect();
    assert_eq!(
        rendered,
        vec!["3:12: error[E0302]: duplicate field 'b' in elaborated type 's'"]
    );
}

#[test]
fn duplicate_field_across_like_chain_is_reported() {
    let parsed = parse("struct base_s { x: uint; };\nstruct derived like base_s { x: uint; };\n");
    assert!(parsed.diagnostics.is_empty());
    let result = elaborate(&parsed.declarations);
    let rendered: Vec<String> = result.diagnostics.iter().map(|d| d.render()).collect();
    assert_eq!(
        rendered,
        vec!["2:30: error[E0302]: duplicate field 'x' in elaborated type 'derived'"]
    );
}

#[test]
fn method_redefinition_requires_modifier() {
    let parsed = parse("struct s { run() is { }; };\nextend s { run() is { }; };\n");
    assert!(parsed.diagnostics.is_empty());
    let result = elaborate(&parsed.declarations);
    let rendered: Vec<String> = result.diagnostics.iter().map(|d| d.render()).collect();
    assert_eq!(
        rendered,
        vec![
            "2:12: error[E0303]: method 'run' is redefined in elaborated type 's' without 'is also', 'is first' or 'is only'"
        ]
    );
    // `is also` is the legal extension form.
    let clean = elaborated("struct s { run() is { }; };\nextend s { run() is also { }; };\n");
    assert_eq!(find(&clean, "s").methods.len(), 2);
}

#[test]
fn type_declarations_pass_through_enumerals() {
    let result = elaborated("type color_e: [RED, GREEN = 2];\n");
    // The clause 31 numeric builtins (T7.2) synthesize after the
    // declared types; the declared `type` keeps its enumerals.
    let color = result
        .types
        .iter()
        .find(|declared| declared.name == "color_e" && declared.kind == DeclarationKind::Type)
        .expect("the declared type is elaborated");
    assert_eq!(color.enumerals.len(), 2);
    assert_eq!(color.enumerals[1].name, "GREEN");
    assert!(color.enumerals[1].value.is_some());
    assert!(color.fields.is_empty());
}

#[test]
fn builtin_numeric_interfaces_and_format_kind_are_synthesized() {
    // T7.2 (clause 31): the predefined numeric interfaces and the
    // `numeric_format_kind` enumerand type exist without a
    // declaration; `numeric_i` composes like `base_numeric_i` and adds
    // its operator signatures.
    let result = elaborated("");
    let base = find(&result, "base_numeric_i");
    assert_eq!(base.kind, DeclarationKind::Interface);
    assert!(base.methods.iter().any(|m| m.name == "set_initial_value"));
    assert!(base.methods.iter().any(|m| m.name == "numeric_from_int"));
    assert!(base.methods.iter().any(|m| m.name == "numeric_to_string"));
    let numeric_i = find(&result, "numeric_i");
    assert_eq!(numeric_i.kind, DeclarationKind::Interface);
    assert_eq!(numeric_i.interface_bases, vec!["base_numeric_i".to_owned()]);
    // The composed method set carries the base's signatures too.
    assert!(
        numeric_i
            .methods
            .iter()
            .any(|m| m.name == "numeric_from_int")
    );
    assert!(numeric_i.methods.iter().any(|m| m.name == "numeric_add"));
    assert!(
        numeric_i
            .methods
            .iter()
            .any(|m| m.name == "numeric_compare")
    );
    assert!(
        numeric_i
            .methods
            .iter()
            .any(|m| m.name == "numeric_unary_minus")
    );
    assert!(numeric_i.methods.iter().any(|m| m.name == "numeric_is_nan"));
    let format_kind = result
        .types
        .iter()
        .find(|t| t.name == "numeric_format_kind")
        .expect("numeric_format_kind is synthesized");
    assert_eq!(format_kind.kind, DeclarationKind::Type);
    let names: Vec<&str> = format_kind
        .enumerals
        .iter()
        .map(|enumeral| enumeral.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["none", "dec", "hex", "bin", "oct", "udec", "float"]
    );
}

#[test]
fn user_declaration_shadows_the_builtin_numeric_interfaces() {
    // A file-declared interface of a predefined numeric name is the
    // one the elaborated types carry — the builtin is skipped.
    let result = elaborated("interface base_numeric_i { ping(): int; };\n");
    let base = find(&result, "base_numeric_i");
    assert_eq!(base.methods.len(), 1);
    assert!(base.methods.iter().all(|m| m.name == "ping"));
}

#[test]
fn builtin_sys_is_synthesized_from_its_extends() {
    let result = elaborated("extend sys {\n    started: bool;\n    run() is also { };\n};\n");
    let sys = find(&result, "sys");
    assert_eq!(sys.kind, DeclarationKind::Unit);
    assert_eq!(field_names(sys), vec!["started"]);
    assert_eq!(sys.methods.len(), 1);
    assert_eq!(sys.methods[0].name, "run");
}

#[test]
fn on_members_compose_through_extends_in_order() {
    // Repeating an `on` declaration extends it (clause 11.2, the
    // `is also` effect): the composed list keeps every block, base types
    // first, extends in declaration order.
    let result = elaborated(
        "unit env {\n    event reset_done;\n};\n\
         extend env {\n    on reset_done { out(\"one\"); };\n};\n\
         extend env {\n    on reset_done { out(\"two\"); };\n};\n",
    );
    let env = find(&result, "env");
    assert_eq!(env.ons.len(), 2);
    assert_eq!(env.ons[0].path, vec!["reset_done"]);
    assert_eq!(env.ons[1].path, vec!["reset_done"]);
    assert_eq!(env.ons[0].body.len(), 1);
    assert_eq!(env.ons[1].body.len(), 1);
}

#[test]
fn when_blocks_synthesize_subtype_views() {
    // 6.7: a single-modifier `when VALUE'id` block synthesizes a
    // subtype view named `VALUE base` — the base's composed members
    // with the when block's appended — marked with its discriminator.
    let result = elaborated(
        "type mode_t : [LO, HI];\n\
         struct pkt {\n    kind: mode_t;\n    v: uint (bits: 8);\n    \
         when LO kind is {\n            keep soft v == select { 100 : min; };\n        };\n    \
         when HI kind is {\n            keep soft v == select { 100 : max; };\n        };\n};\n",
    );
    let view = find(&result, "LO pkt");
    assert_eq!(view.when_of, vec![("kind".to_owned(), "LO".to_owned())]);
    assert_eq!(view.base, Some("pkt".to_owned()));
    // The view carries the base's fields plus the when constraint.
    assert_eq!(view.fields.len(), 2);
    assert_eq!(view.constraints.len(), 1);
    let hi = find(&result, "HI pkt");
    assert_eq!(hi.when_of, vec![("kind".to_owned(), "HI".to_owned())]);
    assert_eq!(hi.constraints.len(), 1);
    // The base itself stays unmarked and without the when constraints.
    let base = find(&result, "pkt");
    assert_eq!(base.when_of, Vec::<(String, String)>::new());
    assert_eq!(base.constraints.len(), 0);
}

#[test]
fn chained_modifiers_synthesize_a_combined_view() {
    // 6.7.1: subtypes can be combinations of fields — a when block
    // whose `value'id` modifiers each name their determinant field
    // synthesizes ONE conjunctive view named with all the values
    // space-joined in modifier order, carrying every (field, value)
    // pair.
    let result = elaborated(
        "type mode_t : [LO, HI];\n\
         type dir_t : [UP, DOWN];\n\
         struct pkt {\n    kind: mode_t;\n    sel: dir_t;\n    v: uint (bits: 8);\n    \
         when LO'kind HI'sel is {\n            keep soft v == select { 100 : min; };\n        };\n};\n",
    );
    let view = find(&result, "LO HI pkt");
    assert_eq!(
        view.when_of,
        vec![
            ("kind".to_owned(), "LO".to_owned()),
            ("sel".to_owned(), "HI".to_owned())
        ]
    );
    assert_eq!(view.base, Some("pkt".to_owned()));
    assert_eq!(view.fields.len(), 3);
    assert_eq!(view.constraints.len(), 1);
    // The base itself stays unmarked.
    assert_eq!(find(&result, "pkt").when_of, Vec::<(String, String)>::new());
}

#[test]
fn nested_when_blocks_compose_two_level_views() {
    // A `when` member inside a when block applies ON TOP of the
    // enclosing view: the outer view is synthesized first, then the
    // inner when's modifiers run against the synthesized view's fields,
    // producing a further view named with the combined values and
    // carrying BOTH levels' members. The combined view's base chain
    // walks the outer view to the base type.
    let result = elaborated(
        "type mode_t : [LO, HI];\n\
         type dir_t : [UP, DOWN];\n\
         struct pkt {\n    kind: mode_t;\n    dir: dir_t;\n    v: uint (bits: 8);\n    w: uint (bits: 8);\n    \
         when LO kind is {\n            keep soft v == select { 100 : min; };\n        \
         when HI dir is {\n                keep soft w == select { 100 : max; };\n            };\n        };\n};\n",
    );
    // The outer view exists on its own.
    let outer = find(&result, "LO pkt");
    assert_eq!(outer.when_of, vec![("kind".to_owned(), "LO".to_owned())]);
    assert_eq!(outer.constraints.len(), 1);
    // The combined view carries both levels' pairs and constraints.
    let combined = find(&result, "LO HI pkt");
    assert_eq!(
        combined.when_of,
        vec![
            ("kind".to_owned(), "LO".to_owned()),
            ("dir".to_owned(), "HI".to_owned())
        ]
    );
    assert_eq!(combined.base, Some("LO pkt".to_owned()));
    assert_eq!(combined.constraints.len(), 2);
    assert_eq!(combined.fields.len(), 4);
}

#[test]
fn template_instances_monomorphize() {
    // 8.3: a template instance creates a new struct by substituting the
    // actuals for the formals — in field types, method signatures and
    // the parameterized base; two instances with the same actuals are
    // the same instance.
    let result = elaborated(
        "struct base_struct {\n    id: int;\n};\n\
         template struct iterator of <type> like base_struct {\n    idx: int;\n};\n\
         template struct container of <type> like base_struct {\n    \
         get_iterator(): iterator of <type> is undefined;\n    \
         add(item: <type>) is undefined;\n};\n\
         extend sys {\n    c: container of (int);\n};\n",
    );
    // The used instance materialized, with its parameterized base.
    let view = find(&result, "container of (int)");
    assert_eq!(view.base, Some("base_struct".to_owned()));
    // The method signature's formal substituted to the actual.
    let add = view
        .methods
        .iter()
        .find(|method| method.name == "add")
        .expect("the add method");
    assert_eq!(
        add.params[0].ty.as_ref().map(|ty| ty.render()),
        Some("int".to_owned())
    );
    // The substituted `iterator of <type>` reference materialized its
    // own instance (the worklist feeds itself); like composition gives
    // it the base's `id` plus its own `idx`.
    let iterator = find(&result, "iterator of (int)");
    assert_eq!(iterator.base, Some("base_struct".to_owned()));
    assert_eq!(iterator.fields.len(), 2);
    // Same actuals, same instance: exactly one view exists.
    assert_eq!(
        result
            .types
            .iter()
            .filter(|t| t.name == "container of (int)")
            .count(),
        1
    );
}

#[test]
fn template_defaults_fill_trailing_parameters() {
    // 8.3 with 8.5.4: trailing parameters may be omitted when defaults
    // exist — `map of (int)` binds <value'type> to its default,
    // <key'type>, and the canonical name renders the filled actuals
    // (`map of (int, int)`): the omitted and the explicit spellings are
    // the same instance.
    let result = elaborated(
        "template struct map of (<key'type>, <value'type> = <key'type>) {\n    \
         put(k: <key'type>, v: <value'type>) is undefined;\n};\n\
         extend sys {\n    m: map of (int);\n    n: map of (int, string);\n};\n",
    );
    let defaulted = find(&result, "map of (int, int)");
    let put = defaulted
        .methods
        .iter()
        .find(|method| method.name == "put")
        .expect("the put method");
    let render_param = |param: &Option<e1647::ast::TypeExpr>| param.as_ref().map(|ty| ty.render());
    assert_eq!(render_param(&put.params[0].ty), Some("int".to_owned()));
    assert_eq!(render_param(&put.params[1].ty), Some("int".to_owned()));
    // The explicit two-argument instance is a distinct view, and the
    // defaults-filled spelling is the only `map of (int, int)` — the
    // omitted form did not materialize a second one.
    let explicit = find(&result, "map of (int, string)");
    let put_explicit = explicit
        .methods
        .iter()
        .find(|method| method.name == "put")
        .expect("the put method");
    assert_eq!(
        render_param(&put_explicit.params[1].ty),
        Some("string".to_owned())
    );
    assert_eq!(
        result
            .types
            .iter()
            .filter(|ty| ty.name == "map of (int, int)")
            .count(),
        1
    );
    assert!(!result.types.iter().any(|ty| ty.name == "map of (int)"));
}

#[test]
fn template_extensions_apply_to_complying_instances() {
    // 8.2 with 8.3's NOTE 3: a template extension applies to an
    // instance only if every actual complies with the types or
    // categories the extension's parameters specify. The
    // enumerated-category extension's members append (its tags may
    // differ from the template's) with the actuals substituted; the
    // scalar-parametered instance does not get it.
    let result = elaborated(
        "type color_e: [RED, GREEN];\n\
         template struct packet of (<kind'type>, <data'type>) {\n    k: <kind'type>;\n};\n\
         template extend packet of (<k'enumerated>, <d'type>) {\n    extra: <d'type>;\n    \
         describe(): uint is also { return 1; };\n};\n\
         extend sys {\n    p: packet of (color_e, int);\n    q: packet of (int, int);\n};\n",
    );
    // The enumerated actual complies: the extension's field and method
    // are on the view, with the actual substituted for the extension's
    // own formal.
    let applied = find(&result, "packet of (color_e, int)");
    assert_eq!(field_names(applied), vec!["k", "extra"]);
    assert_eq!(applied.fields[1].ty.render(), "int".to_owned());
    assert!(
        applied
            .methods
            .iter()
            .any(|method| method.name == "describe")
    );
    // The non-enumerated actual does not comply: no extension members.
    let not_applied = find(&result, "packet of (int, int)");
    assert_eq!(field_names(not_applied), vec!["k"]);
    assert!(
        not_applied
            .methods
            .iter()
            .all(|method| method.name != "describe")
    );
    // The template declaration's own composed members stay
    // extension-free — the extension applies per instance.
    let template_view = find(&result, "packet of (color_e, int)");
    assert_eq!(template_view.fields.len(), 2);
}

#[test]
fn template_extension_specific_type_parameter_form() {
    // 8.2: "the specific type where type-name is specified" — a
    // non-category spelling after the tag requires the actual to be
    // exactly that type.
    let result = elaborated(
        "type color_e: [RED, GREEN];\n\
         type width_e: [W8, W16];\n\
         template struct packet of (<kind'type>) {\n    k: <kind'type>;\n};\n\
         template extend packet of (<k'color_e>) {\n    extra: uint;\n};\n\
         extend sys {\n    p: packet of (color_e);\n    q: packet of (width_e);\n};\n",
    );
    assert_eq!(
        field_names(find(&result, "packet of (color_e)")),
        vec!["k", "extra"]
    );
    assert_eq!(field_names(find(&result, "packet of (width_e)")), vec!["k"]);
}

#[test]
fn template_extension_arity_mismatch_is_reported_once() {
    // 8.6: the extension's parameter count must equal the original
    // template declaration's — reported once (the migration plan's
    // E0127; the pre-plan E0318 allocation is retired by T4.4), and the
    // extension does not apply.
    let parsed = parse(
        "template struct box of <type> {\n    v: <type>;\n};\n\
         template extend box of (<a'type>, <b'type>) {\n    w: <b'type>;\n};\n\
         extend sys {\n    b: box of (int);\n};\n",
    );
    assert!(parsed.diagnostics.is_empty());
    let result = elaborate(&parsed.declarations);
    let rendered: Vec<String> = result.diagnostics.iter().map(|d| d.render()).collect();
    assert_eq!(
        rendered,
        vec!["4:17: error[E0127]: template extend: parameter count mismatch"]
    );
    // The instance still materializes without the extension's members.
    assert_eq!(field_names(find(&result, "box of (int)")), vec!["v"]);
}

#[test]
fn method_body_instance_references_substitute_and_materialize() {
    // 8.3: the substitution reaches into method bodies — the `new
    // iterator of <type>` inside a body is the instance's only
    // reference, and the worklist still materializes it with the
    // actual substituted in the body's type position.
    let result = elaborated(
        "struct base_struct {\n    id: int;\n};\n\
         template struct container of <type> like base_struct {\n    \
         make(): base_struct is {\n        return new iterator of <type> with { };\n    };\n};\n\
         template struct iterator of <type> like base_struct {\n    idx: int;\n};\n\
         extend sys {\n    c: container of (int);\n};\n",
    );
    // No field or signature references `iterator of (type>` — only the
    // method body does, and its instance materialized.
    let iterator = find(&result, "iterator of (int)");
    assert_eq!(iterator.base, Some("base_struct".to_owned()));
    // The body's `new` now names the materialized instance.
    let view = find(&result, "container of (int)");
    let make = view
        .methods
        .iter()
        .find(|method| method.name == "make")
        .expect("the make method");
    let e1647::ast::Stmt::Return {
        value: Some(e1647::ast::Expr::New {
            ty: Some(new_ty), ..
        }),
        ..
    } = &make.body[0]
    else {
        panic!("expected a returning new expression");
    };
    let e1647::ast::TypeExpr::TemplateRef { name, args, .. } = new_ty else {
        panic!("expected a template reference in the new expression");
    };
    assert_eq!(name, "iterator");
    assert_eq!(args.len(), 1);
    assert_eq!(args[0].render(), "int".to_owned());
}

#[test]
fn statement_may_span_code_segments() {
    // 4.2.3: a code segment may end in the middle of a statement (here,
    // inside a struct body between two fields); the statement completes
    // in the next code segment of the same module. The lexer skips the
    // prose between `'>` and `<'`, so the parser sees one continuous
    // member list.
    let result = elaborated(include_str!("fixtures/s2019_statement_spans_segments.e"));
    assert_eq!(field_names(find(&result, "pkt")), vec!["a", "b"]);
}

#[test]
fn brace_groups_splice_members_and_statements() {
    // 4.3.2 / 4.3.3: bare `{ ... }` groups at module level and in member
    // lists are pure syntax — no scope, no semantics. Members splice
    // into the enclosing list in source order, groups nest, and an
    // `#ifdef` inside a group keeps its member-position meaning.
    let result = elaborated(include_str!("fixtures/s2019_brace_groups.e"));
    let pkt = find(&result, "pkt");
    assert_eq!(field_names(pkt), vec!["a", "b", "c"]);
    assert_eq!(pkt.constraints.len(), 1, "the grouped `keep` spliced in");
    let color = find(&result, "color_t");
    let enumeral_names: Vec<&str> = color
        .enumerals
        .iter()
        .map(|enumeral| enumeral.name.as_str())
        .collect();
    assert_eq!(enumeral_names, vec!["RED", "GREEN"]);
    // A nested group and an `#ifdef` whose body sits inside a group.
    let result = elaborated(
        "<'\n#define X\nstruct s {\n    { { x: uint; } }\n    {\n        \
         #ifdef X { y: uint; }\n    }\n    z: uint;\n};\n'>\n",
    );
    assert_eq!(field_names(find(&result, "s")), vec!["x", "y", "z"]);
}

#[test]
fn typeof_type_positions_resolve_in_elaboration() {
    // 5.9: `typeof_item(data)` resolves to the list's element type and
    // `typeof(first_item)` chains to the same static type — the
    // elaborated fields carry the resolved types (`byte`), the
    // placeholders rewritten in place.
    let result = elaborated(
        "struct s {\n    data: list of byte;\n    first_item: typeof_item(data);\n    n: typeof(first_item);\n};\n",
    );
    let s = find(&result, "s");
    for field in &s.fields {
        assert_eq!(
            field.ty.render(),
            match field.name.as_str() {
                "data" => "list of byte",
                "first_item" => "byte",
                "n" => "byte",
                other => panic!("unexpected field '{other}'"),
            },
            "field '{}' resolves to '{}'",
            field.name,
            field.ty.render()
        );
    }
}

#[test]
fn typeof_resolves_method_signature_and_local_var_positions() {
    // 5.9: the resolution covers method parameters, return types and
    // local `var` declarations, in declaration order — `wrap()`'s
    // parameter and locals type against the struct's resolved fields.
    let result = elaborated(
        "struct s {\n    data: list of byte;\n    first_item: typeof_item(data);\n    \
         wrap(v: typeof(first_item)): typeof(first_item) is {\n        \
         var k: typeof(v);\n        k = v + 1;\n        return k;\n    };\n};\n",
    );
    let s = find(&result, "s");
    let wrap = s
        .methods
        .iter()
        .find(|method| method.name == "wrap")
        .expect("method 'wrap' elaborated");
    let param_ty = wrap.params[0].ty.as_ref().expect("typed parameter");
    assert_eq!(param_ty.render(), "byte");
    assert_eq!(
        wrap.return_type.as_ref().expect("return type").render(),
        "byte"
    );
    let e1647::ast::Stmt::VarDecl {
        ty: Some(local), ..
    } = &wrap.body[0]
    else {
        panic!("expected a typed local declaration");
    };
    assert_eq!(local.render(), "byte");
}

#[test]
fn bare_when_words_resolve_to_their_determinants() {
    // 6.7 with 4.17.3: a when header's bare value words name their
    // determinant fields — `when red good packet` fixes `color == red`
    // and `good == TRUE`, and the synthesized view is named with the
    // written words (`red good packet`), which the subtype-qualified
    // access resolves against.
    let result = elaborated(
        "type color_t: [red, green, blue];\n\
         struct packet {\n    color: color_t;\n    good: bool;\n    \
         when red good packet { x: int; keep x == 5; };\n};\n",
    );
    let view = find(&result, "red good packet");
    assert_eq!(
        view.when_of,
        vec![
            ("color".to_owned(), "red".to_owned()),
            ("good".to_owned(), "TRUE".to_owned())
        ]
    );
    assert_eq!(view.base.as_deref(), Some("packet"));
    assert_eq!(field_names(view), vec!["color", "good", "x"]);
    // The chained full-form header keeps its own reading.
    let result = elaborated(
        "type color_t: [red, green, blue];\n\
         type size_t: [big, medium, small];\n\
         struct packet {\n    color: color_t;\n    size: size_t;\n    \
         when big'size green'color packet { y: uint; };\n};\n",
    );
    let view = find(&result, "big green packet");
    assert_eq!(
        view.when_of,
        vec![
            ("size".to_owned(), "big".to_owned()),
            ("color".to_owned(), "green".to_owned())
        ]
    );
}

#[test]
fn spelled_when_types_materialize_as_views() {
    // 6.7: a when-qualified type spelling without a when block (`good
    // packet`) still names a subtype view — the root base's members
    // under the spelling's name, with the spelling's words resolved as
    // determinants (`good` is the Boolean field's short form, so the
    // view fixes `good == TRUE`).
    let result = elaborated(
        "type color_t: [red, green, blue];\n\
         struct packet {\n    color: color_t;\n    good: bool;\n    \
         when red good packet { x: int; };\n};\n\
         extend sys {\n    p1: good packet;\n};\n",
    );
    let view = find(&result, "good packet");
    assert_eq!(view.when_of, vec![("good".to_owned(), "TRUE".to_owned())]);
    assert_eq!(view.base.as_deref(), Some("packet"));
    assert_eq!(field_names(view), vec!["color", "good"]);
    assert!(!view.fields.iter().any(|f| f.name == "x"));
}

#[test]
fn unit_attribute_constraints_record_with_their_field() {
    // T8.4 (7.3.4, 7.3.5): `keep <field>.pack_options() == …` and
    // `keep <field>.per_inst_cover() == …` record on the declaring
    // type like the port hdl paths do — (field, attribute, value as
    // written) — and stay out of gen (the attribute names are not
    // fields, and the values are predefined settings).
    let result = elaborated(
        "unit u {\n};\n\
         extend sys {\n    u1: u;\n    \
         keep u1.pack_options() == packing.low_big_endian;\n    \
         keep u1.per_inst_cover() == DEFAULT;\n};\n",
    );
    let sys = find(&result, "sys");
    assert_eq!(
        sys.unit_attributes,
        vec![
            (
                "u1".to_owned(),
                "pack_options".to_owned(),
                "packing.low_big_endian".to_owned()
            ),
            (
                "u1".to_owned(),
                "per_inst_cover".to_owned(),
                "DEFAULT".to_owned()
            ),
        ]
    );
}

#[test]
fn interface_decl_composes_inherited_signatures() {
    // 6.13 (the migration's T3.1): an interface includes all of its
    // `like` bases' members — the elaborated `both` lists the bases'
    // signatures first (printable's to_text, sized's size_of), then its
    // own describe.
    let result = elaborated(
        "interface printable { to_text(): string; };\n\
         interface sized { size_of(): uint; };\n\
         interface both like printable, sized { describe(prefix: string): string; };\n",
    );
    let both = find(&result, "both");
    assert_eq!(both.kind, DeclarationKind::Interface);
    assert_eq!(both.interface_bases, vec!["printable", "sized"]);
    let methods: Vec<&str> = both.methods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(methods, vec!["to_text", "size_of", "describe"]);
    // The base interfaces elaborate on their own.
    assert_eq!(
        find(&result, "printable")
            .methods
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        vec!["to_text"]
    );
}

#[test]
fn implementing_composes_across_like_chains_and_extends() {
    // 6.3 (the migration's T3.2): the implemented-interface set composes
    // per type — the like-chain bases' sets first, then the declaration's
    // own, then each extend block's — and `when` subtype views inherit
    // the base's set (subtypes implement the base's interfaces).
    let result = elaborated(
        "interface i1 { f(): uint; };\n\
         interface i2 { g(): uint; };\n\
         interface i3 { h(): uint; };\n\
         struct base_s implementing i1 { };\n\
         struct s like base_s implementing i2 { };\n\
         extend s implementing i3 { };\n\
         extend s {\n    when BUSY'kind_s { };\n};\n",
    );
    let s = find(&result, "s");
    assert_eq!(s.implements, vec!["i1", "i2", "i3"]);
    let base = find(&result, "base_s");
    assert_eq!(base.implements, vec!["i1"]);
    // The synthesized when view carries the base's interfaces.
    let view = find(&result, "BUSY s");
    assert_eq!(view.implements, vec!["i1", "i2", "i3"]);
}

#[test]
fn value_parameters_bind_and_substitute() {
    // 8.5.2 with 8.2.1: a value parameter names a scalar type; its
    // actual is a constant expression substituted where a constant of
    // that type is expected — in field widths, in method bodies, in the
    // instance's canonical name.
    let result = elaborated(
        "template struct fifo of (<t'type>, <depth'exp>: uint = 4) {\n    \
         !items: list of <t'type>;\n\
         capacity(): uint is { return <depth'exp>; };\n\
         width_field: uint(bits: <depth'exp>);\n};\n\
         extend sys {\n    f8: fifo of (byte, 8);\n    f4: fifo of (int);\n};\n",
    );
    // The instance canonical name renders the value actual; the
    // defaults-omitted spelling is the same instance.
    let f8 = find(&result, "fifo of (byte, 8)");
    let capacity = f8
        .methods
        .iter()
        .find(|method| method.name == "capacity")
        .expect("the capacity method");
    let e1647::ast::Stmt::Return {
        value: Some(returned),
        ..
    } = &capacity.body[0]
    else {
        panic!("expected a returning capacity body");
    };
    let e1647::ast::Expr::IntLiteral { text, .. } = returned else {
        panic!("expected the substituted constant, got {:?}", returned);
    };
    assert_eq!(text, "8");
    // A scalar width over the value parameter substitutes to the
    // constant (`uint(bits: 8)`).
    let width_field = f8
        .fields
        .iter()
        .find(|field| field.name == "width_field")
        .expect("the width field");
    assert_eq!(width_field.ty.render(), "uint(bits: 8)".to_owned());
    // The omitted actual took the default: the same canonical name and
    // body constant as an explicit `fifo of (int, 4)`.
    find(&result, "fifo of (int, 4)");
    assert!(
        !result.types.iter().any(|ty| ty.name == "fifo of (int)"),
        "the defaults-filled spelling is the instance's only name"
    );
}

#[test]
fn template_conditions_gate_the_instance_and_the_extension() {
    // 8.5.3 with 8.6: a violating condition reports at the
    // instantiation site (the fixture pass; the elaborator still
    // composes), and a template extension whose conditions fail for an
    // instance does not apply to it.
    let parsed = parse(
        "template struct map of (<key'type>, <max_size'exp>: uint = 1000)\n\
         conditions { <max_size'exp> % 100 == 0 } {\n    !n: uint;\n};\n\
         template extend map of (<k'type>, <m'exp>: uint) conditions { <m'exp> >= 300 } {\n    \
         extra: uint;\n};\n\
         extend sys {\n    small: map of (int, 100);\n    large: map of (int, 500);\n};\n",
    );
    assert!(parsed.diagnostics.is_empty());
    let result = elaborate(&parsed.declarations);
    assert!(result.diagnostics.is_empty());
    // The 500 instance satisfies the declaration's condition and gets
    // the extension; the 100 instance satisfies the condition but not
    // the extension's.
    let small = find(&result, "map of (int, 100)");
    assert_eq!(field_names(small), vec!["n"]);
    let large = find(&result, "map of (int, 500)");
    assert_eq!(field_names(large), vec!["n", "extra"]);
}

#[test]
fn template_extend_entries_match_concrete_and_constant() {
    // 8.6: the extension applies to every instance whose actuals match
    // the entries — a parameter form binds, a concrete type-name and a
    // constant constrain — so `packet of (color_t, 4)` gets narrow(),
    // `packet of (color_t, 8)` gets wide(), and neither gets the other.
    let result = elaborated(
        "type color_t: [red, green];\n\
         template struct packet of (<k'type>, <w'exp>: uint) { !kind: <k'type>; };\n\
         template extend packet of (<e'type>: enum, <n'exp>: uint) conditions { <n'exp> >= 8 } {\n    \
         wide(): bool is { return TRUE; };\n};\n\
         template extend packet of (color_t, 4) {\n    \
         narrow(): bool is { return TRUE; };\n};\n\
         extend sys {\n    a: packet of (color_t, 8);\n    b: packet of (color_t, 4);\n};\n",
    );
    let wide = find(&result, "packet of (color_t, 8)");
    assert!(wide.methods.iter().any(|method| method.name == "wide"));
    assert!(
        wide.methods.iter().all(|method| method.name != "narrow"),
        "the constant-4 extension does not apply to the 8 instance"
    );
    let narrow = find(&result, "packet of (color_t, 4)");
    assert!(narrow.methods.iter().any(|method| method.name == "narrow"));
    assert!(
        narrow.methods.iter().all(|method| method.name != "wide"),
        "the condition-gated extension does not apply to the 4 instance"
    );
}

#[test]
fn derived_defaults_render_in_the_canonical_name() {
    // 8.5.4: defaults derived from earlier parameters — a value default
    // over an earlier value parameter evaluates to its constant, a
    // type default over a value parameter substitutes into the width
    // — and the canonical name renders the filled actuals.
    let result = elaborated(
        "template struct t1 of (<first'type>, <first'exp>: int, \
         <second'exp>: int = <first'exp> + 5, \
         <second'type> = <first'type>(bits: <first'exp>), \
         <third'type> = list of <first'type>) {\n    \
         !data: <second'type>;\n};\n\
         extend sys {\n    v: t1 of (uint, 4);\n};\n",
    );
    let instance = find(&result, "t1 of (uint, 4, 9, uint(bits: 4), list of uint)");
    let data = instance
        .fields
        .iter()
        .find(|field| field.name == "data")
        .expect("the data field");
    assert_eq!(data.ty.render(), "uint(bits: 4)".to_owned());
}

#[test]
fn template_interface_instances_materialize() {
    // 8.3: a template interface's instance is an interface — the
    // substituted bases' signatures fold first, then its own, with the
    // parameters substituted throughout.
    let result = elaborated(
        "interface countable { count(): uint; };\n\
         template interface stack_i of (<t'type>) like countable {\n    \
         push(x: <t'type>);\n};\n\
         extend sys {\n    s: stack_i of (int);\n};\n",
    );
    let instance = find(&result, "stack_i of (int)");
    assert_eq!(instance.kind, DeclarationKind::Interface);
    assert_eq!(instance.interface_bases, vec!["countable"]);
    let methods: Vec<&str> = instance.methods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(methods, vec!["count", "push"]);
    let push = instance
        .methods
        .iter()
        .find(|method| method.name == "push")
        .expect("the push signature");
    assert_eq!(
        push.params[0].ty.as_ref().map(|ty| ty.render()),
        Some("int".to_owned())
    );
}

#[test]
fn template_numeric_type_instances_record_the_impl_struct() {
    // 8.4 with T7.1: a template numeric_type's instance records the
    // substituted impl-struct reference, and the impl-struct must
    // implement `numeric_i` (clause 31.4) — a base without the
    // implementation is the checker's E0132, like the plain
    // `numeric_type T: S;` form.
    let result = elaborated(
        "struct base_int implementing numeric_i of (base_int, TRUE, 32) { !bits: uint; };\n\
         template numeric_type width_t of (<bits'exp>: uint): base_int of (<bits'exp>);\n\
         extend sys {\n    w: width_t of (4);\n};\n",
    );
    let instance = find(&result, "width_t of (4)");
    assert_eq!(instance.kind, DeclarationKind::NumericType);
    assert_eq!(
        instance
            .underlying
            .as_ref()
            .map(|underlying| underlying.render()),
        Some("base_int of (4)".to_owned())
    );
}

#[test]
fn parameterised_implementing_substitutes_on_instantiation() {
    // 8.2.3 with 8.7: a template struct's `implementing` entry may be
    // parameterised over the template parameters; the instance
    // implements the substituted interface instance.
    let result = elaborated(
        "template interface wrapper of <t'type> { wrap(): <t'type>; };\n\
         template struct box of <t'type> implementing wrapper of <t'type> {\n    \
         !v: <t'type>;\n};\n\
         extend sys {\n    b: box of (int);\n};\n",
    );
    let instance = find(&result, "box of (int)");
    assert_eq!(instance.implements, vec!["wrapper of (int)"]);
    // The interface instance materialized with its signature
    // substituted.
    let wrapper = find(&result, "wrapper of (int)");
    assert_eq!(wrapper.kind, DeclarationKind::Interface);
    assert_eq!(
        wrapper.methods[0]
            .return_type
            .as_ref()
            .map(|ty| ty.render()),
        Some("int".to_owned())
    );
}

#[test]
fn template_subtypes_register_substituted_port_paths() {
    let result = elaborated(
        r#"
        type mode_t: [alpha, beta];
        template unit probe_u of (<path'exp>: string) {
            !mode: mode_t = alpha;
            input$: in event_port is instance;
            keep input$.hdl_path() == <path'exp>;
            when alpha'mode {
                edge$: in event_port is instance;
                keep edge$.hdl_path() == <path'exp>;
            };
        };
        extend sys { probe: probe_u of ("top.clk") is instance; };
        "#,
    );
    let view = result
        .types
        .iter()
        .find(|view| view.name.starts_with("alpha probe_u of "))
        .expect("materialized template subtype");
    assert_eq!(
        view.ports
            .iter()
            .map(|port| (port.name.as_str(), port.hdl_path.as_deref(), port.is_event))
            .collect::<Vec<_>>(),
        [
            ("input$", Some("top.clk"), true),
            ("edge$", Some("top.clk"), true),
        ]
    );
}

#[test]
fn cycles_in_concrete_parameterized_bases_are_diagnosed_once() {
    let parsed = parse(
        r#"
        template struct first_s of (<n'exp>: uint) like second_s of (<n'exp>) {};
        template struct second_s of (<n'exp>: uint) like first_s of (<n'exp>) {};
        extend sys { data: first_s of (2); };
        "#,
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let result = elaborate(&parsed.declarations);
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0301");
}

#[test]
fn parameterized_base_members_participate_in_duplicate_checks() {
    let parsed = parse(
        r#"
        template struct parent_s of (<t'type>) {
            !count: <t'type>;
            read_count(): <t'type> is { return count; };
        };
        template struct child_s of (<t'type>) like parent_s of (<t'type>) {
            !count: <t'type>;
            read_count(): <t'type> is { return count; };
        };
        extend sys { data: child_s of (uint); };
        "#,
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let result = elaborate(&parsed.declarations);
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|diag| diag.code)
            .collect::<Vec<_>>(),
        ["E0302", "E0303"]
    );
}
