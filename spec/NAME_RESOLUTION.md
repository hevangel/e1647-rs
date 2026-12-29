# Name-resolution design (TS-01, TS-11, TS-12, TS-13)

This is the implementation design for tasks **TS-01**, **TS-11**, **TS-12**
and **TS-13** in [REMAINING_WORK.md](REMAINING_WORK.md). They were one task,
TS-01, until it was split so that dependents wait only for the part they
need. It is a design, not a claim that the pass exists. The goal is one binding model shared by checking, elaboration
and runtime lookup, replacing the current collection of conservative
lookups.

## Problem

Names currently resolve in several places:

- the parser's structural declarations and imports;
- `elab.rs` composed types, `when` views and static registries;
- `typing.rs` conservative kind propagation;
- `interp.rs` runtime receiver/member/static/event lookup.

That split is why ambiguous names stay unknown, why bare static calls remain
a special gap, and why inference cannot safely use one scope model. A new
pass must not change behavior silently. It should first record bindings
alongside the existing lookups, compare them in tests, and only then become
the authoritative source.

## Design goals

- One `BindingId` per declaration, with stable identity across composed
  views, template instances and runtime instances.
- One scope graph per elaborated program, independent of any particular
  execution instance.
- Explicit resolution results: a name resolves to a binding, is ambiguous,
  or is unresolved. Callers must handle all three; no silent fallback.
- Preserve source spans for every reference and declaration.
- Keep instance-relative lookup (receiver paths, event owners, coverage
  `inst`) separate from static name resolution. Instance lookup consumes
  binding identities; it does not re-resolve names.

## Data model

Add a module `src/resolve.rs` (name may change during implementation) with:

```text
BindingId(u32)          stable within one resolved program
ScopeId(u32)            lexical/type/module/static scope
BindingKind             Type | Value | Method | Event | Static | Template
Binding {
    id, kind, name, span,
    declaring_scope,
    type_expr: Option<TypeExpr>,   // unresolved until TS-02
    flags: { static, const, physical, generated, ... }
}
Reference {
    name, span, scope,
    expected_namespace: Type | Value | Method | Any,
    resolution: Resolved | Ambiguous(Vec<BindingId>) | Unresolved
}
ResolvedProgram {
    scopes: ScopeGraph,
    bindings: BindingTable,
    references: ReferenceTable,
    imports: Vec<ImportEdge>
}
```

`ScopeGraph` should use arena indices rather than `Rc` cycles. A scope stores
its parent, its kind, and a name-to-bindings map. Duplicate declarations stay
visible as multiple candidates so ambiguity is not lost.

## Scope and namespace rules

Resolve in this order, recording every step:

1. The reference's lexical scope: parameters, locals, loop variables,
   keyed-list `it`/`index`, `evaluate` result locals.
2. Enclosing method/action scopes, including `me`, `inst` and failure-action
   bindings where they are in scope.
3. The receiver type's composed members: fields, methods, events, coverage
   items and `on` declarations, including inherited and `when`-view members.
4. Static members and qualified `Type::member` references. A qualified
   reference must resolve in the named type, not a parent, when the current
   static rule requires it.
5. Module/import scope, in import order.
6. Predefined constants, types and routines.
7. Literal `global`, once LANG-06 models the global struct.

Type names, value names and method names need explicit namespaces. A name
that exists in two namespaces is not automatically ambiguous; the expected
namespace comes from the syntax and, later, the inference context.

## Interaction with composition

- `like` chains and `extend` blocks contribute bindings before resolution.
- A `when` view inherits base bindings and adds its own. Determinants must
  remain linked to their base fields for TS-07.
- Template instances bind actuals to formals as ordinary bindings with
  substituted type expressions and source spans. A materialized instance
  must not share mutable scope state with another instance.
- Static declarations are registered per type before extend contributions,
  independent of source order, matching the current registry rule.
- Imported files are separate modules with their own lexical scopes; only
  declarations intended for export enter the importer's module scope.

## Type expressions

TS-01 records references, not full types. It must nevertheless resolve the
name-bearing parts of:

- `typeof()` / `typeof_item()` and unresolved type placeholders;
- keyed-list key expressions, with `it` bound to the element type;
- template actuals and value parameters;
- width expressions in annotations, in their declaring scope.

TS-02 consumes these resolved references for bidirectional/interprocedural
inference. TS-03 consumes binding facts for flow-sensitive narrowing.

## Runtime boundary

The interpreter should stop treating a path string as the identity of a
member. It can keep its existing storage layout, but lookups should take a
`BindingId` and an instance identity:

- physical event identity remains `(owner instance, event BindingId)`;
- static storage remains keyed by type and static `BindingId`;
- list/struct member reads use the resolved member binding;
- dynamic `when` views map the base binding to the selected view's slot.

This is the piece that lets TS-04 prove signature equivalence and EX-02
preserve static-call context across suspension.

## Diagnostics

Reuse existing diagnostics where their meaning matches. New resolution
failures are allocated from `E0740` (wave 43: `E0740` unknown event name,
`E0741` ambiguous enumerand with no type context, `E0742` duplicate event)
and recorded in the task docs. Required cases:

- unresolved name, with namespace and scope in the message;
- ambiguous name, listing candidate spans;
- qualified member not declared in the named type;
- static/instance misuse;
- duplicate binding that the composition rules reject;
- references that are valid at runtime but not statically provable, which
  remain conservative rather than becoming false errors.

## Migration slices

1. **Shadow model.** Build scopes/bindings and expose a debug/test dump.
   Do not change execution.
2. **Cross-check.** For every existing lookup, add a test that the resolved
   binding matches current behavior, including imports, static fields,
   `when` views, templates, keyed lists and event paths.
3. **Checker adoption.** Make `typing.rs` query the binding model while
   preserving conservative behavior for unknown kinds.
4. **Elaboration adoption.** Use binding identities in composed types,
   coverage schemas and template instances.
5. **Runtime adoption.** Replace path-based member/event/static lookup one
   category at a time. Keep a compatibility fallback behind tests until the
   category is complete.
6. **Remove fallbacks.** Delete ad-hoc resolution only after the relevant
   category is covered by differential and fixture tests.

### Slice status (through wave 40)

- **Slice 1 (shadow model): done.** `ResolveModel` builds type, member,
  enumerand, method, parameter, local and loop scopes, `like` links and
  `extend` merging. Expression and statement uses are recorded as
  references: bare identifiers (value namespace), call callees (method
  namespace) and `Type::member` accesses. Locals are visible only after
  their declaration; a declaration's initializer does not see its own
  name; names fall back to the module enumerand index.
- **Slice 2 (cross-check): partly done.** Differential tests compare the
  resolver with the checker's E0203 type universe, the former
  checker-local enumeral set and the former `typing.rs` enumeral table over
  every fixture and example. Imports are modelled: `imports::Loaded`
  carries per-file declaration ranges and import edges, and
  `ResolveModel::from_loaded` adds module scopes, `module_closure`,
  `resolve_type_in_module` (own declarations shadow imported ones; two
  imports declaring one name are ambiguous) and `type_visibility_gaps`
  (types the merged program resolves but the referencing file does not
  import). The merged universe is still what the checker uses; the gap
  list is informational. Not cross-checked yet: static fields, `when`
  views, templates, keyed lists and event paths against the interpreter.
- **Slice 3 (checker adoption): partly done.** `check.rs` takes its type
  universe, duplicate rule (E0201) and `keep` enumeral names (E0204) from
  the resolver, and `typing.rs` resolves bare enumerals through
  `ResolveModel::from_enumeral_types`. E0203 messages are still produced at
  the checker's call sites; the resolver does not yet emit diagnostics, and
  value-use references (E0203-adjacent unknown identifiers, E0204 roots
  inside methods, local/field lookups in `typing.rs`) are recorded but not
  consumed.
- **Slice 4 (elaboration adoption): partly done (waves 38 and 39).**
  `elab.rs` answers these name queries through the resolver, each proven
  equal to the former scan over every fixture and example: template
  category checks (`type`-declared underlying, enumerated, struct/unit
  kind, with one model built per elaboration or check instead of one per
  query), the enumerand a bare `when` word names, and `typeof()` member
  lookups (`ResolveModel::from_composed_fields`, `composed_field_type`).
  Still string lookups in `elab.rs`: composed-type indices (`when` roots,
  spelled view synthesis, which add types while they look them up),
  template lookups, interface lookups and the registry keyed by name; the
  elaborator does not consume composed method or event scopes.
- **Slice 5 (runtime adoption): partly done (wave 39).** The interpreter
  builds `ResolveModel::from_composed_types` plus
  `declare_composed_statics` once per run. Through it go: enumerand
  numbering, composed type by name (with or without a kind test), field
  and method by name, static field by owner, and the type lookup of
  method-block resolution. Differential tests cover type, field, method,
  event and static-registry positions over every fixture and example, and
  check that composed type names are unique without `E0201`. Still string
  comparisons in `interp.rs`: event lookups (instance/static event
  predicates), method-layer selection (`modifier`, `is_static`), lookups
  that compare `name` together with `name_span`, `when`-view family scans,
  enumerand-by-name searches, static method registries and runtime value
  storage. Wave 40 moved the enumerand-by-name searches and several method
  and event membership checks onto the model.
- **One shared model (wave 40).** The declaration model is built once and
  handed to checking and elaboration; `adopt_composed` adds the composed
  layer to the same instance, which `Elaborated::names` carries to the type
  checker and the interpreter. Composed members keep their declaration's
  `BindingId`. The composed layer is still indexed by type name. The
  `typeof()` field index in `elab.rs` and the per-file pass in
  `parser::parse` still build temporary models.
- **Reference sites (wave 38).** `keep` constraints (not `bind`), cover
  events, item types and sampled expressions, `expect`/`assume` operands and
  `else` bodies, `typeof()`/`typeof_item()` arguments and the `numeric_type`
  and `type` base are recorded.
- **Reference sites (wave 39).** The same forms inside `when` views resolve
  in the view's scope. Event paths of temporal expressions (`expect`,
  `wait`, `sync`, event triggers) and `on` blocks are recorded: a bare name
  is a use in scope, `Type::event` a qualified use, a dotted path records
  only its root; HDL `$` paths and `sys`/`global` roots are skipped. Not
  recorded: later segments of dotted paths and `on Type::event` headers.
- **Diagnostics (wave 38).** `duplicate_type_diagnostics` (`E0201`) is the
  checker's source. `unknown_type_diagnostics` (`E0203`, "unknown type" and
  "unknown template") is proven equal in span and message to the checker's
  over every fixture including the negative ones, but the checker still
  emits at its call sites to keep its walk order; no new codes.
- **Slice 6 (fallback removal): partly done.** Wave 40 removed the separate
  enumeral and runtime model constructions from production paths. Value-use
  references are still not consumed, and no category is complete in the
  checker, elaborator and runtime.

- **Enumerand binding (wave 48).** `ResolveModel::bind_enumerand` picks the
  expected type, else the first declaring type, and
  `enumerand_type_name` answers only for unambiguous names, so the type
  pass no longer picks a different type from the interpreter.

### Wave 52: value uses (TS-01)

`typing.rs` takes the binding of every value use from `resolve::uses` and
the composed layer. The declaration layer's block scopes (`resolve_use`)
are not the rule here, because the interpreter keeps one flat frame per
method, `on` block or `exec` block:

- a local, loop item or `is a` binding stays bound after its block, and
  shadows fields, statics and enumerands once its declaration has run;
- where it may or may not have run (a branch, a loop body that reads it
  before the declaration, a zero-iteration loop), the use is ambiguous
  between the local and what the name would otherwise reach;
- `evaluate` results, list-routine `it`/`index` and `do .. keeping` scopes
  are restored afterwards; `new .. with` and each new body start empty.

`UseTable` adds bindings for predefined names, defines, captures, `result`,
`inst` and coverage sources after the model's ids. A use is recorded per
composed receiver type, since inherited, `when`-view and template copies
share source positions. Constants that elaboration folds and template
bodies with no instance take the declaration layer's resolution. The
remaining reasons for an unresolved use are in `resolve/uses.rs`; TS-11
(wave 53) reports the one that is provable, `UNKNOWN_NAME`.

### Wave 53: diagnostics (TS-11)

`typing.rs` reports `E0745` for a value, method or `Type::` qualifier that
nothing declares and `E0746` for static/instance misuse. When a context
gives a shared enumerand a type, the use is rebound from ambiguous to that
declaration, so the table and the interpreter agree; without one it is
`E0741`. The interpreter takes the type from the other operand for
membership, list equality and `in_table` rows, and from the receiver for
`is_a_permutation` and keyed-list lookups.

### Wave 50: one lookup category at a time

Each category below takes its by-name declaration lookups from the shared
model. TS-12 is complete (wave 51); the last column names the owner of what
is still outside the model.

| Category | Moved to the model | Still outside it | Owner |
|---|---|---|---|
| Events | instance and static event declaration checks (interpreter and type pass); the static event registry is indexed | run-time event identity is a string key; `on` blocks, monitors and timelines match by that key | TS-13 |
| Ports | port by name on an instance (nominal type and `when` views), with `PortInfo::name_span` linking to the declaration; `elab.rs` and type-pass port checks (wave 51) | `classify_keep` and type-level `keep bind` collection compare names at run time; bound sets are keyed by port name | TS-13 |
| Static registries | static fields, methods and events in the interpreter and type pass, inherited static method owners, `elab.rs` conformance scans and static prototypes (wave 51) | the static value store is keyed by type and field name | TS-13 |
| Templates | template declaration by name in elaboration and `check.rs`; composed types indexed as elaboration produces them (wave 51) | none for declaration lookups | done |
| Fields | composed field by name in the type pass, elaboration and coverage constants; `when`-view field slots; block members in `check.rs` (wave 51) | run-time storage is `(name, value)` pairs | TS-13 |
| Methods | method layers, typed method lookup, prototypes and the static-call hint (wave 51) | `is_static`/`modifier` selection compares names inside the layer at run time | TS-13 |
| Bare identifiers | inline field enumerals; every value use in the type pass (wave 52) | locals and instance fields are found in run-time storage by string; no `BindingId` flows from a reference to the interpreter | TS-13 |
| Enumerands | list literals and `add`/`add0`/`push`/`push0`/`insert` arguments bind to the element type (they took the first declaring type); set literals, membership, list equality, other list methods, `keep` forms and `in_table` rows (wave 53) | none found | done |
| Static unknown identifiers | `E0745` before execution (wave 53) | uses that cannot be proven wrong stay for the runtime | done |
| Temporary models | wave 51 removed the `typeof()` field view and the empty model of template conditions; `parser::parse` returns the model its checks read | `elab::elaborate` and `check::check_declarations` build a model for a caller that has none | done |

Wave 51 completed TS-12. `src/resolve/declarations.rs` holds the queries:
declaration positions by name, block members, the module of each
declaration and the composed types indexed during elaboration. Queries that
return declarations take the list the model was built from. Where a
duplicate name changed which declaration a former table kept, the query
keeps that rule (`first_declaration` or `last_declaration`), so diagnostics
on erroneous sources do not move.

## Test matrix

- lexical shadowing: parameters, locals, loop variables, `it`, `inst`;
- inherited fields/methods/events with the same name;
- `Type::static_member` declared in a parent versus the named type;
- `when` base fields and view-local members with identical spellings;
- template formals, value actuals and substituted method bodies;
- imports: same name in imported and importing modules, missing import;
- keyed-list key/index scopes and `typeof` references;
- coverage `inst` and unit-scope references;
- physical event identity across bare/dotted/alias paths;
- unresolved and ambiguous names with stable diagnostics.

## Sub-tasks and completion criteria

The done-when text of each task is in
[REMAINING_WORK.md](REMAINING_WORK.md).

| Task | Part of the design | Needs | Tasks that wait on it directly |
|---|---|---|---|
| TS-01 | value-use binding and its adoption by the type pass (slice 3) | nothing | TS-02, TS-03, LANG-06, TS-11, TS-13 |
| TS-11 | the Diagnostics section and the enumerand audit | TS-01 | none |
| TS-12 | declaration and composition lookups (slice 4), one model | nothing | TS-04, LANG-07, TS-13 |
| TS-13 | runtime adoption and fallback removal (slices 5 and 6) | TS-01, TS-12 | none |

The whole design is complete when all four are: the resolver is the single
source of binding identity for checker, elaboration and runtime; ambiguous
and unresolved names are explicit; the migration fallbacks are gone; and the
tests above pass without changing the honest claims about inference
(TS-02/TS-03) or signature equivalence (TS-04).
