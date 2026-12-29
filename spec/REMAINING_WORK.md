# Remaining work: task breakdown

This is the task-level plan for every gap explicitly documented in the
repository's current status material. It complements
[../docs/ROADMAP.md](../docs/ROADMAP.md), whose migration checkboxes are all
complete, and [STATUS.md](STATUS.md), which records what runs today.

**Scope honesty.** This is an inventory of documented gaps, not a proof that
it is the complete delta to IEEE 1647 conformance. No conformance claim or
completion date is made. Tasks labelled **candidate** are deliberately
out-of-scope standard features, not committed near-term work. Deliberate
profile and resource boundaries are collected separately at the end rather
than disguised as defects.

**Progress.** Wave 53 completed TS-11 (static diagnostics for unresolved and
ambiguous names) and advanced TS-02 (still open): 107 of 143 tasks (74.8%)
are checked and the 85% goal needs 122, 15 more. Wave 52 completed TS-01 (every value use is bound in the type
pass): 106 of 143 tasks (74.1%) are checked and the 85% goal needs 122, 16
more. Wave 51 completed TS-12 (declaration and composition lookups
through the shared model): 105 of 143 tasks (73.4%) are checked and the 85%
goal needs 122, 17 more. Before it, TS-01 was split into TS-01, TS-11, TS-12 and TS-13 (planning
only; nothing was implemented or ticked). The total moved from 140 to 143 and
the checked share from 104 of 140 (74.3%) to 104 of 143 (72.7%). The whole
1.6-point drop comes from restructuring. The 85% goal now needs 122 checked,
18 more (before the split: 119, 15 more). Wave 50 advanced TS-01 (lookup categories moved to the
shared binding model; still open): 104 of 140 tasks (74.3%) are checked and
the 85% goal needs 119, 15 more. Wave 49 completed STD-01 (TLM is an explicit exclusion,
`E0744`) and advanced TS-01 (diagnostics name the imported file they are in;
still open): 104 of 140 tasks (74.3%) are checked and the 85% goal needs 119,
15 more. Wave 48 advanced TS-01 (shared enumerands bind by the expected
type in the checker and at run time; still open) and completed GEN-12
(temporal `keep` diagnostic): 103 of 140 tasks (73.6%) are checked and the
85% goal needs 119, 16 more. Wave 47 completed GEN-02 (list sums and permutations),
GEN-04 (connected field sets), GEN-08 (`chosen_from`), GEN-09 (reduced
sets), GEN-11 (joint bounds) and EX-14 (sequence kinds): 102 of 140 tasks
(72.9%) are checked and the 85% goal needs 119, 17 more.
Wave 46 ticked HDL-02 and HDL-09 after their live cases passed
in CI and completed EX-03,
EX-05 (adding EX-14 for sequence kinds) and STD-02: 96 of 140 tasks
(68.6%) are checked and the 85% goal needs 119, 23 more. Wave 45 completed GEN-01 (solver and interpreter integer
semantics) and GEN-03 (general division and modulo): 91 of 139 tasks (65.5%) were checked. Wave 44 ticked TMP-10 after its live fixture passed in CI and
completed TMP-13 (braced `cycle` waits): 89 of 139 tasks (64.0%) are checked
and the 85% goal needs 119, 30 more.
Wave 43 advanced TS-01 (name diagnostics `E0740`-`E0742`;
still open) and added TMP-13, so 87 of 139 tasks (62.6%) were checked. Wave 42 completed TMP-04 (event rebinding and indexed temporal
paths), TMP-06 (`detach`, `delay`, `exec`) and TMP-02 (value history), and
advanced TMP-10 (pending a CI run of its live-HDL fixture): 87 of 138 tasks
(63.0%) are checked. After wave 41 it was 84
of 138 (60.9%). Wave 41
completed TMP-01 (a TCM's sampling event is the default clock of its body).
Wave 40
completed TMP-11, TMP-12, HDL-03, LANG-29 and LANG-03 and advanced TMP-01
(explicit event clocks, slice 3) and TS-01 (one shared binding model). HDL-09 was added for the bridge limits that
HDL-03 left without an owner. Wave 39 completed LANG-04 and TMP-03, and
advanced LANG-29, HDL-03, LANG-03, TMP-01 (slices 3, 4 and 5) and TS-01. It
added TMP-11 and TMP-12 for two temporal gaps that had no owner. The 85% goal
needs 118 of 138 checked (117.3 rounded up), so 31 more tasks remain; the gap
is 22.0 percentage points. Earlier counts: after wave 40 83 of 138 (60.1%);
before the LANG-03 tick 82 of 138
(59.4%); before the LANG-29 tick 81 of 138 (58.7%); before the HDL-03 tick 80
of 137 (58.4%); after wave 38 and the COV-14 tick 76 of 135 (56.3%); before
that tick 75 of 135 (55.6%); before wave 38 74 of 135 (54.8%); after wave 36
73 of 133 (54.9%); after wave 35 71 of 133 (53.4%); after wave 34 68 of 131
(51.9%); after wave 33 64 of 129 (49.6%); after wave 32 59 of 125 (47%);
after wave 31 54 of 122 (44%).

**What blocks 85%.** Counted from this file's task list: 36 tasks are open,
23 of them have at least one unchecked dependency, and 13 have all
dependencies met. Of those 13, 8 are repo-internal (TS-02, TS-13,
LANG-06, COV-01, HDL-01, STD-03, STD-04, STD-06) and 5 are blocked externally
(QUAL-01, WEB-03, WEB-06, LANG-11, LANG-17). TS-02 has 17 open tasks behind
it, directly or transitively.
Eleven open tasks wait on things outside the repository:
QUAL-01 (a licensed Specman adapter) and its dependents QUAL-02, QUAL-04,
QUAL-05, QUAL-06, COV-10 and EX-07; WEB-03 (an independent security review);
WEB-06 (errno on wasm); LANG-17 (a swap with no lawful source); and LANG-11
(a name audit that needs a lawful source). If every other open task were
completed, the ceiling would be 132 of 143 (92.3%), so 85% is still
reachable, but it takes 15 of the 25 repo-internal open tasks. COV-01 also
lacks a lawful source for `never`, STD-03 for its remaining message-manager
and transaction-recording parts, and HDL-01 needs an independently available
VHPI simulator. Without those three the ceiling is 129 of 143 (90.2%).

## How to use this plan

- Task IDs are stable. Reference them in branches, pull requests and
  verification-log entries. Do not renumber them when tasks split; add a
  suffix or a new ID instead.
- Sizes are relative implementation sizes, not time estimates:
  **S** = localized, **M** = one subsystem, **L** = cross-subsystem or
  semantics-heavy. Split an L task before starting it if it cannot land in
  one reviewed pull request.
- Every unchecked box is remaining work. Move a checkbox only in the pull
  request that lands the implementation and its evidence.
- Unless a task says otherwise, its tests must be independently authored
  fixtures under `tests/fixtures/` and/or integration tests. Never copy
  proprietary tests, source, standard text or vendor output.

### Definition of done for every task

A task is complete only when all of the following hold:

1. The stated behavior is implemented, with fixture/integration coverage for
   both supported behavior and honest diagnostics on unsupported cases.
2. The exact verification commands in [../AGENT.md](../AGENT.md) pass and are
   reported in the pull request.
3. `README.md`, [STATUS.md](STATUS.md), `docs/STATUS.md`,
   `docs/ROADMAP.md`, `docs/ARCHITECTURE.md` and CLI help are updated in the
   same change wherever their claims move.
4. New or changed diagnostic codes follow the repository's allocation
   policy. Unsupported forms keep an honest diagnostic rather than silently
   disappearing.
5. Any behavior qualified against a reference simulator records the exact
   source/case revision and observations in `docs/VERIFICATION.md`; native
   expected-value tests are not described as reference qualification.
6. No task completion implies IEEE conformance or commercial-tool
   compatibility.

### Dependency order

The safest order is foundations first, then semantics, then integration and
qualification:

1. **Type/name foundations:** TS-01 → TS-02/TS-03, and TS-12 → TS-04; TS-05
   through TS-10 then narrow their conservative fallbacks. TS-11 follows
   TS-01, and TS-13 follows TS-01 and TS-12.
2. **Generation:** GEN-01 before widening solver domains; GEN-04 and GEN-10
   before claiming general connected generation.
3. **Execution/temporal:** EX-01 defines which suspensions are legal; TMP-01
   through TMP-04 define the timeline model before EX-02 through EX-04 extend
   continuations.
4. **Integration:** HDL-02 depends on TMP-01/TMP-03 and HDL-04. WEB tasks
   depend only on the native behavior they expose.
5. **Qualification:** QUAL tasks follow the features they compare. Candidate
   standard-surface tasks (STD-*) are independent backlog items unless a
   product requirement pulls them forward.

## 1. Type system, name resolution and elaboration

Sources: `docs/STATUS.md` (“What does not work yet” and “Elaboration”),
`docs/ARCHITECTURE.md` (“Remaining boundaries”),
`docs/ROADMAP.md` (M1 symbol-resolution item).

- [x] **TS-01 (M): Bind every value use in the type pass.** First of the four
  parts of the former "implement a full name-resolution pass" task; TS-11,
  TS-12 and TS-13 hold the rest of that scope. Together they resolve type,
  field, method, parameter, local, enumeral, static, imported and qualified
  names once, with scopes, instead of relying on distributed conservative
  lookups. This part gives each value use in method bodies, constraints and
  temporal and coverage expressions one binding from the shared model,
  including predefined names and the `it`, `index`, `result` and capture
  variables. **Done when:** `typing.rs` takes the declaration of each local,
  parameter, field, static and enumerand use from that binding instead of
  its own name-keyed scopes; every value use in the `tests/fixtures/` and
  `examples/` files that pass parsing and declaration checks is resolved,
  ambiguous or listed as unresolved with a reason; and differential tests
  show the bindings follow the interpreter's shadowing and lifetime rules.
  History from before the split follows. Design: [NAME_RESOLUTION.md](NAME_RESOLUTION.md). Wave 3 lands the
  shadow scope/binding model in `src/resolve.rs` with namespace, shadowing
  and ambiguity tests; it is not wired into checking or execution. Wave 5
  adds declaration-driven scope construction and cross-check tests for
  types, fields, statics and methods. Wave 35 makes `ResolveModel`
  multi-pass (`extend`, like chains, enumerands, type references) with
  `resolve_declared`, `resolve_member`, `resolve_enumerand(_in)`,
  `unresolved_type_references`, `duplicate_bindings`,
  `declared_type_names` and `resolve_type`. `check_declarations` in
  `src/check.rs` now takes its type universe and the E0201 duplicate
  check from the resolver; `tests/resolve.rs` (11 tests) includes a
  differential comparison against E0203 over the fixtures. Remaining:
  Wave 36 adds method scopes (parameters shadow fields), block-scoped
  locals, for-each `it`/named/index variables, for-to variables and
  extension-method scopes (`method_scopes`, `child_scopes`), with local
  variable types recorded as type references; `tests/resolve.rs` has 16
  tests. Remaining: value identifier uses are not recorded as references,
  imports, resolver-owned unresolved/ambiguous diagnostics, the checker's
  E0203 and typing lookups still run their own lookups (including
  enumeral lookups), and the elaboration and interpreter slices (4-6) of
  the design. Wave 37 lands slices 1-3: expression uses are recorded as
  references, imports become module scopes (`imports::Loaded.modules`,
  `ResolveModel::from_loaded`), and `check.rs`/`typing.rs` take the type
  universe and enumerals from the resolver (the resolver enumerand set now
  also covers extend-block and inline-type enumerals); `tests/resolve.rs`
  has 33 tests. Remaining: elaboration and interpreter binding ids
  (slices 4-6), resolver-owned unresolved/ambiguous diagnostics, value-use
  references are not consumed, keep/coverage/expect/typeof uses and the
  `numeric_type` base are not recorded. Wave 38 (slices 4a and 5a):
  `src/elab.rs` template category checks, bare `when` enumerand resolution
  and `typeof`/`typeof_item` member lookups use new `ResolveModel` queries
  (`type_underlying`, `type_is_enumerated`, `type_declared_as`,
  `type_has_enumerand`, `from_composed_fields`, `composed_field_type`),
  differentially tested; reference sites are now also recorded for keep,
  cover, expect/assume, typeof and `numeric_type`/type bases;
  `duplicate_type_diagnostics()` (E0201) feeds `check.rs`;
  `unknown_type_diagnostics()` (E0203) is proven equal to the checker's but
  not wired in; `Interp` holds a `ResolveModel` and `enumeral_index` uses
  `enumerand_ordinal`. `tests/resolve.rs` has 42 tests. Remaining: elab
  composed-type indices and template/interface/registry string lookups,
  about 170 name comparisons in `src/interp.rs`, unconsumed value-use
  references, no fallback removed yet, references are not recorded inside
  `when` views or temporal event paths, `actual_in_category` rebuilds a
  `ResolveModel` on every call, and extend-only enumerands now count as
  enumerated for template categories. Wave 39: template category checks
  build one model per elaboration or check, about 100 lookups in
  `src/interp.rs` (enumerand numbering, composed type, field, method,
  static field) go through `ResolveModel`, and references are recorded in
  `when` views, temporal event paths and `on` blocks. Remaining: the
  interpreter and the checker build separate `ResolveModel` instances, so
  they share no `BindingId` identity; event, method-layer, `when`-view
  family and static method registry lookups and the elaborator's
  composed-type, template and interface lookups still compare strings;
  slice 6 (fallback removal) has not started. Wave 40: one `ResolveModel`
  is built from the declarations and the same instance serves
  `check_declarations_with`, `elaborate_with` (which adds the composed layer
  and returns it in `Elaborated::names`), `check_types` and the
  interpreter, in the CLI and the browser sandbox. A composed member keeps
  the `BindingId` of its declaration, including inherited, `when`-view and
  template-instance copies. The separate enumeral and runtime models are
  gone, and the interpreter's enumerand searches and several method and
  event membership checks query the shared model. `tests/resolve.rs` has 49
  tests. All `.e` files under `tests/fixtures/`, `examples/` and
  `qualification/probes/` gave identical `parse`, `elab` and `run` output
  and exit codes (`--seed 7`, 2595 invocations) before and after.
  Wave 43 closes silent gaps: `E0740` (event path naming no declared
  event), `E0741` (ambiguous bare enumerand in an untyped `var` initializer
  or output argument) and `E0742` (repeated event without `is only`), all
  from the type pass over the shared model's composed types. The task stays
  open. Wave 50 moved the by-name declaration lookups for events, ports,
  static registries, templates, fields, method layers and inline
  enumerals to the shared model, and fixed list literals and
  `add`/`push`/`insert` arguments binding a shared enumerand to the first
  declaring type. The per-category table is in
  [NAME_RESOLUTION.md](NAME_RESOLUTION.md). The remaining work listed after
  wave 50 is divided as follows:
  - value-use references are recorded but not consumed by the type pass:
    TS-01;
  - unknown identifiers are reported when executed (`E0401`), and set
    literals, predefined-method arguments other than the list mutators and
    `keep` forms are not audited for shared enumerands: TS-11;
  - `elab.rs` composition and port checks and `check.rs` member scans
    compared names, and the `typeof()` field view and the per-file pass in
    `parser::parse` were separate models: TS-12, completed in wave 51;
  - the interpreter walks its own scope order for locals and fields, runtime
    storage and event identity are keyed by strings, and fallback removal
    (slice 6) is incomplete: TS-13.
  Completed in wave 52: `src/resolve/uses.rs` holds the locals of the
  running body under the interpreter's frame rules, and the type pass takes
  the binding of every value use from it and from the composed model,
  per receiver type, in place of its own name-keyed scopes.
  `typing::bind_value_uses` returns the table, including predefined names,
  `it`, `index`, `result`, captures, loop items and coverage sources.
  `tests/value_uses.rs` checks that every value use in the `tests/fixtures/`
  and `examples/` files that pass parsing and declaration checks is
  resolved, ambiguous or unresolved with a reason (names no declaration
  supplies are listed by file), and compares bindings with what the
  interpreter reads. A local stays bound after its block, as at run time, so
  a use that a declaration may or may not have reached is ambiguous.
  `parse`, `elab` and `run` output and exit codes over the `.e` files of
  `tests/fixtures/`, `examples/` and `qualification/probes/` were identical
  before and after (`--seed 7`, 2706 invocations).
- [x] **TS-11 (M): Diagnose unresolved and ambiguous names statically.**
  Report the failure cases listed in the Diagnostics section of
  [NAME_RESOLUTION.md](NAME_RESOLUTION.md) from the shared model: unresolved
  and ambiguous names, qualified members the named type does not declare,
  static/instance misuse, rejected duplicates and missing imports. Audit set
  literals, predefined-method arguments and `keep` forms for shared
  enumerands. **Depends:** TS-01. **Done when:** ambiguous and unresolved
  names have defined diagnostics with fixtures, including imported names
  resolved through module scopes; names that are not statically provable
  stay conservative; and the audited forms bind the same enumerand in the
  checker and at run time. Completed in wave 53. The type pass reports a
  value, method or `Type::` qualifier that nothing declares (`E0745`) and an
  instance member in a static body or a static field or method reached through
  an instance (`E0746`), so `check`, `elab` and `run` reject them, including
  in code that never runs. Qualified members the type does not declare
  (`E0307`), rejected duplicates (`E0201`, `E0206`) and missing imports
  (`E0205`) already had diagnostics. A shared enumerand with no type context
  is `E0741`, now also in a set value, `x in [x]` and an `in_table` tuple.
  Uses that cannot be proven wrong stay unreported: members of subtype views,
  receivers of unknown type, template bodies, `keep bind` and list-key words,
  members of the enclosing object inside `new .. with`, and predefined names
  and routines this stage does not implement (the lists in `src/typing.rs`,
  written from the implementation's own reading and not reference-checked).
  The audit found set literals, list membership and equality, `keep` forms,
  list literals passed to methods, `is_a_permutation`, keyed-list lookups and
  `in_table` rows reading the first declaring type's enumerand; the fixed
  forms are tested in `tests/name_diagnostics.rs`. Fixtures that held unknown
  names now expect `E0745` or `E0746`. `parse`, `elab` and `run --seed 7`
  output over the existing `.e` files of `tests/fixtures/`, `examples/` and
  `qualification/probes/` changed only for those fixtures.
- [x] **TS-12 (M): Resolve declaration and composition lookups through the
  shared model.** Replace the name comparisons in `elab.rs` composition
  (composed-type indices, `when`-view synthesis, template, interface,
  registry and port lookups) and in `check.rs` member, template and
  signature-source scans. Fold the `typeof()` field view and the per-file
  pass in `parser::parse` into the model. **Done when:** checking and
  elaboration take type, member, template, interface, static and port
  declarations from the shared model, no separate or temporary model
  remains, and existing diagnostics keep their codes and spans. Completed in
  wave 51. `ResolveModel` indexes declarations by name, each block's members
  and each declaration's module (`src/resolve/declarations.rs`), and indexes
  composed types while elaboration produces them. `check.rs`, `elab.rs`, the
  type pass, the coverage constant and schema code and the interpreter's
  static-call hint query it. `from_composed_fields` and the empty model of
  template conditions are gone. `parser::parse` returns the model its checks
  read (`ParseResult::names`, `ParseResult::elaborate`), and source bundles
  check against the module model of their loaded files. E0321 runs from the
  model's modules instead of once per parse. `parse`, `elab` and
  `run --seed 7` gave identical output and exit codes before and after over
  every `.e` file under `tests/fixtures/`, `examples/` and
  `qualification/probes/` (2706 invocations). Name matching that stays
  inside one member list or one composed type is not a declaration lookup and
  remains: duplicate detection (E0202, E0206, E0302, E0303, E0742) and the
  pairing of a `keep p.hdl_path() == ".."`, `pack_options()` or
  `per_inst_cover()` constraint with a port or field of the same block.
- [ ] **TS-13 (L): Run the interpreter on binding identities.** Use the
  binding chosen for each name for locals, fields, methods, events, ports and
  statics, key runtime member, static and event lookups by `BindingId` and
  instance, and remove the fallbacks (slices 5 and 6). **Depends:** TS-01,
  TS-12. **Done when:** the checker and runtime share the same binding model
  and binding decision for every name, the ad-hoc string resolution is gone,
  and the test matrix in [NAME_RESOLUTION.md](NAME_RESOLUTION.md) passes.
- [ ] **TS-02 (L) — Add typed IR and general inference.** Implement
  bidirectional and interprocedural inference for untyped parameters,
  locals, `evaluate`/`new` contexts and expression results. **Depends:** TS-01
  (inference attaches a type to the declaration behind each use, so it needs
  the value bindings, not the runtime adoption).
  **Done when:** inference is not limited to the currently supported context
  shapes and unknown kinds are exceptional rather than routine.
  Partly done in wave 53. `typing::infer_program` returns the inferred kind of
  each expression per composed receiver. An untyped parameter takes the kind
  every call of that method name supplies, through several methods. Members
  declared only in subtypes, `sys` and more builtin routines have kinds.
  Over the fixtures, examples and probes that parse, 1010 of 24562 typed
  expressions are still unknown. Remaining: the interpreter does not read the
  typed table, so untyped `evaluate`/`new` work only in the contexts it
  already resolves from declarations; parameters are not inferred when the
  program has ports or implemented interfaces, when callers disagree or when
  a call of that name has a receiver of unknown type; and casts, port and HDL
  values, events, `select`, the `covers`/`files`/`driver` objects and
  template value formals stay unknown.
- [ ] **TS-03 (L) — Complete flow-sensitive and operand narrowing.** Cover
  arbitrary joins, rebinding, loop-carried values, tested operands and
  pre-elaboration type-expression checks. **Depends:** TS-01 (narrowing facts
  must follow a binding and its lifetime instead of a spelled name), TS-02.
  **Done when:** guarded and unguarded paths agree with runtime binding
  lifetimes and ambiguous joins remain conservative without false positives.
- [ ] **TS-04 (M) — Implement full signature equivalence.** Compare interface
  requirements and composed extensions across aliases, symbolic/ranged
  bounds, substituted templates and conditional/template-only
  implementations. **Depends:** TS-02, TS-12 (the comparison looks up aliases,
  interfaces and implementing methods by name scans in `check.rs` and never
  reads a local or runtime binding). **Done when:** definite
  mismatches are diagnosed before execution and missing implementations no
  longer depend solely on the runtime E0414 path.
- [ ] **TS-05 (M) — Track set scalar domains and real membership.** Add
  full domain qualification, numeric-conversion rules and real-valued set
  membership. **Depends:** TS-02. **Done when:** set operations and
  membership are typed by domain and evaluated consistently.
- [ ] **TS-06 (L) — Complete numeric/custom-numeric type inference.** Bring
  custom numeric dispatch, static width/precision contexts and numeric
  conversions into the type lattice instead of leaving them conservative.
  **Depends:** TS-02. **Done when:** operator results and diagnostics follow
  the implemented precision rules for typed and inferred operands.
- [x] **TS-07 (M) — Revalidate dynamic subtype determinants.** Check every
  synthesized `when` view's determinant pairs against base fields, including
  base-typed instances matching live determinants. **Done when:** invalid or
  stale determinant combinations cannot select a view silently. The checker
  now permits subtype-only members on base-typed receivers, and runtime
  revalidates all determinant pairs on every access. Regression tests cover
  a base-typed instance whose determinant changes from `a` to `b`: the first
  qualified access succeeds, the second reports E0413.
- [x] **TS-08 (S) — Resolve bare static method-call policy.** Either
  implement bare calls in static scopes with receiver/namespace rules, or
  replace the current runtime/checker gap with a deliberate, documented
  diagnostic. **Done when:** only qualified calls are accepted by explicit
  design, or bare calls work with equivalent tests. Wave 10 keeps qualified
  calls as the explicit policy: a bare call that names a static method on
  another type reports E0401 with the required `Type::method` spelling.
- [ ] **TS-09 (L) — Generalize width, storage and constant resolution.**
  Support general storage narrowing, unresolved widths, enumerals in constant
  expressions, dynamic initialization and item-domain width proofs.
  **Depends:** TS-02, TS-06. **Done when:** schema/runtime resolution shares
  one model and unsupported storage produces a bounded diagnostic.
- [ ] **TS-10 (M) — Complete coverage option/domain typing.** Type every
  supported option and reject composite predicate operands with a precise
  diagnostic instead of an implementation-limit error. **Depends:** TS-02;
  coordinate with COV-02/COV-03. **Done when:** option typing and runtime
  domains agree for basic and derived items.

## 2. Front end and language surface

Sources: `docs/ROADMAP.md` (M1), `docs/ARCHITECTURE.md`
(“Remaining boundaries”), `docs/STATUS.md` (“Front end”).

- [x] **LANG-01 (L) — Evaluate MVL literals and finish numeral semantics.**
  Implement MVL literal values and the standard default-width behavior
  rather than tokenization-only support. **Done when:** arithmetic,
  diagnostics and HDL transport either preserve MVL semantics or reject them
  explicitly at a documented boundary.
  Wave 35 (for the documented profile only): new `src/numeral.rs`
  (`parse_based`, `MvlVector` reusing `hdl::Mvl`, `render`; the header
  records every implementation decision), `Value::Mvl` in `src/interp.rs`,
  parser diagnostics for bad based literals, codes E0500-E0507 (E0502 is
  reachable only by calling `parse_based` directly), and E0429 when an MVL
  vector is written to a simple port because the bridge is integer-only.
  Tests: `tests/numerals.rs` (13) and `tests/fixtures/numerals/` (7). The
  numeral decisions (default widths, X/Z extension, size overflow) await
  qualification. Gaps, owned by LANG-29 and HDL-03: only equality compares
  two vectors; no slice, concat or bitwise operators on vectors;
  `check.rs` types based literals as `int`; `uint(bits:N)` slots are not
  width-checked; vectors over 127 bits are only comparable and printable;
  the xezim bridge is integer-only.
- [x] **LANG-02 (M) — Parse escaped and indexed HDL paths.** Extend the
  current simple quoted-path handling without changing adjacent tick/numeral
  disambiguation. **Done when:** escaped/indexed forms round-trip through
  parser, runtime lookup and fixtures. Wave 1 preserves escaped/indexed path
  text through parsing, injected signal history and fixtures. Escaped names
  remain verbatim; full Verilog escape-termination semantics stay outside the
  declared subset.
- [x] **LANG-03 (L) — Complete clause 15 macro matching.** Implement the
  full match-expression grammar, `$1`–`$27` captures, repetition and category
  validation. **Done when:** whitespace, literals, non-terminals and
  categories follow one documented matcher rather than v1 approximations.
  Wave 36 (partial): `src/macros.rs` matches multi-token literals,
  `$1`-`$27` captures, repetition (`<kind,...>` and plural forms),
  longest-match with ordered alternatives and continuation, option
  preferring a match, and a bounded search; macro parameters are stored by
  slot (bug fix); `expand_macros_with_diagnostics` and E0520-E0524 are new.
  Tests: `tests/macro_matching.rs` (19), fixtures `macro_matching_ok` and
  `macro_matching_invalid`. Left open: category checking is token-shape
  only (no full expression or type grammars) and group repetition
  `( ... )*` is not implemented because no lawful source defines it. Both
  gaps stay owned by this task. Wave 39 (partial): `exp`, `type`, `action`,
  `struct_member` and `statement` captures must parse with the repository
  parser in that position, so a string no longer matches `<type>`; group
  repetition is a documented non-goal that reports E0820. Remaining:
  `block`, `file` and `cmd` captures (and unknown categories) are still
  checked by token shape only, as is a run that holds a nested macro
  invocation. Wave 40 completes the done-when: `block` is one `{ ... }`
  group whose contents parse as an action sequence, plural forms split into
  items the category accepts, and a capture holding a nested invocation is
  expanded (bounded, E0522) before its category judges it. `file`, `cmd` and
  unknown categories are a documented non-goal (E0821): no lawful source
  available to this repository defines their grammar. Group repetition stays
  a non-goal (E0820). The category in the definition header
  (`<name'category>`) does not restrict where an invocation is expanded,
  because the pass runs on tokens and the parser judges the result. The
  parser now lets the last action of a block omit `;` for `var`, `break`,
  `continue`, `print`, `do` and `+=`/`-=` too.
- [x] **LANG-04 (M) — Widen computed-macro bodies.** Support the remaining
  documented expression/statement forms or retain explicit decline
  behavior per definition. **Depends:** LANG-03. **Done when:** unsupported
  bodies decline deterministically and supported bodies have golden
  expansion fixtures. Wave 36 (partial): else-if chains and boolean
  `and`/`or`/`not` are accepted; method calls, `is a`, list expressions and
  arithmetic are still declined. Wave 39 completes the done-when: bodies
  accept integer arithmetic, list literals and indexing, and a fixed set of
  side-effect-free methods (such as `size`, `is_empty` and `to_string`);
  unknown methods, `is a`, sized literals, mixed kinds, out-of-range indexes
  and non-string results decline. Golden expansions are in
  `tests/fixtures/computed_macros/`. Category checking of the captures
  stays with LANG-03.
- [x] **LANG-05 (M) — Complete preprocessing composition.** Add rescanned /
  repeated substitution, backtick preprocessor names and cross-import
  include-order visibility while preserving deterministic per-file
  behavior. **Done when:** repeated substitution and imported directives
  have explicit ordering tests. Wave 5 completes cross-import state
  sharing: imported files contribute replacement rules and conditional
  flags before the importing file is parsed. Tests cover repeated
  substitution, cycle/depth bounds, backtick names and CLI import order.
- [ ] **LANG-06 (L) — Model the literal `global` struct.** Implement global
  storage and path-less `global` name resolution, including the restrictions
  on static members and extensions. **Depends:** TS-01 (`global` is the last
  step of the bare-name lookup order, so value uses must bind through the
  model first). **Done when:**
  `global` is a real object, not only a recorded name-resolution ordering.
- [ ] **LANG-07 (L) — Complete template composition.** Validate actual
  categories where required, support template `when` instances, allow the
  full supported extension-member set and propagate applied extensions to
  subtype views. **Depends:** TS-04, TS-12 (the work sits in `elab.rs` template
  matching and `when`-view synthesis, whose lookups TS-12 moves to the
  model). **Done when:** substitution,
  extension matching and `when` composition agree across nested templates.
- [x] **LANG-08 (M) — Implement full string-match patterns.** Support the
  standard meta-character and `/.../` pattern forms currently rejected by
  E0410. **Done when:** matching semantics and invalid patterns have
  independently authored fixtures. Wave 26 implements native and AWK-style
  patterns in `src/string_match.rs` with a linear-time (Thompson NFA)
  matcher; malformed patterns and unpinned forms report E0410. The
  semantics are independently authored and not reference-qualified. Wave
  27 adds the `$0`–`$N` match captures (LANG-18).
- [x] **LANG-09 (S) — Enforce `list_ptr==` type checks.** Remove the current
  fallback that skips the same-type check when an element type is unknown.
  **Done when:** identity comparison is type-checked or rejected, never
  silently accepted. Wave 5 requires both element types to be known and
  equal; unknown creation-site types now report E0411.
- [ ] **LANG-10 (L) — Widen numeric storage and precision.** Support storage
  beyond the i128 model and numeric widths beyond the implemented static
  precision contexts without overflow panics. **Depends:** TS-06. **Done
  when:** width/overflow/signedness behavior is explicit across interpreter,
  solver and HDL boundaries.
- [ ] **LANG-11 (L) — Complete the Part 2 predefined routine library.**
  Replace the remaining E0405/E0419 fallbacks with implemented routines and
  retain honest stubs only for separately listed candidate features. **Done
  when:** a source-derived inventory of predefined names has no unclassified
  stubs and each implemented routine has semantic fixtures. Wave 36
  (partial): `files.*` queries `file_exists`, `is_dir`, `is_regular`,
  `is_link`, `is_readable`, `is_writable`, `file_size` and `file_extension`
  are implemented (`files_query` in `src/builtins.rs`, `call_files_method`
  in `src/interp.rs`; `tests/files_routines.rs`). Mutating names
  (`add_file_type`, `file_age`, `file_append`, `file_copy`, `file_delete`,
  `file_rename`, `get_file_type`, `new_temp_file`, `write_string_list`)
  report E0540 as a non-goal; that is the owner's decision, and the name
  list and semantics were written from recollection, so a lawful source
  must confirm them before the non-goal claim is relied on. Unclassified
  E0405 fallbacks remain: more `files.*` names, `table_manager`/`table`/
  `table_row` methods, list pseudo-methods (`slice`, `random_value`, `lsb`,
  `to_string`, `merge`) and set pseudo-methods (`is_empty`, `copy`,
  `get_ranges`, `contains`, `is_subset`).
- [ ] **LANG-12 (M) — Implement declared-type range modifiers.** Support the
  remaining range-modifier forms used by type and `set_of_values` paths.
  **Depends:** TS-02. **Done when:** declared ranges affect typing,
  generation and membership consistently.
- [x] **LANG-13 (M) — Complete inline sequence and event-port behavior.**
  Enforce `keeping` blocks for inline `do`, and model event-port MVL edges
  and bind connections beyond `hdl_path` sampling. **Done when:** sequence
  constraints and event-port bindings have positive and negative fixtures.
  Wave 29: an inline `do ... keeping` block resolves `it.f`, `.f` (parsed
  as `it.f`) and bare item fields, and snapshots outer names; constraining
  the whole `it` reports E0402. Event ports joined by `keep bind` share
  occurrences. Event-port edges sample a 9-state MVL value with
  rise/fall/change/any_change rules, and an integer read of X reports
  E0408; both rules are implementation decisions, not reference-checked.
  A port named without `$` now fires `p$`. Tests:
  `tests/inline_do_and_event_ports.rs`,
  `tests/fixtures/inline-do-keeping/` and
  `tests/fixtures/event-port-binding/`. Remaining: simple-port value
  sharing and double occurrences (LANG-20), MVL reads through the real
  xezim bridge (HDL-03; wave 40 samples X/Z through the bridge's vector read),
  and fields of the started MAIN sequence (GEN-17).
- [x] **LANG-14 (M) — Implement unit/port binding routines.** Cover
  `rerun`, `do_bind_unit`, `connect` and `remap_hdl_path`, including lifecycle
  and error behavior. **Done when:** no listed name remains an unexplained
  E0419 stub. Wave 28: `rerun()`, `do_bind_unit()` and `remap_hdl_path()`
  run with lifecycle checks; calling a binding/lifecycle routine outside
  its legal phase reports E0420. `p.connect(q)` reports a precise E0402
  because method ports are not modelled (LANG-19). The four names left
  `UNIMPLEMENTED_2019`. Tests: `tests/unit_binding.rs`,
  `tests/fixtures/unit-binding/` and the `port_remap_tests` module.
- [x] **LANG-15 (M) — Implement check, objection and recording routines.**
  Replace no-op `raise_objection`/`drop_objection` and ignored `set_check`
  behavior, then implement `set_check_by_name` and `flush_log_file`.
  **Done when:** run control, check effects and log flushing have observable
  tested semantics. Wave 26 implements a conservative subset: named
  `check <name> that`, one count per failing check, `set_check` (native
  message match, optional root unit) and `set_check_by_name` (exact name)
  rules where the last matching rule wins, the ERROR/ERROR_CONTINUE/
  ERROR_BREAK_RUN/WARNING/IGNORE effects with `RunResult::dut_warnings`, a
  run-wide `TEST_DONE` objection count whose final drop ends TCM
  scheduling, and `files.flush_log_file()`. Unconfirmed against a reference:
  whether `ERROR` halts the run (it continues here); `ERROR_AUTOMATIC`
  reports E0419; per-unit objection counters and drain time are not
  modelled; a flush is recorded only in `RunResult::log_flushes`; expect-rule
  and coverage `illegal` failures are not routed through `set_check` rules.
- [x] **LANG-16 (M) — Implement remaining coverage/configuration routines.**
  Cover `set_per_inst_for_struct`, `set_unicov_hier`,
  `set_cross_instance_collection` and `get_top_size_items`. **Depends:**
  COV-07. **Done when:** hierarchy configuration is stored, queried and
  reflected in reports. Wave 29: the four `covers.*` routines store
  `CoverageHierarchy` on `RunResult::runtime_config.coverage_hierarchy`,
  cross-instance aggregates appear in `TypeCoverage::cross_instance`, and
  `run --coverage` prints them. All four left `UNIMPLEMENTED_2019`. The
  semantics are implementation decisions documented in
  [../docs/RUNTIME_CONFIG.md](../docs/RUNTIME_CONFIG.md), not
  reference-checked; aggregates cover basic items only and the browser
  JSON does not carry them. Tests: `tests/coverage_hierarchy.rs`,
  `tests/fixtures/coverage-hierarchy/`.
- [ ] **LANG-17 (S) — Implement `swap` and annotation element/definition
  calls.** Cover `swap`, `get_attached_annotation`,
  `get_attached_annotations_list`, `get_definition_element` and
  `is_applicable`. **Done when:** these names return real values or precise
  type/argument diagnostics rather than E0419. Wave 26 completes the four
  clause 35.4 calls: `is_applicable` returns the default TRUE and the
  others report precise E0402 argument/receiver diagnostics; all four left
  `UNIMPLEMENTED_2019`. `swap` remains E0419 pending a lawful clause 19.1
  signature/semantics source.
- [x] **LANG-18 (S) — Implement string-match captures.** Set the `$0`–`$N`
  variables after a successful `~` match (clause 4.12). **Depends:**
  LANG-08. **Done when:** captures are set and read with fixtures. Wave 27:
  the lexer reads `$` plus digits as an identifier, the matcher in
  `src/string_match.rs` records capture groups (Pike VM save slots), and a
  successful match stores them for later reads; `$N` types as `string` and
  assigning to it reports E0402. Fixtures:
  `tests/fixtures/string-match/captures.*` and `assign-capture.*`. The
  semantics are independently authored and not reference-qualified.
- [x] **LANG-19 (M): Model method ports and `connect()`.** `method_port`
  and `method_type` declarations are neither parsed nor modelled, so
  `p.connect(q)` can only report E0402 (found by LANG-14). **Depends:**
  LANG-14. **Done when:** method-port declarations parse and type-check,
  `connect()` binds compatible ports with lifecycle checks, and calls
  through a bound port have positive and negative fixtures.
  Wave 33: `method_type` and `method_port` declarations parse
  (`DeclarationKind::MethodType`), elaboration checks them (E0430),
  `connect()` joins an `out` port to an `in` port of the same
  `method_type` (`connect_method_ports`), and `p$(args)` calls through a
  connected port. Direction, type and target conflicts and calls through
  an unconnected `out` port report E0431 at run time; `do_bind_unit`
  rejects method ports with E0402. Fixtures:
  `tests/fixtures/method-ports/`, `tests/method_ports.rs` and
  `tests/fixtures/unit-binding/connect.expected`. These rules are
  implementation decisions awaiting qualification. Remaining: LANG-27
  (done in wave 34).
- [x] **LANG-20 (M): Share values across bound simple ports.** Simple
  ports joined by `keep bind` without an `hdl_path()` do not share values,
  and two bound event ports that both have HDL paths fire twice per edge
  (found by LANG-13). **Depends:** LANG-13. **Done when:** a write through
  one bound simple port is read through the other, a bound event-port pair
  with two HDL paths fires once per edge, and both have fixtures. Wave 30:
  a bound simple-port set reads and writes one value source
  (`simple_port_source` in `src/interp.rs`): the set's single
  `hdl_path()` if it has one, else an interpreter-held value shared by
  every member. A bound event-port set occurs once per sampling pass
  (`bound_event_partners`). Two different `hdl_path()`s in one bound set,
  or an event port bound into a simple port's set, report the new E0427
  on access. These rules are implementation decisions awaiting
  qualification. Tests: `tests/bound_port_values.rs`,
  `tests/fixtures/bound-port-values/`. Remaining: port direction and
  element type (LANG-22) and `remap_hdl_path()` in event-port sampling
  (LANG-23).
- [x] **LANG-21 (S): Parse mixed set literals outside `select`.** A set
  literal that mixes values and ranges, such as `x in [3, 7 .. 9]`, reports
  E0107 in `keep` and action expressions, although `select` choices accept
  the form (found by GEN-06). **Done when:** mixed set literals parse and
  evaluate in membership tests and constraints, with fixtures for both.
  Wave 30: `InSetExpr::Union` in `src/ast.rs` holds the value runs and
  ranges of a mixed literal, parsed by `Parser::parse_set_items`. Typing,
  evaluation, `for each`, domain narrowing, range-generated-field sets,
  solver membership (`translate_membership` in `src/solve.rs`) and
  coverage ignore/illegal effects handle it. Tests: `tests/mixed_sets.rs`,
  `tests/fixtures/mixed-sets/`,
  `tests/fixtures/coverage-effects/mixed-set-ignore.*` and
  `tests/parser.rs`. Remaining checks and narrowing moved to LANG-24;
  `select` still has its own choice parser.
- [x] **LANG-22 (M): Keep port direction and element type in
  elaboration.** Elaborated simple ports carry neither their direction
  (`in`/`out`/`inout`) nor their element type, so bound port sets are not
  checked for compatible directions or element types and values are not
  converted on access (found by LANG-20). **Depends:** LANG-20. **Done
  when:** both properties survive elaboration, bindings and accesses that
  violate the clause 9 direction or type rules report diagnostics, and
  each rule has positive and negative fixtures.
  Wave 33: `PortInfo` keeps the direction and the element type
  (`port_info`, `element_name` in `src/elab.rs`). A write to an `in`
  port and more than one `out` driver in a bound set report E0428; an
  element-type mismatch in a bound set and a wrongly typed write report
  E0429; values are converted on read and write; `do_bind_unit` applies
  the same checks. Fixtures: `tests/fixtures/bound-port-values/`
  (`port-types`, `write-in-port`, `two-out-ports`, `element-mismatch`,
  `write-wrong-type`) and `tests/fixtures/unit-binding/do_bind_unit_types.*`
  and `do_bind_unit_drivers.*`. These rules are implementation decisions
  awaiting qualification. Remaining: LANG-26 (done in wave 34).
- [x] **LANG-23 (S): Apply `remap_hdl_path()` to event-port sampling.**
  Event-port edge sampling reads the declared `hdl_path()` and ignores a
  path changed by `remap_hdl_path()` (found by LANG-20). **Depends:**
  LANG-14. **Done when:** a remapped event port samples the new path, with
  a fixture. Wave 31: `collect_bound_event_ports` in `src/interp.rs`
  resolves each port through `instance_hdl_path(owner, name)`, so sampling
  uses the remapped path; the E0427 conflict check already used effective
  paths. This is an implementation decision awaiting qualification. Tests:
  `tests/event_port_remap.rs`, `tests/fixtures/event-port-remap/`.
- [x] **LANG-24 (S): Finish mixed set literal checks.** A mixed set literal
  whose parts name enumerands of different enumerated types is not
  rejected at runtime, and list-size constraints with a mixed set do not
  narrow the size domain (found by LANG-21). **Depends:** LANG-21. **Done
  when:** cross-type unions report a diagnostic and mixed-set list-size
  constraints narrow like a pure range, each with a fixture. Wave 31:
  `check_set_enum_types` in `src/typing.rs` reports E0223 for a set
  literal that names enumerands of two enumerated types (ambiguous
  enumerand names are skipped). `GenerationDomains::list_lengths` holds an
  interval set, `narrow_membership_domain` narrows it through any constant
  set literal, and `list_length_candidates` replaces `intersect_domain`.
  Fixtures: `tests/fixtures/mixed-sets/cross-enum.*` and `list-size.*`.
  Remaining: member-path values (LANG-25).
- [x] **LANG-25 (S): Check enumerated member paths in set literals.**
  `check_set_enum_types` checks only bare enumerand names, so a set
  literal that mixes a member path such as `x.c` of one enumerated type
  with enumerands of another is not rejected (found by LANG-24).
  **Depends:** LANG-24. **Done when:** set parts typed by member paths
  join the enumerated-type check, with a fixture. Wave 32:
  `check_set_enum_types` in `src/typing.rs` also uses the declared types
  of field, qualified, list-item and method-call paths, rolling back any
  duplicate diagnostics from the trial typing. Fixture:
  `tests/fixtures/mixed-sets/cross-enum.*` (extended). Compound parts
  (ternary, `as` casts) are deliberately skipped.

- [x] **LANG-26 (M): Check bound port sets at elaboration.** The
  direction and element-type rules of LANG-22 run on access and in
  `do_bind_unit`, not when `keep bind` is elaborated, and event ports
  have no direction rules (found by LANG-22). **Depends:** LANG-22.
  **Done when:** `keep bind` sets with a second `out` port or mismatched
  element types report at elaboration, event-port direction rules are
  decided and enforced or documented, each with a fixture.
  Wave 34: `check_bound_port_sets` in `src/elab.rs` follows the
  transitive `keep bind` closure and reports E0429 (element mismatch) and
  E0428 (more than one `out` port); event ports follow the same one-out
  rule and `do_bind_unit` rejects two `out` event ports with E0428.
  Fixtures: `tests/fixtures/bound-port-elab/`,
  `tests/fixtures/unit-binding/do_bind_unit_event_drivers.*`; test
  `bound_port_elaboration_fixtures` in `tests/bound_port_values.rs`
  (`E1647_BLESS=1` rewrites expectations). The event-port one-out rule is
  an implementation decision awaiting qualification. Remaining: LANG-28.
- [x] **LANG-27 (M): Finish method-port checks.** `keep bind(p, q)` on
  method ports is not rejected, call arguments through a method port are
  not type-checked statically, and `method_type` carries no annotations
  (found by LANG-19). **Depends:** LANG-19. **Done when:** `keep bind` on
  method ports reports a diagnostic, argument types and counts are
  checked against the `method_type` before run time, and `method_type`
  annotations parse, each with a fixture.
  Wave 34: `keep bind` on method ports reports E0430 at elaboration;
  `src/typing.rs` checks `p$(args)` against the `method_type` (E0220
  argument type, E0431 count) when the receiver type is known;
  `@name(...)` annotations before `method_type` parse. Fixtures:
  `tests/fixtures/method-ports/{static-bind,typing-call,annotated}.*`;
  tests `method_port_call_typing_errors` and
  `method_type_accepts_annotations`. `keep bind` is detected only for
  plain identifiers of the same type, and `annotated.e` uses an
  undeclared annotation type.
- [x] **LANG-28 (S): Finish bound port set checks.** The mixed simple and
  event set rule (E0427) still reports only on access, `emit` on an `in`
  event port is not checked, and sets that span `keep bind` and
  `do_bind_unit` are checked on access (found by LANG-26). **Depends:**
  LANG-26. **Done when:** each of the three reports at elaboration or
  `do_bind_unit` time, or is documented as deliberate, with a fixture.
  Wave 35: a mixed simple/event bound set reports E0427 at elaboration
  (`check_bound_port_sets`; fixture `bound-port-elab/mixed-kinds`);
  `check_whole_bound_set` runs after `do_bind_unit` (E0427, E0428, E0429)
  and undoes the new edges on failure; `emit` on an `in` event port is
  deliberately allowed and documented (fixture
  `unit-binding/emit_in_event_port`). The mixed-set rule and the `emit`
  decision await qualification.
- [x] **LANG-29 (M): Finish MVL vector operators, typing and wide
  vectors.** Vector values support only equality; there are no slice,
  concatenation, bitwise or reduction operators, `check.rs` types based
  literals as `int`, `uint(bits:N)` slots are not width-checked against a
  vector's size, and vectors over 127 bits are only comparable and
  printable (found by LANG-01). **Depends:** LANG-01. **Done when:** the
  supported vector operators and static typing are implemented or each
  reports a specific diagnostic, widths are checked on store, and wide
  vectors have a documented representation, each with a fixture. Transport
  to the HDL bridge stays with HDL-03. Wave 39 (partial): bitwise, shift,
  slice, index and concatenation operators, the static type `Ty::Mvl`, wide
  vectors and store width checks (E0780-E0784; the rules are in the
  `src/numeral.rs` header, with fixtures in `tests/fixtures/numerals/`).
  Wave 40: reduction operators are a documented non-goal (E0860); every
  vector store path, including `add()` and `as_a`, checks the width; a
  `bits:` size may be any constant expression (E0861 otherwise), and a
  literal that cannot fit is also reported before the run; a named numeric
  type takes a known vector; comparison with an `int` is documented as
  unsigned; `typeof` of a literal with logic letters is E0862 (one without
  them is an `int`); and assigning a bit or slice is E0863.

## 3. Constraints and generation

Sources: `docs/STATUS.md` (“Randomization”), `docs/ROADMAP.md` (M2),
`docs/ARCHITECTURE.md` (“Remaining boundaries”), `src/solve.rs` module
limits.

- [x] **GEN-01 (M) — Align solver and interpreter integer semantics.** Match
  precision, signedness, truncation and overflow behavior in the constraint
  IR. **Done when:** exhaustive small-domain tests show identical solution
  sets for supported shapes and deliberate fallback otherwise. Wave 3 adds
  a precision-safety analysis: non-joint generation falls back to rejection
  sampling when 32-bit wrapping could change the mathematical answer.
  Wave 7 adds a bounded exhaustive joint-candidate search (262,144
  assignments) that validates wrapped semantics through the interpreter's
  own generation path, with a joint wrapped-arithmetic regression fixture.
  Large-domain joint Unsat parity and seed-for-seed solution-set
  equivalence remain open. Wave 35: `translate` in `src/solve.rs`
  declines a constraint when a possibly-unsigned operand shares a
  comparison with a possibly-negative one (the interpreter treats any
  unsigned operand as unsigned 32-bit wrap), `translate_with_signed`
  takes the signed bindings, and the interpreter's joint search passes
  them. `tests/solve_semantics.rs` adds 10 tests including a 432-predicate
  sweep comparing solver and interpreter; three tests in `tests/solve.rs`
  were adjusted for the new declination. Remaining: large-domain joint
  Unsat parity, seed-for-seed equivalence, the conservative declination
  slows some shapes, and the
  `solver-pumpkin` path is unexercised in this environment. Wave 45: tests
  compare `Auto`, `Enumerate` and `Pumpkin` (with the feature, run locally
  and by CI) and the propagation search with the interpreter or each other
  point by point over small domains. Large domains: a solver `Unsat` over
  the 31-bit domain of an unsized `int`/`uint` was reported as
  unsatisfiable although the 32-bit type had solutions; it is now reported
  only when nothing can wrap and it holds over the full type. A selected
  `when` view committed solver values without checking wrapped arithmetic.
  A joint solve too large to search no longer claims "unsatisfiable".
  Solution sets agree across backends; which solution a seed picks does
  not, and nothing requires it to.
- [x] **GEN-02 (L) — Widen domains and add global constraints.** Remove the
  current capped-domain/product restrictions for supported linear and
  polynomial problems and add global constraint forms. **Depends:** GEN-01.
  **Done when:** wide problems either solve within documented resource
  bounds or fall back without changing semantics. Wave 45 (still open):
  `keep {a; b; c}.all_different(it)` over fields and literals decomposes
  into pairwise disequalities, and `keep <list>.all_different(it)` draws
  distinct scalar items. A wide problem that is not precision-safe now gets
  solver candidates, which the interpreter checks, after 100 failed samples.
  Resource bounds: 1000 samples, 200,000 search candidates, a 2^20
  enumeration product, 64 disjunction branches, total degree 4 and 64
  `all_different` items. Wave 47: `keep <list>.sum(it) <op> <constant>`
  and `keep <list>.is_a_permutation({..})` over integer constants generate
  by construction and are then checked. Wide polynomial problems use the
  search budget above and otherwise sample, ending in E0407 rather than a
  changed meaning. Sums and permutations that depend on other fields are
  only checked.
- [x] **GEN-03 (L) — Generalize division and modulo.** Extend beyond bounded
  quotient/remainder shapes to general divisor expressions and negative
  operands. **Depends:** GEN-01. **Done when:** truncating-division
  semantics are preserved and zero divisors/unsupported shapes are honest.
  Wave 45: comparisons with any divisor expression and operands of either
  sign translate to `BoolNode::Arithmetic`, evaluated by the enumeration and
  search backends (Pumpkin declines it, so `Auto` uses them). A candidate
  that divides by zero is rejected instead of aborting generation with
  E0403; a constant zero divisor still reports E0403. Declined, and left to
  sampling: a possibly zero divisor inside a disjunction, arithmetic that
  could leave 32 bits, and a negative value beside an unsigned operand.
  Tests: `general_divisors_agree_point_by_point` and
  `generation_avoids_zero_divisors_and_reports_constant_ones` in
  `tests/solve_semantics.rs`. Wide domains are bounded by GEN-02's budgets.
- [x] **GEN-04 (L) — Implement full connected field sets.** Replace the
  depth-two `gen <obj>` path rebasing with complete CFS construction and
  enforcement. **Depends:** GEN-01. **Done when:** arbitrary supported paths,
  sibling scopes and whole-object equalities participate in generation.
  Wave 45: `gen` of a struct path of any depth solves under
  every enclosing instance's constraints over that path, rebased one field
  at a time with sibling and parent values as literals, then checks each as
  written and regenerates (32 attempts, then E0407). Before, a constraint
  reading a sibling (`keep p.v < q.v` on `gen x.p`) was silently ignored.
  Wave 47: integer leaves of sibling sub-objects are solved jointly with
  the parent's integer fields and the sub-objects' constraints, paths into
  sub-objects join independently active `when` views, and whole-object
  equalities (`keep p == q`, also on a `gen` path) bind one object. Limits:
  depth 8; Boolean, enumeral and list leaves are only sampled and checked.
  Tests: `tests/connected_paths.rs`.
- [x] **GEN-05 (M) — Complete soft-constraint policy.** Honor individual
  soft priorities and select compatible subsets instead of relaxing all soft
  constraints together. **Done when:** priority ordering and conflicting
  soft groups have deterministic seeded fixtures. Wave 26: later-declared
  soft constraints win, and each generation site keeps the best satisfiable
  subset by priority. Selection is exact for up to 5 soft constraints per
  site; beyond that the earlier ones are grouped and kept or dropped
  together (bound: 33 passes per site, 32 subsets plus a hard-only pass).
  The priority rule is an assumption pending reference-simulator
  confirmation.
- [x] **GEN-06 (M) — Complete `select` generation semantics.** Parse and
  evaluate the full choice-expression grammar, action-position `select`,
  and soft-order interactions. **Depends:** GEN-05. **Done when:**
  unevaluable choices no longer leave fields silently unwidened and action
  `select` has defined runtime behavior. Wave 29: choices accept values,
  range lists, `min`, `max`, `edges`, `others`, `normal` and `pass`, draw
  within the field's legal range and redraw on each attempt. A `select`
  ranks below the other soft constraints, and an action-position `select`
  evaluates at runtime. Unevaluable choices, bad weights and unsupported
  field types report E0426. The ranking is an implementation decision
  awaiting reference qualification. Tests: `tests/select_generation.rs`,
  `tests/fixtures/select-generation/`. Remaining: `min`/`max`/`others`
  ignore constraints that relate several fields (GEN-04), fields with more
  than 4096 legal ranges skip the predicate scan (a resource bound under
  GEN-02), and mixed set literals outside `select` (LANG-21).
- [x] **GEN-07 (M) — Make all constraint forms gate generation.** Enforce
  `keep bind`, `hdl_path()` and `delayed()` constraints or explicitly
  diagnose why a form cannot participate. **Done when:** no parsed `keep`
  form is silently ignored by `gen`. Wave 27 classifies every `keep` as a
  value constraint (gates `gen`), a recorded binding/attribute (port
  `hdl_path()`, event-port `edge()`, `pack_options()`/`per_inst_cover()`,
  `keep bind` between the unit's own ports or to `empty`) or unsupported.
  Unsupported forms report E0424 at run start: any other `keep bind`,
  `delayed()`, unit `hdl_path()`, non-event `edge()` and attribute calls
  mixed into larger expressions. Harness: `tests/keep_forms.rs`; fixtures:
  `tests/fixtures/keep-forms/`. Value constraints on unit types below `sys`
  still gate nothing because those unit instances are not generated; that
  gap moved to GEN-13.
- [x] **GEN-08 (M) — Complete `chosen_from` participation.** Support target
  constraints, including pointer-equality forms currently reporting E0402,
  and integrate the target with the generation field set. **Depends:**
  GEN-04. **Done when:** target and co-constraints are solved together
  rather than by post-filtering only. Wave 47: after 100 failed attempts,
  or at once when an equality binds another field to the target, the
  element is chosen first and the other fields are solved around it;
  pointer comparisons on the target are evaluated instead of reporting
  E0402. A list drawn by the same `gen` is only filtered. Tests:
  `tests/chosen_from.rs`.
- [x] **GEN-09 (M) — Widen range-generated-field reduced sets.** Handle the
  constraint shapes currently rejected with E0317. **Depends:** GEN-02.
  **Done when:** supported reduced-set algebra and fallback behavior are
  explicitly tested. Wave 47: `not` and same-field implications join the
  interval algebra, conjunctions over several fields are split, and other
  single-field shapes are evaluated over types of at most 65536 values.
  E0317 remains for relations between two range-generated fields, wider
  types under those shapes, and `select` or bitwise operators. Tests:
  `tests/range_generated.rs`.
- [x] **GEN-10 (M) — Enforce enclosing `when`-block constraints.** Apply the
  selected view's enclosing constraints in addition to determinant fields.
  **Done when:** branch selection cannot bypass a constraint attached to the
  enclosing type. Wave 27: `instance_constraints` and
  `view_field_holds_object` in `src/interp.rs` add the active views'
  constraints (nested views included) to explicit `gen p`, `gen o.p`,
  scalar `gen` and `chosen_from` co-constraints; views that the generated
  field determines are skipped. Fixtures:
  `tests/fixtures/execution-integration/dynamic-when-enclosing-constraints.*`,
  `-unsat.e` (E0407) and `dynamic-when-enclosing-view-fields.e` (not run
  under `solver-pumpkin`, see GEN-14). Remaining gaps: GEN-14 and GEN-15.
- [x] **GEN-11 (M) — Generalize joint generation.** Remove or raise the
  current eight-slot/four-guard restrictions where semantics permit, keeping
  resource limits explicit and deterministic. **Depends:** GEN-02,
  GEN-04. **Done when:** larger joint problems solve or report a documented
  resource bound rather than silently changing generation strategy. Wave 47:
  the joint solve allows 64 slots (was 8) and 8 generated fields (was 3)
  per index and 8 guard splits (was 4). A coupling constraint past a bound
  reports E0980, and a solve past the backend limits now tries the
  200,000-candidate search and then reports E0407 naming the budget instead
  of falling back. Unsupported shapes, as opposed to sizes, still fall back.
  Tests: `tests/joint_bounds.rs`.
- [x] **GEN-12 (L) — Support temporal constraints in generation.** Translate
  and solve temporal `keep` obligations instead of leaving them outside the
  solver. **Depends:** TMP-01, GEN-02. **Done when:** temporal obligations
  participate in generation or produce a precise unsupported diagnostic.
  Wave 48 takes the diagnostic branch: a `keep` or `do ... keeping`
  constraint holding a temporal expression (event sampling, `cycle`,
  `true()`, `rise`/`fall`/`change`, `delay`, `eventually`, `detach`, `fail`,
  `exec` or a `{a; b}` sequence) reports `E0743`
  (`tests/temporal_constraints.rs`). No temporal obligation is solved.
- [x] **GEN-13 (M): Generate unit instances below `sys`.** Child units are
  instantiated but not generated, so the value constraints of their unit
  types gate nothing (found by GEN-07). **Done when:** child-unit fields are
  generated under their type's constraints, or each ignored constraint
  reports a diagnostic, with positive and Unsat fixtures. Wave 29:
  `gen_object` detects `is instance` fields (`Field::is_instance`) and
  `gen_unit_tree` generates the parent, then each child. Parent constraints
  that reach into a child are rebased onto the child and re-checked; the
  tree retries up to 32 times (`UNIT_TREE_ATTEMPTS`) before E0407. Tests:
  `tests/unit_generation.rs`, `tests/fixtures/unit-gen/`. The parent is
  solved before its children, so a child cannot constrain its parent
  (GEN-04); other residual gaps moved to GEN-17.
- [x] **GEN-14 (S): Seed Pumpkin sub-object solves per attempt.** Under
  `solver-pumpkin`, an enclosing `keep p.v == 3` on a sub-object field gives
  E0407, likely because `try_solve_fields` reuses the fixed run seed, so a
  whole-object `gen` cannot retry the sub-object (found by GEN-10).
  **Done when:** `dynamic-when-enclosing-view-fields.e` passes in the
  `solver-pumpkin` build and its `cfg(not(feature = "solver-pumpkin"))`
  gate is removed. Wave 28: `try_solve_fields` keeps the run seed for the
  first solve and derives later seeds from the run seed and a per-run solve
  count (`next_solve_seed` in `src/interp.rs`). The gate on
  `sibling_view_struct_fields_keep_their_own_enclosing_constraints` in
  `tests/execution_integration.rs` is removed. Pumpkin-build values for
  later solves change; the joint sibling solve still uses the run seed.
- [x] **GEN-15 (M): Include nested-view keeps in the joint sibling solve.**
  The joint sibling solve does not collect `keep` constraints from nested
  `when` views (found by GEN-10). **Depends:** GEN-04. **Done when:**
  nested-view constraints join the joint problem, with a fixture where
  skipping them would produce an illegal value or a missed Unsat. Wave 30:
  `solve_active_siblings` in `src/interp.rs` adds each active nested view
  as a joint scope, and the nested views' determinants join the selector
  set. Fixtures:
  `tests/fixtures/execution-integration/dynamic-when-nested-sibling-keeps.e`
  and `-unsat.e` (test
  `nested_view_keeps_make_the_joint_sibling_problem_unsat`). Remaining:
  nested views decided by sibling fields and views over range-generated
  fields (GEN-04), the joint slot/guard caps (GEN-11), and the joint
  solve's fixed run seed (GEN-20). Wave 36: `==` and `!=` now translate
  for `+`, `-` and `*` shapes under a safe-difference rule (the
  432-predicate sweep passes). Still open: large-domain joint Unsat parity,
  seed-for-seed equivalence and the `solver-pumpkin` path, which was not
  exercised.
- [x] **GEN-16 (M): Close native E0407 fallbacks found by generation
  summaries.** QUAL-07 found native rejection-sampling E0407 failures on
  some seeds for 6-bit integer relations with the default build's `auto`
  solver (no Pumpkin backend), 8-bit relations beyond the enumeration cap
  without Pumpkin, and a list-size constraint in the same struct as 6-bit
  relations with every solver selection. **Depends:** GEN-01, GEN-02.
  **Done when:** these shapes solve for every seed in a fixture sweep or
  report a documented resource bound, and the qualification summary cases
  no longer need to avoid them. Wave 36 (default build only; the Pumpkin
  backend was not exercised): when the backend returns Unsupported,
  `solve_by_search` runs a seeded depth-first search with linear bounds
  propagation under a 200,000-candidate budget, and `translate_partial`
  applies after 100 rejection attempts. Both limits are heuristics chosen
  by the implementer, not derived from a source. The
  `generation-hard-summary` qualification fixture changed (marker
  `wide_relations=20`; `qualification/cases.json`,
  `qualification/README.md`). Tests: `tests/generation_fallbacks.rs`.
- [x] **GEN-17 (M): Generate the remaining instantiated objects.** Unit
  generation skips child units and fields declared only in `when`
  subtypes, rebased parent constraints do not turn enumerated parent
  values into literals, `is inline` fields still report E0104 (found by
  GEN-13), and the MAIN sequence started for a driver is instantiated
  rather than generated, so its `keep` constraints gate nothing (found by
  LANG-13). **Depends:** GEN-13. **Done when:** each of these objects is
  generated under its type's constraints or reports a diagnostic, with
  positive and Unsat fixtures. Wave 30: an `is instance` unit declared
  only in a `when` view gets a per-view storage slot and is generated in
  `gen_unit_tree` in the declaring view's frame (`declaring_active_view`,
  `is_unit_instance_field`), and methods of such views dispatch.
  `rebase_unit_constraint` turns an enumerated parent value into its
  enumerand when the name is unambiguous in the child. `is inline` parses
  and the field generates like any struct field. The MAIN sequence
  started for a driver is generated before `body()` starts; with no
  solution it reports `E0407` naming the sequence and the body does not
  start. Tests: `tests/unit_generation.rs`, `tests/fixtures/unit-gen/`,
  `tests/fixtures/object-gen/` and `tests/parser.rs`. Remaining:
  GEN-18 and GEN-19.
- [x] **GEN-18 (M): Finish `when`-view unit members.** A unit field in a
  `when` view without `is instance` gets no storage slot, and that view's
  methods are skipped without a diagnostic. Child units of a view that
  becomes inactive are not removed, and `is inline` on a unit-typed field
  is not checked (found by GEN-17). **Depends:** GEN-17. **Done when:**
  view unit references have storage or a diagnostic, deactivated views
  release their child units, and `is inline` on a unit-typed field
  reports a diagnostic, each with a fixture.
  Wave 33: view unit references get storage slots (a default unit
  object that is never generated), `release_inactive_view_units` drops
  the child units of inactive views, and `is inline` on a unit-typed
  field reports the new E0230 (`check_unit_inline_field` in
  `src/check.rs`, `Field::is_inline` in `src/ast.rs`). Fixtures:
  `tests/fixtures/unit-gen/when_reference.*` and `when_release.*`, and
  test `inline_unit_field_is_rejected`; `is_instance_suffix_is_recorded`
  in `tests/parser.rs` now uses a struct type. Remaining: GEN-23 (done
  in wave 34).
- [x] **GEN-19 (S): Run the MAIN sequence's generation hooks.** The MAIN
  sequence is generated before `body()` but its `pre_generate()` and
  `post_generate()` are not called (found by GEN-17). **Depends:** GEN-17.
  **Done when:** both hooks run in order around the MAIN sequence's
  generation, with a fixture. Wave 31: the MAIN sequence's generation in
  `src/interp.rs` calls `pre_generate()`, generates the object, then
  calls `post_generate()`; hooks of struct fields generated with it run
  after the solve. Fixture: `tests/fixtures/object-gen/main_sequence_hooks.*`.
- [x] **GEN-20 (S): Seed the joint sibling solve per attempt.** The joint
  sibling solve uses the fixed run seed rather than `next_solve_seed`, so
  its retries under `solver-pumpkin` repeat the same draw (found by GEN-14,
  confirmed by GEN-15). **Depends:** GEN-14. **Done when:** joint solves
  after the first use per-solve seeds, with a `solver-pumpkin` fixture.
  Wave 31: `solve_active_siblings` draws one `next_solve_seed()` per call.
  Fixture:
  `tests/fixtures/execution-integration/dynamic-when-joint-retry-seeds.e`
  (test `whole_object_retries_reseed_the_joint_sibling_solve`). No
  existing expected output changed. The joint solve is still declined when
  `when` determinants are generated rather than fixed `!` fields (GEN-04);
  child-unit paths no longer make it decline (GEN-21).
- [x] **GEN-21 (S): Rebase child-unit paths in the joint sibling solve.**
  The joint sibling solve is declined when a parent constraint references
  a child-unit path, because those paths are not rebased or stripped as
  `gen_unit_tree` does for GEN-13 (found by GEN-20). **Depends:** GEN-13,
  GEN-15. **Done when:** such constraints are rebased onto the child or
  left to the unit-tree pass so the joint solve proceeds, with a fixture.
  Wave 32: when `deferred_children_of(index)` is set,
  `solve_active_siblings` in `src/interp.rs` strips the child-unit-path
  conjuncts with `strip_path_conjuncts`, and `gen_unit_tree` rebases and
  checks them after the children are generated. Fixtures:
  `tests/fixtures/execution-integration/dynamic-when-joint-child-unit.e`
  and `-unsat.e` (test `joint_sibling_solve_defers_child_unit_constraints`).
  Not covered: the single-view `gen_selected_view` path with child
  constraints, and the per-view fallback when the joint solve still
  declines, which does not strip. Remaining: GEN-22.
- [x] **GEN-22 (S): Stop the run when a child unit's generation fails.**
  When a child unit's constraints are unsatisfiable, `gen_unit_tree`
  reports E0407 but leaves the child with a value that violates them and
  the run continues (found by GEN-21). **Depends:** GEN-13. **Done when:**
  a failed child generation either stops the run like other E0407
  failures or the continued behavior is documented as an implementation
  decision, with an Unsat fixture that pins it.
  Wave 33: the continued run is an implementation decision, not a
  stop. After a child unit's E0407, `gen_unit_tree` records the
  diagnostic and the run goes on with the child's previous values.
  Fixture: `tests/fixtures/unit-gen/unsat_child_continues.*` pins it. It
  is not reference-checked and awaits qualification. Remaining: GEN-23
  (done in wave 34).
- [x] **GEN-23 (M): Stop the run when implicit generation fails, and
  regenerate reactivated view units.** A failed implicit `gen` of a
  child unit does not stop the whole run (GEN-22 recorded the continued
  run as a decision), a child unit of a view that becomes active again
  is not regenerated until the next generation, and inactive view units
  are released only on generation and three assignment paths (found by
  GEN-22 and GEN-18). **Depends:** GEN-22, GEN-18. **Done when:** the
  run-stop behavior for failed implicit generation is decided and
  fixture-pinned, a reactivated view's child units are regenerated or
  documented, and release runs at every point a view can change, each
  with a fixture.
  Wave 34: continue-on-failure is kept as a decision (comment above
  `gen_unit_tree`; `unit-gen/unsat_child_continues` pins it, awaiting
  qualification). `refresh_view_units` in `src/interp.rs` releases
  inactive view units and, after generation, creates and generates units
  of newly active views, on slot-store, field-store, plain assignment,
  qualified assignment and `chosen_from` paths. Fixtures:
  `tests/fixtures/unit-gen/reactivate_method.*` and `when_release.*`
  (second line now depth 5). Remaining: GEN-24.
- [x] **GEN-24 (S): Finish view-unit reactivation.** A reactivated child
  is generated without the parent's constraints rebased (only a full
  `gen_unit_tree` does that), a generation failure during reactivation
  returns E0407 from the assignment with no fixture, and the qualified
  assignment and `chosen_from` release points have no fixtures (found by
  GEN-23). **Depends:** GEN-23. **Done when:** reactivation rebases
  parent constraints or documents the limit, and the failure and both
  release points have fixtures.
  Wave 35: `refresh_view_units` uses `reactivation_keeps`, which rebases
  the parent's own constraints and those of active views onto the
  reactivated child. Constraints of enclosing units are not rebased and
  constraints that cannot be rebased are not enforced; both limits are
  documented in the code. Fixtures `unit-gen/reactivate_qualified`,
  `reactivate_chosen_from`, `reactivate_rebase` and
  `unit-gen-diag/reactivate_unsat` (test
  `unit_generation_diagnostic_fixtures`) cover the release points and the
  failure.
- [x] **GEN-25 (S): Reconcile `byte` ranges between solver and
  interpreter.** The solver's `int_bounds` gives `byte` the range 0..255
  while the interpreter's `operand_class` treats it as signed 8-bit
  (found by GEN-01). **Depends:** GEN-01. **Done when:** both use one
  range, with a differential test over `byte` constraints. Wave 36:
  `operand_class` in the interpreter now treats `byte` as unsigned, as the
  solver does; test `byte_is_unsigned_in_both_engines`; the
  `bound-port-values/port-types` fixture output changed from `-56 -56` to
  `200 200`.
## 4. Execution and scheduler

Sources: `docs/STATUS.md` (“Execution”), `docs/ROADMAP.md` (M3),
`docs/ARCHITECTURE.md` (suspension/continuation boundaries).

- [x] **EX-01 (S) — Specify the legal suspension matrix.** For scoped
  `evaluate`/constructors, list callbacks, generation/coverage observation,
  static methods, `on` blocks and check-failure actions, record which
  suspensions are legal and which are forbidden. **Done when:** every atomic
  boundary is classified as standard semantics or a missing continuation,
  with E-codes for forbidden time-consuming actions.
  Matrix: [../docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md#suspension-legality-matrix).
- [ ] **EX-02 (L) — Add continuations for scoped actions/constructors.**
  Preserve locals and partially committed effects for legal suspension in
  `evaluate` and `new ... with`, and preserve static context/locals for
  ordinary `Type::method()` calls reached from a scheduled TCM. Static
  methods are not TCMs and still cannot be started or computed. **Depends:**
  EX-01, TS-02. **Done when:** legal blocking/resource calls in those
  bodies (never direct `wait`/`sync`/`return` in `evaluate`, which is
  E0123), legal constructor waits/resource calls, and ordinary static-call
  suspensions resume exactly once with their scoped state intact.
- [x] **EX-03 (L) — Add continuations for list callbacks.** Preserve
  traversal position, bindings and mutation semantics across legal
  suspensions in expression-taking list routines. **Depends:** EX-01.
  **Done when:** callback suspension cannot replay completed items or corrupt
  the list snapshot. Wave 46: the atomic list-callback boundary is gone.
  `wait`, `sync` and clause 33 blocking calls reached through a method or TCM
  resume the traversal at the same item, over a snapshot saved with the
  statement's evaluation tree (`tests/list_callbacks.rs`, fixtures
  `tests/fixtures/list-callbacks/`). Other atomic regions keep their rules.
- [x] **EX-04 (M) — Handle observation and failure-action boundaries.**
  Implement legal continuations, or permanent atomic behavior with precise
  diagnostics, for generation/coverage observation and check-failure
  actions. **Depends:** EX-01. **Done when:** effects are neither replayed
  nor silently dropped and standard prohibitions are enforced. Wave 28
  makes these boundaries permanently atomic. A `wait` or `sync` reached at
  runtime inside `gen`, `pre_generate`/`post_generate`, coverage expression
  evaluation, `check that` else bodies or `expect` failure bodies reports
  E0425; one written directly in a check/expect/assume failure action is
  E0228 at check time. Clause 33 blocking calls there stay E0421, whose
  message now names the boundary. An `expect` failure body that aborts
  before its `dut_error` still counts the failure. Tests:
  `tests/atomic_boundaries.rs`, `tests/fixtures/atomic-boundaries/`.
- [x] **EX-05 (L) — Implement general testbench execution.** Add scheduled
  sequences and the remaining execution-phase coordination needed for
  general testbenches rather than the current built-in-`sys` subset.
  **Depends:** EX-01, TMP-01. **Done when:** multi-sequence scheduling,
  lifecycle and end-of-run behavior have integration coverage. Wave 44
  (partial): sequence bodies declared as TCMs run concurrently on the
  scheduler, `run()` of units runs at the start of the run phase (their
  TCMs were never scheduled before), and `stop_run()` no longer skips
  extract, check and finalize (`tests/fixtures/testbench/`). Wave 46: `do`
  in a scheduled body blocks until the driver's `get_next_item()` takes the
  item and emits `item_done`, `do` of a sequence-typed field runs the
  sub-sequence, and an idle driver ends the run phase (E0960, E0961;
  fixtures `handshake`, `idle-driver`, `never-taken`, `double-get`,
  `get-outside-tcm` and `sequences` under `tests/fixtures/testbench/`).
  Rules in [ARCHITECTURE.md](../docs/ARCHITECTURE.md). Sequence kinds were
  split out as EX-14.
- [x] **EX-06 (M) — Close routine/list-method fallbacks.** Implement the
  remaining unsupported expression-taking forms and implicit index bindings
  currently diagnosed as E0405. **Done when:** the source-derived E0405
  inventory is empty or explicitly classified as a candidate standard
  feature. The current expression-taking list forms bind both `it` and the
  zero-based `index`; the new `index-binding` fixture covers `all_indices`,
  `count` and `apply`. Remaining E0405 sites are mapped to LANG-11 for
  standard names or classified as non-goal/defensive in
  `spec/UNSUPPORTED_NAMES.md`.
- [ ] **EX-07 (L) — Qualify full method/execution semantics.** Compare
  composed methods, lifecycle hooks, inline sequence MAIN and suspension
  behavior against a reference simulator. **Depends:** EX-02 through EX-05,
  QUAL-01. **Done when:** reference evidence covers the claims currently
  limited to native tests.
- [x] **EX-08 (S): Descend into `repeat ... until` for E0210.** The
  `on`-block time-consumption check does not walk `repeat ... until`
  bodies, so a `wait` there escapes E0210 (found by EX-04). **Done when:**
  every nested statement body is checked, with a fixture for a `wait`
  inside `repeat ... until` in an `on` block. Wave 29: the E0210 walker in
  `src/check.rs` uses `nested_bodies`, which now matches every statement
  kind exhaustively. Fixture: `tests/fixtures/on_repeat_until_wait.e`.
  Bodies embedded in expressions moved to EX-09.
- [x] **EX-09 (S): Check bodies embedded in expressions for E0210/E0228.**
  The E0210 and E0228 walkers do not descend into action bodies inside
  expressions, such as `evaluate { .. }` and `new ... with { .. }`, so a
  forbidden `wait`, `sync`, `start` or `compute` there escapes the check
  (found by EX-08). **Done
  when:** both walkers visit expression-embedded bodies, with fixtures for
  each embedding form. Wave 30: `nested_bodies` in `src/check.rs` returns
  the statement bodies plus `embedded_bodies` (the bodies of
  `Expr::Evaluate` and `Expr::New`), each visited once. Fixture:
  `tests/fixtures/on_embedded_bodies.e`. Remaining: EX-10.
- [x] **EX-10 (S): Check `select` arms and temporal expressions for
  E0210/E0228.** The walkers keep `select` choices as raw tokens and do
  not descend into temporal expressions, so an action body reached through
  either is not checked (found by EX-09). **Depends:** EX-09. **Done
  when:** both forms are walked or shown to hold no action bodies, with a
  fixture for each form that can. Wave 31: `src/check.rs` visits bodies
  through `for_each_nested_body`/`for_each_embedded_body`, and
  `temporal_operands` collects the operands of `wait`/`sync` temporal
  expressions. `select_choice_operands` in `src/interp.rs` parses choices
  with the runtime's `parse_select_choice`, so the walkers see the same
  bodies the run evaluates. A parser panic on a truncated `evaluate` is
  fixed. Fixtures: `tests/fixtures/on_select_choice_bodies.*`,
  `on_temporal_bodies.*`; tests in `tests/atomic_boundaries.rs`.
  Remaining: EX-11.
- [x] **EX-11 (S): Finish static checks of choice and `expect` bodies.**
  A `wait` or `sync` in an `evaluate` body inside a `select` choice is not
  reported as E0123 at check time (the choice reports E0426 only when it
  is drawn), and the temporal expressions of `expect` members are not
  walked for embedded bodies (found by EX-10). **Depends:** EX-10. **Done
  when:** both report statically, with a fixture for each. Wave 32:
  `src/check.rs` reports E0123 for `wait`, `sync` or `return` in a
  `select` choice's `evaluate` body (`check_select_choice_evaluate_bodies`,
  using `parse_select_choice_with` and `select_choice_evaluate_errors` in
  `src/interp.rs` and `parse_expression_tokens_lenient` in
  `src/parser.rs`). The new E0229 rejects `wait`/`sync` in action bodies
  inside the operands of `expect`/`assume` temporal expressions and
  `event` definitions (`check_sampled_operand_bodies`, sharing
  `reject_atomic_waits`). Fixtures:
  `tests/fixtures/select_choice_evaluate_waits.*` and
  `sampled_operand_bodies.*`; `unparsable_select_choice_bodies_never_run`
  in `tests/atomic_boundaries.rs` is updated. Diagnostics are emitted in
  walk order. Remaining: EX-12.
- [x] **EX-12 (M): Keep temporal sampling atomic through method calls.**
  E0229 catches a `wait` or `sync` written in a sampled operand's body,
  but a sampled operand that calls a time-consuming method is neither
  rejected statically nor stopped at runtime, because temporal sampling
  has no atomic boundary like the one EX-04 gives generation and coverage
  observation (found by EX-11). **Depends:** EX-11, EX-04. **Done when:**
  a suspension reached through a call while sampling a temporal
  expression reports a diagnostic (E0425 or a new code), with a fixture.
  Wave 33: `AtomicBoundary::TemporalSampling` and
  `eval_sampled_operand` in `src/interp.rs` surface E0425/E0421 from
  sampled operands (`true()`, repeat bounds, `rise`/`fall`/`change`
  operands). Fixture: `tests/fixtures/atomic-boundaries/sampling-call.*`.
  Remaining: EX-13 (done in wave 34).
- [x] **EX-13 (S): Surface all sampled-operand errors.** Evaluation
  errors in sampled operands other than the E0425/E0421 cases EX-12
  surfaces are still swallowed, and the static E0229 check does not follow
  calls (found by EX-12). **Depends:** EX-12. **Done when:** other
  evaluation errors in a sampled operand are reported or documented as
  deliberate, and E0229 follows calls to methods that wait or sync or the
  limit is documented, each with a fixture.
  Wave 34: `eval_sampled_operand` keeps every evaluation diagnostic
  (deduplicated) and the sample stays unknown. `check_sampled_operand_bodies`
  in `src/check.rs` follows calls to methods that wait or sync
  (`waiting_method_names`): matching is by name only, every method with
  that name must wait, `start` calls are exempt and `select` choices are
  not followed. Fixtures: `tests/fixtures/atomic-boundaries/sampling-error.*`,
  `sampled_operand_bodies.e` (three new E0229 lines).
- [x] **EX-14 (M): Implement sequence kinds.** `extend s_seq_kind_t: [INC]`
  does not parse (enumerated type extension is missing), and the sequence
  struct has no `kind` field, so a sequence cannot have named variants that
  `do` selects (found by EX-05). **Depends:** EX-05. **Done when:** kinds can
  be declared, selected by `keeping { .kind == INC }` and run, with fixtures.
  Wave 47: enumerated type extension parses, sequences have a `kind` field
  and a kind's `when` view runs. Tests: `tests/sequence_kinds.rs`. The
  qualifier of `extend INC'kind s_seq` is still ignored for every struct
  type, so variants are written as `when INC'kind` blocks.

## 5. Temporal and event semantics

Sources: `docs/STATUS.md` (“What does not work yet”),
`docs/ARCHITECTURE.md` (“Remaining boundaries”), `src/temporal.rs` and
`src/interp.rs` module limits.

- [x] **TMP-01 (L) — Implement event-specific and per-instance compound
  timelines.** Replace the single global cycle-log model where compound
  temporal expressions require separate sampling clocks/histories. **Done
  when:** compound events on different instances/clocks do not share false
  matches. Design: [TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md). Wave 4
  lands the shadow occurrence/sample/timeline model in `src/timeline.rs`
  with same-cycle identity, per-instance timelines and monitor-cursor
  tests; it is not wired into execution. Wave 6 instruments `emit` to
  record shadow timelines in `RunResult` (including distinct same-cycle
  emissions) while execution continues to use the global cycle log. Wave 35
  confirms event keys are already per-instance and adds fixtures
  `tests/fixtures/instance-events/compound-isolation.*` and
  `compound-clocks.*` with test
  `compound_fixture_shadow_timelines_are_per_instance`. Remaining: design
  slices 2-8 (the interpreter still reads the global `temporal_log`,
  monitors are not on timeline cursors), same-cycle collapse (TMP-03) and
  `IndexedEventRef` returning `Ok(false)` (TMP-04). Wave 37 appends every
  event occurrence (including static `emit`) to the global cycle timeline
  and per-event timelines, answers `temporal_sampling_occurs` and
  `event_occurred_this_cycle` from timelines with a cross-check against
  `temporal_log` (public `RunResult::shadow_divergences`, zero over all
  fixtures), and records the slice status in
  [TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md). Still remaining:
  monitor cursors, compound-event monitors (`temporal::succeeds`, rule
  observe), boolean/numeric/edge samples on `temporal_log`, slices 3-8,
  and retiring the log. Wave 38 adds sample timelines
  (`TimelineKind::ContextSamples`, `Timeline::upsert_probe`) and
  `PathCursor`/`PathSources` in `src/timeline.rs`; `check_expect_rules` and
  `temporal_wait_succeeded` read through cursors, `temporal_log` is removed
  after a clean cross-check, and `shadow_divergences` is now an internal
  consistency counter (zero on all fixtures). Slices 2 and 8 are done.
  Remaining: slice 3 (event clocks as sample streams), slice 4
  (per-instance compound timelines; a cursor currently reads every event
  timeline), slice 5 (same-cycle samples, TMP-03), slices 6 and 7
  (rebinding/indexed paths, HDL edges), releasing timelines when monitors
  finish (`Timeline::release` is unused) and sharing materialized states
  between cursors (each copies them today). Wave 39: an edge sample under an
  explicit event clock is read from that clock's event timeline (slice 3,
  partial), a path cursor reads only its operands' timelines and finished
  monitors release their samples (slice 4), and same-cycle event occurrences
  are separate sampling points (slice 5, TMP-03). The done-when is not met:
  event atoms still ignore their `@event` clock during evaluation. Slices 6
  and 7 have not started. Wave 40: event atoms, `cycle`, propositions and
  edges under an explicit `@event` are evaluated over that event's periods
  (slice 3; fixtures in `tests/fixtures/temporal-clocks/`, rules in
  [TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md)). The done-when is still
  not met: a TCM's sampling event is not the default clock of the waits in
  its body, so `wait {@a; @b}` or `wait [2]*cycle` in an `@c` TCM counts
  global cycles. Wave 41 closes that gap: an `@event` TCM samples `wait`,
  `sync` and `wait [n]*cycle` on its own instance's event, and the attempt
  starts after the clock occurrence the TCM is at (fixtures
  `tests/fixtures/temporal-clocks/tcm-clock-*`; rules in
  [TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md)). Design slices 6 (indexed
  paths, rebinding) and 7 (HDL edges) are tracked as TMP-04 and HDL-02.
- [x] **TMP-02 (L) — Define and implement value-history semantics.** Move
  beyond expression-result snapshots toward the standard's required value
  sampling for temporal operands, without taking unbounded snapshots by
  default. **Depends:** TMP-01. **Done when:** mutable variables, lists and
  aliases have defined historical read behavior and resource bounds. Wave
  42: history keeps operand results only; operands under an explicit event
  are read at its occurrence rather than at the cycle close. Read behavior
  and bounds are in
  [TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md#value-history-tmp-02);
  fixtures in `tests/fixtures/temporal-values/`.
- [x] **TMP-03 (M) — Preserve distinct same-cycle samples.** Represent
  multiple occurrences/samples within one virtual cycle independently when
  temporal semantics require it. **Depends:** TMP-01. **Done when:**
  occurrence counts and matched states are not collapsed to one sample.
  Wave 39: each same-cycle occurrence of an event is its own sampling point
  for event atoms, sequences, event repeats and `=>`, with fixtures in
  `tests/fixtures/temporal-samecycle/`; the counting rules are in
  [TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md). Propositions and edges are
  still sampled once per cycle (value history is TMP-02), and the order
  between different events of one cycle is TMP-12. TMP-01 remains open.
- [x] **TMP-04 (M) — Support active event-reference rebinding and indexed
  temporal paths.** Rebind safely during active attempts and parse/execute
  the remaining indexed path forms. **Depends:** TMP-01. **Done when:**
  rebinding has defined old/new-attempt semantics and indexed paths agree
  with the current event-receiver model. Wave 42: an attempt binds its event
  paths where it starts and keeps them; rules re-bind for new attempts, and
  indexed receivers (also in TCM sampling events and static list fields) use
  the same event keys as `emit`. A rule keeps at most 64 bindings (`E0900`).
  Rules are in [TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md); fixtures in
  `tests/fixtures/temporal-rebind/`.
- [ ] **TMP-05 (M) — Complete edge types and static legality.** Support MVL
  and custom-numeric edges and static edge-width checks. **Depends:** TS-06,
  LANG-01. **Done when:** unsupported edge operands are diagnosed before
  runtime and supported edges have baseline/transition fixtures.
- [x] **TMP-06 (M) — Implement `detach`, `delay` and `exec`.** Parse and
  evaluate these temporal forms currently rejected with E0120. **Depends:**
  TMP-01. **Done when:** their control/sampling semantics and failure cases
  are tested. Wave 26 implements `detach` on the single global timeline;
  `delay` and `exec` now parse and report specific E0120 diagnostics pending
  `exec` success instants (and HDL-02 for the time units of `delay`). A
  top-level `detach` whose operand needs more than the current sampling point
  (a sequence, or an atom on its own clock) does not succeed (found in wave
  41). Wave 42 fixes that case and implements `delay` (in virtual cycles, an
  implementation decision) and `exec` (actions at each success point of the
  operand, atomic, `E0902`); rules in
  [TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md#detach-delay-and-exec),
  fixtures in `tests/fixtures/temporal-forms/`.
- [x] **TMP-07 (M) — Implement first-match repeats outside sequences.**
  Extend repeat handling beyond the current sequence-only support. **Done
  when:** match selection and backtracking behavior are pinned by temporal
  fixtures. Top-level first-match repeats now use the same prefix
  expansion as sequence items: a zero lower bound is trivially satisfied,
  otherwise the lower-bound number of consecutive copies must hold over
  some prefix. Bounds and impossible ranges are covered by temporal tests.
- [x] **TMP-08 (M) — Complete simulator trigger wiring.** Add multi-item
  triggers, `cycle`, grouped guards and simulator-sampling-point
  `true(exp)` beyond the v1 single-item forms. **Depends:** HDL-04.
  **Done when:** each trigger form has injected-history and live-HDL tests.
  Wave 32 (partial): `@sim`-only triggers are wired in `src/interp.rs`
  (`SimTrigger`/`SimTriggerItem`, `sample_sim_events`): `or` lists,
  `cycle @sim`, bare `@sim`, `true(exp) @sim` and grouped `and`/`or`
  guards. A group that mixes `and` and `or` records `group_op = "mixed"`
  and reports E0402. Injected-history tests are in `tests/interp.rs`
  (`sim_*`) and `tests/parser.rs`; the live-HDL fixture
  `tests/fixtures/hdl-profile/sim-triggers.*` runs through
  `scripts/qualify_hdl.py` and has an injected twin
  (`sim_trigger_profile_matches_its_injected_history` in
  `tests/hdl_profile.rs`). The live half passed in CI: GitHub Actions run
  50752843300 for commit b0dc697, whose `check-hdl-profile` job ran
  `sim-triggers` against xezim 0.11.3 with exact output, diagnostics and
  exit code. Remaining: TMP-10.
- [x] **TMP-10 (M): Wire mixed simulator triggers.** Sample triggers that
  combine `@sim` items with non-`@sim` items, and groups that mix `and`
  and `or`. Today a mixed `and`/`or` group records `group_op = "mixed"`,
  reports E0402 and is not sampled, and non-`@sim` items in a `@sim`
  trigger are not wired (found by TMP-08). **Depends:** TMP-08, TMP-01.
  **Done when:** each form has injected-history tests and a live-HDL
  fixture under `tests/fixtures/hdl-profile/`, or a precise documented
  rejection with a pinned diagnostic. Wave 42: a group mixing `and` and `or`
  is sampled (`and` binds first), with an injected-history test and a new
  step in the `sim-triggers` profile case; a trigger combining `@sim` with
  other events is rejected with `E0903` and a pinned test. The extended live
  fixture passed in the `check-hdl-profile` CI job at bb72e03 (runs
  52197803574 and 52197801090).
- [x] **TMP-11 (M): Require a sequence match to end at the path end.** A
  sequence counts as matched when its items are used up even if states
  remain, so a sequence on the left of `=>` opens obligations at later
  states: `expect {@x; @y} => @c` fails when `x`, `y` and `c` fire in three
  consecutive cycles (found in wave 39; the behavior predates it). **Done
  when:** that case passes, and sequences under `=>`, `eventually`, `not`
  and `wait` have fixtures that pin where a match ends. Wave 40: a
  sequence holds only when its last item ends at the last state of the
  path, nested sequences and repeat items are expanded in place (so a zero
  count takes no state), and
  `tests/fixtures/temporal-samecycle/match-end.*` pins the cases.
- [x] **TMP-12 (M): Record the order of different events within a cycle.**
  When an event repeats in a cycle, its earlier occurrences are placed
  before every other event of that cycle, so `{@x; @y}` matches `y`, `x`,
  `x` emitted in one cycle (found by TMP-03). **Depends:** TMP-03. **Done
  when:** same-cycle sampling points follow emission order across events,
  with fixtures for both orders, or the limit is reported by a diagnostic.
  Wave 40: points are built from the occurrences in emission order (events
  share a point until one already in it repeats), with both orders pinned in
  `tests/fixtures/temporal-samecycle/order.*`. Events that share a point are
  simultaneous.
- [x] **TMP-13 (S): Agree on the length of a braced repeat wait.**
  `wait {[2]*cycle}` resumes after 1 cycle while `wait [2]*cycle` resumes
  after 2: a temporal wait counts the current cycle as the first point of its
  match, so `wait {cycle}` also completes in the cycle it starts. **Done when:** both spellings, and a braced `cycle` sequence, resume
  after the same number of cycles under the default and an explicit clock,
  pinned by fixtures. Wave 44: the cycle a temporal wait starts in no longer
  completes a `cycle`, under the global clock, a TCM's `@event` clock and
  `wait {..} @event` (`tests/fixtures/temporal-braced/`). `delay` is
  unchanged.
- [x] **TMP-09 (S) — Reconcile temporal documentation.** Correct the
  ARCHITECTURE real-edge wording to match the implemented finite-real
  sampling, and distinguish expression history from variable snapshots
  everywhere. **Done when:** STATUS, ARCHITECTURE, ROADMAP and
  [STATUS.md](STATUS.md) agree. Finite real samples are retained and
  non-finite samples are not; the remaining edge gaps are MVL/custom-numeric
  edges and static edge-width checks.

## 6. Coverage

Sources: `docs/STATUS.md` (“Observability”), `docs/ARCHITECTURE.md`
(coverage boundaries), `docs/ROADMAP.md` (coverage milestones), migration
plan deferred list.

- [ ] **COV-01 (M) — Implement remaining option/filter semantics.** Cover
  `never`, item `using also` overrides and the remaining derived-item filter
  forms. **Done when:** each option has positive, invalid-placement and
  interaction fixtures. Wave 28 (partial): item, cross and transition
  `using also` entries in `cover ... is also` extensions override the
  earlier item's options, and `prev` composes the earlier
  ignore/illegal/when filters (`src/coverage/extensions.rs`). Placement
  errors report E0224. Tests: `tests/coverage_extensions.rs`,
  `tests/fixtures/coverage-extensions/`. Remaining: `never` is still
  rejected as an unsupported option (no lawful source defines it; only
  negative fixtures exist), and the parenthesised
  `using also (ignore = ...)` form is not parsed. Wave 44 (partial): a
  parenthesised option list means the same as the unparenthesised one
  (`paren-*` fixtures; an implementation decision, no lawful source
  consulted). `never` is the only item left, so the task stays open: its
  done-when needs positive fixtures, which nothing lawful can define.
- [ ] **COV-02 (M) — Finish coverage option typing.** Complete option/domain
  type checking and replace E0224 composite-operand limitations with real
  composite domains or a precise standard-based rejection. **Depends:**
  TS-10. **Done when:** every supported option is checked in its owner,
  sampled-source and unit contexts.
- [ ] **COV-03 (L) — Support composite-valued and mixed-source predicates.**
  Classify composite operands and source-dependent mixed composite inputs
  without E0224/E0402 implementation-limit failures. **Depends:** COV-02.
  **Done when:** bucket identity and exclusion semantics remain stable for
  composite values.
- [ ] **COV-04 (L) — Generalize real and wide-domain classification.** Extend
  beyond direct real sources and bounded interval proofs to general
  predicates and wide domains. **Depends:** COV-02, GEN-02. **Done when:**
  unresolved regions either receive a sound classification or a documented
  resource/unsupported diagnostic.
- [ ] **COV-05 (L) — Complete coverage constant/type resolution.** Support
  general storage narrowing, unresolved widths, enumeral constant
  expressions, dynamic initialization and wider constant expressions.
  **Depends:** TS-09. **Done when:** schema-time and runtime resolution
  share the same values and diagnostics.
- [ ] **COV-06 (M) — Complete real-range and item-domain proofs.** Implement
  derived real range masks and item-domain width proofs. **Depends:**
  COV-04, COV-05. **Done when:** bucket boundaries, widths and goals are
  proven or rejected before sampling.
- [x] **COV-07 (M) — Implement the remaining runtime configuration surface.**
  Add supported categories/options beyond coverage mode, bucket limits,
  `at_least` and `check_illegal_immediately`; keep unknown options
  diagnosed. **Done when:** accepted configuration is documented and
  applied atomically with lifecycle rules. Wave 28 adds
  `set_config(print, radix, dec|hex|bin)`, which sets the `print` action's
  integer radix, and `set_config(memory, gc_threshold, N)`, which is
  validated and recorded but has no effect. Each call is staged and
  committed atomically; `RunResult::runtime_config` exposes the values.
  Other categories (for example `gen`) still report E0419. Accepted
  configuration: [../docs/RUNTIME_CONFIG.md](../docs/RUNTIME_CONFIG.md).
  Tests: `tests/coverage_config.rs`, `tests/fixtures/coverage-config/`.
- [x] **COV-08 (S) — Add `count_only` post-processing.** Provide the
  interactive/report API needed to consume counts collected in that mode.
  **Done when:** counts can be read without re-enabling full collection.
  `TypeCoverage::counts()` now returns collected basic-bucket and derived
  combination counts without changing the coverage mode; a regression test
  reads counts recorded in `count_only`.
- [x] **COV-09 (M) — Grade finite real/string/enumeral domains where
  required.** Replace the current observation-only behavior for unbucketed
  sources with a defined domain/grade model, or document the standard-based
  reason a source stays ungraded. **Done when:** reports distinguish
  ungradeable sources from unimplemented grading. Enumeral items now get
  declaration-order buckets by default. Real/string items without finite
  ranges keep observation-only filtering with an explicit ungradeable
  note, so the report no longer conflates them with unimplemented grading.
- [ ] **COV-10 (M) — Qualify filter side effects and reporting order.**
  Compare ignore/illegal precedence, mutable masks and deferred error-phase
  placement with a reference simulator. **Depends:** QUAL-01. **Done when:**
  observations and any semantic changes are recorded in
  `docs/VERIFICATION.md`.
- [x] **COV-11 (L, candidate): Implement coverage database (`ucd`) files.**
  Replace the `get_ucd_path()` empty-string stub and define read/write
  behavior. **Done when:** a database round-trip is tested without
  committing proprietary artifacts. Wave 37 (library and `covers.*`
  surface): a project-owned, versioned plain-text `.ucd` format
  ([COVERAGE_DATABASE.md](../docs/COVERAGE_DATABASE.md)) in
  `src/coverage/ucd.rs` (`write_string`, `parse`, `merge_into`,
  `model_fingerprint`, `write_file`, `read_file`), and
  `covers.get_ucd_path`, `set_ucd_path`, `write_ucd` and `read_ucd`
  (new codes E0660-E0665; [RUNTIME_CONFIG.md](../docs/RUNTIME_CONFIG.md)).
  Vendor database interchange is a documented non-goal, so no proprietary
  artifact is read or written. Tests: `tests/coverage_ucd.rs` (7). Gaps,
  owned by COV-14: no CLI flags load or save a database, the wasm32
  branch (E0664) was not compiled in this environment, and per-unit-instance
  groups failed with E0662 if read before the instance existed (all three
  resolved in COV-14).
- [x] **COV-14 (S): Finish coverage database command-line and per-instance support.**
  COV-11 provides `covers.read_ucd`/`write_ucd` only. **Depends:** COV-11.
  **Done when:** `e1647 run` has flags to load a database before and save it
  after a run, groups of per-unit instances are read once the instance
  exists (or the order requirement is a documented diagnostic), and the
  wasm32 branch (E0664) is compiled and tested, each with a fixture or test.
  Wave 38: `e1647 run --ucd-load FILE` and `--ucd-save FILE` (also
  `--flag=FILE`); per-unit-instance groups are deferred and merged once the
  instance exists (`ucd::merge_available`, `interp::run_with_ucd`,
  `interp::UcdRun`), with E0662 at the end of a run if the instance never
  exists and E0665 if there is no collection. Tests: `tests/coverage_ucd.rs`
  (12). The wasm32 stubs forward to `ucd::unavailable_error`, which compiles
  on all targets and has a native test. Evidence: GitHub Actions runs
  51682133837 and 51682128104 for commit 2f5e52d are green, including the
  three `check-wasm` jobs (chromium, firefox, webkit), which run
  `cargo check --target wasm32-unknown-unknown --all-targets` and so
  compile the wasm32 E0664 stubs. The wave 38 first push (ac286ee) failed
  CI only on two clippy `unnecessary_lazy_evaluations` lints in
  `src/coverage.rs` (CI clippy 1.101), fixed in 2f5e52d.
- [x] **COV-12 (S): Decide multi-interval `range()` parameters.** A
  coverage `range()` parameter written as a mixed set literal, such as
  `range([0, 3 .. 5], "", 1)`, reports E0224 because a bucket holds a
  single interval (found by LANG-21). **Depends:** LANG-21. **Done when:**
  such a bucket covers the union of its parts, or a clause 14 rule for
  rejecting it is cited in the diagnostic, with a fixture. Wave 31
  implements the union: a range bucket in `src/coverage.rs` keeps its
  intervals (`intervals()`) with a `lo`/`hi` envelope and a bracketed
  label, and a width splits each part separately. `ignore`/`illegal`
  apply per part (`src/interp.rs`), the CLI prints every interval, and
  sandbox JSON adds an `intervals` array (docs/BROWSER_SANDBOX.md). This
  is an implementation decision awaiting qualification. Tests:
  `tests/coverage_ranges.rs`, `tests/fixtures/coverage-ranges/multi-interval*`,
  `tests/fixtures/coverage-effects/multi-interval.*`, `tests/sandbox.rs`.
  Real items followed in COV-13.
- [x] **COV-13 (S): Support multi-interval ranges on real items.** A
  multi-interval `range()` on a real coverage item still reports E0224
  because real buckets hold one interval, and the coverage-effects
  harness prints only the bucket envelope (found by COV-12). **Depends:**
  COV-12. **Done when:** real-item buckets cover the union of their parts
  and the harness prints each interval, with a fixture. Wave 32: real
  buckets in `src/coverage.rs` keep their parts (`real_parts`,
  `contains_real`, `real_effect_interval`, `parse_ranges`), and
  `interval_texts()` gives the printed intervals used by `print_buckets`
  in `src/main.rs` and by `src/sandbox.rs` (docs/BROWSER_SANDBOX.md). The
  coverage-effects harness prints `bounds_text` and the parts. Fixtures:
  `tests/fixtures/coverage-ranges/multi-interval-real*` and
  `tests/fixtures/coverage-effects/multi-interval-real.*`.

## 7. HDL bridge and simulator integration

Sources: `docs/HDL_QUALIFICATION.md`, `docs/ROADMAP.md` (M4),
`docs/STATUS.md` (“Native HDL profile”).

- [ ] **HDL-01 (L, candidate) — Add a VHDL/VHPI backend.** Implement the
  `Simulator` trait/registry backend and its qualification profile. **Done
  when:** an independently available VHPI simulator passes an explicit,
  documented profile; xezim remains unaffected.
- [x] **HDL-02 (L) — Coordinate e and HDL schedulers automatically.** Define
  the synchronization contract for events, time and run control instead of
  requiring explicit `hdl_run` boundaries. **Depends:** TMP-01, TMP-03,
  HDL-04. **Done when:** mixed e/SystemVerilog tests demonstrate the
  documented ordering without manual scheduling assumptions. Wave 44:
  `hdl_sync(ticks)` runs the simulator at every virtual cycle boundary, with
  the contract in [HDL_QUALIFICATION.md](../docs/HDL_QUALIFICATION.md).
  Native order tests and an injected-history twin pass. The live `sync`
  profile case passed in CI job `check-hdl-profile` at 39c9236 (runs
  52207676116 and 52207674482).
- [x] **HDL-03 (L) — Generalize signal transport.** Support packed vectors
  and MVL values beyond the signed 32-bit profile, including X/Z read/write
  semantics. **Depends:** LANG-01. **Done when:** widths, direction and
  unknown values have transport and diagnostic fixtures. LANG-01 (wave
  35) now supplies `numeral::MvlVector` and `Value::Mvl`, so vector values
  to transport exist; the bridge still rejects them with E0429. Wave 29 (LANG-13)
  samples event-port edges as 9-state MVL values on the injected-history
  path; the real xezim bridge still transports integers only. Wave 39
  (partial): packed four-state vectors cross simple ports through the
  `CAPS`/`GETV`/`SETV` bridge extension, with width diagnostic E0800 and
  injected-history tests (`tests/hdl_vector.rs`). The live xezim half passed
  in CI job `check-hdl-profile` at 8ec6412 (runs 52058996588 and
  52058991252). Wave 40 (partial): a plain integer written to a simple port
  or `'path'` expression reaches signals wider than 32 bits, and values up to
  `0xffff_ffff` reach a 32-bit signal, through `SETV`; `'path'` reads and
  event-port sampling read X/Z like a port; the injected history applies the
  live rules (`tests/hdl_vector.rs`, unit tests in `src/hdl.rs`). The live
  `port-write` case passed in CI job `check-hdl-profile` at d52901a (runs
  52181589744 and 52181586779), with the `vector` fixture. The remaining
  bridge limits are HDL-09. See
  [HDL_QUALIFICATION.md](../docs/HDL_QUALIFICATION.md).
- [x] **HDL-09 (M): Lift the remaining bridge value limits.** `hdl_get` and
  `hdl_set` are integer only and limited to 32 bits, `MVL_U`, `MVL_W` and
  `MVL_N` cannot be written, and reading a signal wider than 256 bits ends
  the session. **Depends:** HDL-03. **Done when:** `hdl_get` and `hdl_set`
  carry wider values, the three states have a defined write mapping or a
  documented permanent rejection, and a signal wider than 256 bits is read,
  or rejected without ending the session, each with transport fixtures. Wave
  44: `hdl_get`/`hdl_set` carry what `'path'` carries, `MVL_U`/`W`/`N` writes
  are permanently rejected, and a signal wider than 256 bits is refused
  without ending the session (owned transport double and injected twins).
  The live `mvl`, `wide`, `overflow` and `wider` cases passed in CI job
  `check-hdl-profile` at 39c9236 (runs 52207676116 and 52207674482).
- [x] **HDL-04 (M) — Define precise e/HDL event ordering.** Resolve
  read-after-drive/clock-step behavior and document the sampling point at
  each scheduler boundary. **Done when:** event ordering is specified and
  tested for immediate, NBA and multi-item cases. The xezim profile now
  documents the post-NBA checkpoint contract, and `event-ordering.e` pins
  immediate reads, zero-delay steps, one-tick advances, delayed NBA updates
  and multiple signals per snapshot. General IEEE 1647/1800 ordering remains
  out of scope; mixed temporal trigger wiring is TMP-10.
- [x] **HDL-05 (M) — Qualify large delays.** Test delays beyond the current
  0/1-step profile, including simulator maximum-time behavior and 64-bit
  boundaries. **Done when:** supported delay ranges and failures are
  explicit in the profile. The transport/API boundary is now pinned: e
  rejects negative delays with E0402, and session tests cover `0` and
  `u64::MAX`. Simulator-specific maximum-time limits remain outside the
  profile's claims and are documented as such.
- [x] **HDL-06 (M) — Tag the bridge protocol.** Distinguish design output
  from bridge replies so reserved-looking design text cannot corrupt a
  session. **Done when:** adversarial output fixtures preserve framing.
  Wave 1 adds per-session `SESSION <tag>` negotiation and
  `E1647/1 <tag> <payload>` reply framing with adversarial output tests. The
  tag is framing, not authentication against a design that can read simulator
  stdin.
- [x] **HDL-07 (M) — Manage standalone process trees.** Extend owned-child
  cleanup to descendants for ordinary sessions, not only the qualification
  runner. **Done when:** timeout/abort tests leave no owned simulator or
  child process behind. Wave 1 uses Unix process groups for ordinary
  sessions; non-Unix retains the documented direct-child-only fallback.
- [x] **HDL-08 (S) — Make every finish path checked.** Remove or wrap the
  legacy error-ignoring `finish()` entry so cleanup failures surface through
  the checked E0408 path. **Done when:** no public native path silently
  discards simulator shutdown errors. Wave 1 removes the error-ignoring
  public finish path; checked shutdown reports process/status failures.

## 8. Browser sandbox

Sources: `docs/BROWSER_SANDBOX.md`, `docs/ARCHITECTURE.md` (WASM/browser
boundaries), `docs/ROADMAP.md` (M4).

- [x] **WEB-01 (L) — Support imports in the browser API.** Define source
  bundle resolution, dependency identity and diagnostics, including imports
  nested in `when` members. **Depends:** QUAL-03 for shared staging design.
  **Done when:** multi-file browser runs are deterministic and cannot escape
  the supplied bundle. Wave 27 adds `src/imports.rs`, one import resolver
  shared by the CLI and `sandbox::evaluate_bundle`. Bundles accept only
  normalized relative paths, at most 64 files and 256 KiB in total, and
  resolve imports only against bundle keys. ABI revision 2 adds
  `e1647_abi_revision`, `e1647_bundle_file_limit` and
  `e1647_execute_bundle`; the version-1 exports are unchanged. Cyclic
  imports report E0226 and chains deeper than 64 files E0227; bundle errors
  are `invalid_path`, `duplicate_path`, `missing_entry`, `bundle_limit`,
  `input_limit` and `invalid_bundle`. Evidence: `tests/sandbox.rs`,
  `tests/fixtures/wasm-api/bundle/` and the Chromium browser harness.
- [x] **WEB-02 (M) — Qualify additional browser engines.** Run the ABI,
  worker, cancellation and demo tests on Firefox and WebKit in addition to
  Chromium. **Done when:** CI records per-engine results and unsupported
  engines are named precisely. The harness takes `E1647_BROWSER_ENGINE` and
  the CI job is a three-engine matrix. The matrix passed for Chromium,
  Firefox and WebKit in CI run 50656470676.
- [ ] **WEB-03 (L) — Obtain an independent security review.** Audit worker
  isolation, host-message validation, resource accounting and the trusted
  wrapper boundary. **Done when:** findings are resolved or documented with
  severity and residual risk; the page no longer needs the unqualified
  “not a security audit” warning, or that warning links to the review.
- [x] **WEB-04 (M, candidate) — Decide host-capability expansion.** Either
  retain the explicit no-simulator/no-filesystem/no-network/no-user-callback
  diagnostics as permanent boundaries or design reviewed transports for
  them. **Done when:** the decision and rationale are recorded; no task
  implies silent support. Wave 10 records the permanent version-1
  no-host-capability boundary in `docs/BROWSER_SANDBOX.md`; embedders that
  need host services must use the native library and define their own trust
  boundary.
- [x] **WEB-05 (M) — Expose detailed coverage identities.** Serialize bucket
  identities and unsampled combinations where the schema permits, keeping
  null/overflow semantics explicit. **Depends:** COV-09. **Done when:**
  browser and native reports agree for the exposed detail level. Derived
  JSON now carries `bucketIds` parallel to observed combinations and an
  `unsampled` array for finite basic-bucket domains (capped at 65536),
  with null for unbucketed/nested/unbounded domains. Browser fixtures and a
  dedicated identity/unsampled test pin the output.
- [ ] **WEB-06 (M, candidate) — Build a solver-feature WASM variant.** Test
  the optional solver feature in the browser rather than only the bounded
  default build. **Depends:** GEN-01. **Done when:** feature parity and
  resource behavior are measured and documented.
- [x] **WEB-07 (M) — Tighten resource accounting.** Account for source
  compilation and result serialization before allocation where feasible,
  and define streaming/abort behavior for oversized output. **Done when:**
  quotas have adversarial tests and remaining browser-owned allocations are
  documented. `sandbox::to_json` now rejects oversized output before
  building components and rejects aggregate component sizes before final
  envelope assembly; an adversarial test pins the behavior. Source text,
  module compilation and browser-owned allocations remain outside the WASM
  cap and are documented as such.
- [x] **WEB-08 (M) — Define native `sandbox::evaluate` host limits.** Decide
  whether native library calls receive worker-style isolation, cancellation
  and deadlines or remain an explicitly non-isolated trusted-host API.
  **Depends:** WEB-03. **Done when:** the native and browser execution
  boundaries have equivalent documentation and tests for the chosen
  behavior. The version-1 decision is a synchronous trusted-host API with
  no worker isolation or deadline; callers enforce their own limits. The
  direct-call behavior is covered by `tests/sandbox.rs`; the boundary is
  documented in `docs/BROWSER_SANDBOX.md`.

## 9. Differential qualification and verification

Sources: `qualification/README.md`, `docs/VERIFICATION.md`,
`docs/STATUS.md` (“Differential qualification”), `docs/ROADMAP.md` (M1
corpus item and Part 2 notes).

- [ ] **QUAL-01 (M) — Qualify an authorized Specman reference adapter.**
  Supply and validate an operator-managed adapter for a licensed simulator;
  keep credentials and vendor output out of the repository. **Done when:**
  adapter protocol, tool identity, source/seed identity and evidence
  recording pass the documented contract.
- [ ] **QUAL-02 (M) — Compare the seven candidate cases live.** Run the
  manifest through the qualified adapter and record observations.
  **Depends:** QUAL-01. **Done when:** reports no longer say
  `reference-not-run` for these cases and any semantic differences have
  follow-up task IDs.
- [x] **QUAL-03 (M) — Stage imported dependencies for qualification.** Add
  deterministic source-bundle staging and hashing so cases need not be
  self-contained. **Done when:** native/reference runs receive identical
  bundles and mutation/escape attempts fail. Wave 1 adds explicit manifest
  dependency lists, complete-bundle hashes and identical staged bundles for
  both backends; import inference remains a separate follow-up.
- [ ] **QUAL-04 (M) — Complete the Part 2 reference session.** Record CRC-32
  settings and empty-real-extrema behavior listed in
  `qualification/PART2_SPECMAN_CHECKS.md`. **Depends:** QUAL-01. **Done
  when:** native CRC/extrema behavior matches or has documented fixes and
  regression tests.
- [ ] **QUAL-05 (M) — Qualify keyed-list duplicate/reference observations.**
  Complete the remaining Part 2 keyed-list checks and pin the observed
  duplicate/reference semantics. **Depends:** QUAL-01. **Done when:** keyed
  lookup, identity and duplicate behavior have reference-backed fixtures.
- [ ] **QUAL-06 (L) — Broaden the differential corpus.** Add independently
  authored cases across clauses, elaboration, temporal behavior, coverage,
  methods and generation rather than relying on two recorded examples.
  **Depends:** QUAL-01. **Done when:** corpus coverage is reported by
  feature/clause and limitations are explicit. Wave 8 adds native-passing
  list-query and method-composition candidates; wave 9 adds interface
  dispatch and static members, bringing the manifest to seven cases. Live
  reference comparison still depends on QUAL-01.
- [x] **QUAL-07 (M) — Make generation observations comparable.** Define
  deterministic, owned generation summaries so randomized object dumps do
  not remain outside comparison. **Depends:** GEN-01. **Done when:** the
  same seed and case produce stable comparable summaries on both backends.
  Wave 27 adds `"observation": "generation_summary"` cases with
  `summary_seeds`: each backend reruns the case at the same seed and at
  every summary seed, and any mismatch gives status `summary_unstable`.
  The e program prints only per-property counts of samples that satisfy
  constraint-implied properties. New cases `generation-hard-summary` and
  `generation-soft-summary` bring the manifest to nine. Native runs and the
  adapter protocol fixture pass; a live reference comparison depends on
  QUAL-01/QUAL-02. Native E0407 gaps found while authoring moved to GEN-16.
- [x] **QUAL-08 (M) — Validate adapter provenance.** Move beyond
  adapter-reported tool metadata where the host permits: verify executable
  identity/version/profile and record an owned fingerprint. **Depends:**
  QUAL-01. **Done when:** reports distinguish attested identity from
  operator assertions. Reports now carry a runner-computed
  `reference_launcher_sha256` plus `reference_launcher_identity:
  runner_hashed`, while tool name/version/profile remain explicitly
  adapter-reported. The launcher hash does not claim to attest the
  simulator binary.

## 10. Deferred standard surface (candidates)

Sources: `docs/e1647-rs_IEEE1647-2019_migration_plan.md` section 3 and
`docs/REFLECTION_2019.md`. These remain candidates until explicitly pulled
into a milestone; semaphores are **not** in this list because clause 33
structs already landed.

- [x] **STD-01 (L, candidate) — Model TLM.** Support
  `interface_port ... using context, prefix=` and TLM socket changes.
  **Done when:** a scoped TLM model and independently authored examples are
  documented, or the exclusion remains explicit. Wave 49 closes it on the
  second branch: TLM is not modelled; `interface_port`,
  `tlm_initiator_socket` and `tlm_target_socket` member declarations
  report `E0744` (`tests/tlm_exclusion.rs`), and the exclusion is listed
  under the deliberate scope boundaries.
- [x] **STD-02 (M, candidate) — Implement Excel table readers.** Replace
  `excel_to_table()` / `read_table_from_excel()` stubs with a reviewed,
  dependency-conscious reader. **Done when:** supported formats/errors are
  tested and no proprietary reader is required. Wave 46: `.xlsx` is read by
  `src/xlsx.rs`, with no new dependency (`tests/excel_tables.rs`, workbooks
  from `tests/data/make_xlsx.py`). Missing sheets and tables, `.xls`,
  non-ZIP, truncated and corrupted files report E0401 at run time and E0136
  from `excel_to_table`.
- [ ] **STD-03 (M, candidate) — Implement messages/recording configuration.**
  Complete the clause 24.9 API beyond the three message hooks and
  message-manager tables. **Done when:** configuration affects recording in
  a tested, documented way. Wave 37 adds `set_config(message, ...)` options
  `verbosity`, `show_level`, `log`, `record` and `max_count`
  (`src/messages.rs`, decisions in
  [RUNTIME_CONFIG.md](../docs/RUNTIME_CONFIG.md); `set_config_max` applies
  to `max_count`; `RunResult.runtime_config.messages`; tests
  `tests/message_config.rs`, fixtures `tests/fixtures/message-config/`) and
  makes `message()` with no arguments report E0402 instead of panicking.
  Remaining: message-manager tables, transaction recording and
  `user_transaction` handlers (no lawful source yet); `messagef` and
  non-level first arguments are owned by STD-07.
- [x] **STD-07 (S): Complete `message` call forms.** `messagef` is not
  implemented and a non-level first argument to `message` is never filtered
  (found by STD-03). **Depends:** STD-03. **Done when:** `messagef` formats
  and filters like `message`, and a first argument that is not a level has a
  defined behavior or diagnostic, with fixtures under
  `tests/fixtures/message-config/`. Wave 38: `messagef(level, format, ...)`
  shares `format_outf` with `outf`; the first argument of `message` and
  `messagef` must be LOW, MEDIUM or HIGH, otherwise E0402 (an
  implementation decision recorded in
  [RUNTIME_CONFIG.md](../docs/RUNTIME_CONFIG.md)). Fixtures
  `tests/fixtures/message-config/{messagef,messagef-max-count,messagef-missing-argument,non-level-string,non-level-integer}`.
- [ ] **STD-04 (L, candidate) — Implement the full reflection model.** Add
  `rf_*` values, definition elements and the `rf_manager` singleton behind a
  coherent API. No remaining name-resolution dependency: the elaborated types
  and the declaration identity of their composed, inherited, `when`-view and
  template-instance members already exist in `Elaborated::names`. **Done
  when:** reflection queries work over the elaborated model rather than
  returning E0419 stubs.
- [ ] **STD-05 (M, candidate) — Complete the reflection iterator surface.**
  Implement unit/port iterator constructors, port traversal,
  `skip_field`, `skip_instance` and `with_ports`. **Depends:** STD-04.
  **Done when:** iterator filtering/traversal has independently authored
  fixtures and built-in-type extension rules are explicit.
- [ ] **STD-06 (L, candidate) — Implement encryption (clause 34).** Define
  the supported encryption/decryption workflow and its lawful test assets.
  **Done when:** standard-referenced behavior is implemented without
  committing keys, proprietary examples or standard text.

## 11. Documentation and inventory hygiene

- [x] **DOC-01 (S) — Generate a current unsupported-name inventory.**
  Produce a checked list of E0405/E0419 names from source and map each to a
  task ID or candidate exclusion. **Done when:** the list is reproducible and
  LANG-11/EX-06 can use it as their completion checklist.
  Inventory: [UNSUPPORTED_NAMES.md](UNSUPPORTED_NAMES.md); generator:
  [../scripts/unsupported_names.py](../scripts/unsupported_names.py).
- [x] **DOC-02 (S) — Remove stale roadmap wording.** Update old statements
  such as “No event-driven scheduling” and superseded expression-form gaps
  so they match the detailed current status. **Done when:** ROADMAP no
  longer contradicts STATUS/ARCHITECTURE.
- [x] **DOC-03 (S) — Keep this plan synchronized.** Add the task-ID update
  rule to the pull-request checklist and link every newly discovered gap to
  a task or the scope-boundary appendix. **Done when:** no new documented
  limitation lacks an owner task or an explicit non-goal.
  `CONTRIBUTING.md` now requires task IDs in every PR and same-change
  checkbox/status updates.

## Deliberate scope boundaries, not scheduled defects

The following are documented choices or external limits. They should not be
reported as implementation failures, and changing them requires an explicit
product decision rather than routine cleanup:

- **IEEE 1647-2019 only.** There is no 2016 mode or per-revision test split.
  Legacy material is shared-subset/differential evidence only.
- **No TLM model.** TLM ports and sockets (STD-01) are excluded and report
  `E0744`.
- **No conformance or commercial-compatibility claim.** A green corpus is
  evidence about that corpus, not about the whole standard.
- **Resource bounds are not standard restrictions.** Coverage's 65536-based
  caps, bounded solver domains, scheduler budgets, browser quotas and HDL
  exchange limits must be surfaced as implementation limits. Raising them
  is worthwhile only with a concrete use case and tests.
- **Unbounded obligation windows ending at run end** are clause 12.3.3
  semantics, not a temporal bug.
- **Semaphores are implemented.** They must not be reintroduced into the
  deferred clause 33 list.
- **Built-in base extension is restricted.** `any_unit` is the extendable
  predefined base; `any_struct` and sequence bases are rejected rather than
  silently dropped because they have no composition path.
- **Browser trust model.** The demo is local, the ABI assumes a trusted host
  wrapper, background-tab timers are not hard real-time, and worker isolation
  is not a whole-browser memory/security guarantee. WEB-03 and WEB-07 cover
  the corresponding assurance/accounting work.
- **HDL qualification profile.** Signed 32-bit transport, the pinned xezim
  version, explicit step boundaries and image fingerprints describe one
  concrete profile, not general simulator conformance or build attestation.
- **Qualification trust boundary.** Adapter tool metadata is operator
  supplied, the runner does not automate EDA Playground login/CAPTCHA/
  licensing, and terminating an adapter does not prove remote descendant
  cleanup. QUAL-01/QUAL-08 and HDL-07 address the actionable parts.
- **Historical documentation is evidence.** Older verification-log entries
  cite 2016 and earlier approximations; do not rewrite them to make current
  claims look cleaner.

## Source map

| Document | What it contributes to this plan |
| --- | --- |
| `docs/STATUS.md` | Pipeline status, explicit “What does not work yet”, profile and qualification scope |
| `docs/ARCHITECTURE.md` | Consolidated remaining boundaries and module-level approximations |
| `docs/ROADMAP.md` | Milestones, detailed historical limits and migration completion state |
| `docs/e1647-rs_IEEE1647-2019_migration_plan.md` | Deferred/out-of-scope 2019 standard features and task conventions |
| `docs/BROWSER_SANDBOX.md` | Browser API, engine, resource and security boundaries |
| `docs/HDL_QUALIFICATION.md` | xezim profile limits, protocol, lifecycle and provenance |
| `docs/REFLECTION_2019.md` | Reflection and iterator stubs |
| `qualification/README.md` | Adapter, corpus, differential evidence and Part 2 gaps |
| `src/*.rs` module headers | Concrete unsupported forms, approximation boundaries and E0405/E0419 stubs |
