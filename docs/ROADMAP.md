# Roadmap

The IEEE 1647-2019 migration phases below are complete; the broader
milestones remain partial. Recent work adds conservative type checking
(including coverage options and nested expression/temporal traversal),
bounded polynomial constraint solving and streaming temporal rule monitors. Remaining work includes full name
resolution/type inference, general temporal sampling timelines, continuations for scoped
actions, the remaining coverage options,
general constraint solving, differential qualification, HDL event
ordering and broader browser qualification. Completed migration checkboxes do
not imply full language support or IEEE conformance.

The task-level breakdown for every documented remaining gap — stable IDs,
dependencies, acceptance criteria and deliberate scope boundaries — lives in
[../spec/REMAINING_WORK.md](../spec/REMAINING_WORK.md). Move its checkboxes
in the same pull request that lands the work.

## M0 — Repository and infrastructure
- [x] Rust package, README, license, tests, CI definition
- [x] First tokenization smoke tests
- [x] Verify CI and tests on GitHub (fmt/clippy/test green on ubuntu-latest
      since PR #2)

## M1 — Language frontend
- [x] Expand lexical grammar: keyword recognition, e operators, sized/unsized
      based numerals, `0x`/`0b` literals and reals, with golden fixtures and a
      set-equality cross-check against the MIT-licensed reference grammar
      pinned under `external/`. `<'` / `'>` are code-segment markers
      only in the first column of an otherwise blank line; prose outside
      those segments is skipped, and a file with no begin marker is all
      code. Decimal `K`/`M` multipliers, `0c"..."` character literals,
      and MVL digits in non-decimal based literals are tokenized.
      Based and MVL literals now evaluate under the `src/numeral.rs`
      profile (LANG-01), with MVL vector operators, typing and width
      checks (LANG-29)
- [x] Build AST and parser for a declared subset: `struct`/`unit`/`extend`/
      `type` with `like` (when-modifier prefixes recorded on the
      declaration; user `extend global` is rejected per clause 4.4.2.2),
      fields (name groups, `%` physical and `!` do-not-generate),
      scalar/list/named types, enumeral types, `keep`/`keep soft` and
      `keep bind`, `when` subtype members (`value'id` modifiers),
      `simple_port`, `event` (trigger stored as written), `on` members
      (clause 11.2: dotted event path and action block; extension is a
      repeated declaration), `import`, literal `define`, macro
      definitions (clause 15.2/15.3:
      `define <name'category> "match expression" as [computed] { body };`
      — header, pattern and raw body tokens recorded; the
      match-expression grammar and expansion are later milestones),
      scalar type declarations (`type name: <type>;` — the underlying
      representation recorded), and
      `sequence ... using` (synthesized into a type, a driver unit and a
      kind enum). Methods have parameter lists,
      optional `@event` TCM suffixes, and statement bodies: local `var`,
      assignment (including quoted HDL paths), calls, indexing, `return`,
      braced `if`/`else if`/`else` (optional `then`), `while` with
      `break`/`continue`, `for each` (including `using index (idx)` and
      `in reverse` bindings) and `for i from .. to [down] to`, `case`,
      `check that`, `wait`, `emit`, `start`, `compute` (executed inline
      like `start`), sequence `do`, `print`, `gen`, `stop_run`. Method
      bodies may be `is empty` or `is undefined` (both body-less);
      parameters may be untyped. Expression precedence matches clause 4.6
      Table 12, including `is [not] a <type> [(name)]` (runtime check is
      exact-name or `like`-chain; a true match binds `(name)`) and the
      `~` / `!~` string-match operators (runtime
      evaluation covers native patterns and `/.../` AWK-style regular
      expressions with a linear-time matcher; malformed or unpinned
      pattern forms report `E0410`; `$0`–`$N` captures are not set).
      Template type declarations (clause 8.2) parse: `template
      [package] struct|unit name of <params> [like base] { .. }` with
      `<tag'category>` parameters and defaults — formals
      (`<type>`), template references (`deque of int`) and keyed lists
      (`list (key:it) of t`) are recorded in type positions.
      Template extensions (clause 8.6) parse too (`template extend
      name of <params> { .. };`, the extension's own parameter list
      recorded). Instances monomorphize (clause 8.7): every used
      `name of (actuals)` materializes a struct named by the canonical
      rendering of its actuals, with the actuals substituted for the
      formals in field types, method signatures and method bodies
      (type positions inside actions — `new <template> of <type>`,
      casts, `is a` checks, local types — substitute, and every
      instance a body names joins the worklist), trailing
      parameters filled from their defaults (defaults referencing
      earlier formals substitute through). A template derived from another
      template composes the concrete base's substituted members and matching
      extensions before synthesizing its own when views. Ordinary structs
      and units can also derive from a parameterized base, directly or
      through a named descendant. Identical actuals
      share one instance, and template-typed fields generate and dispatch
      under it. Each template extension applies to an instance when every
      actual complies with the extension's parameter specifications
      (8.7's NOTE 3): the prose-named `scalar` and `enumerated`
      categories check the actual's shape (8.2.2's full category table
      is an image, so any other spelling reads as the specific-type
      form and can only ever mismatch), the original template's own
      parameter categories stay unvalidated (8.7's NOTE 2), and an
      extension with a mismatched parameter count reports `E0304` and
      does not apply — a complying extension's fields, constraints,
      methods and `on` blocks substitute the extension's formals with
      the instance's actuals and append. Typed `new
      <named-or-template-instance> [with { .. }]` instantiates and
      runs the `with` assignments (clause 6.3); untyped `new` uses known
      variable/assignment/field/parameter/return contexts and diagnoses
      unavailable instance contexts. Coverage groups (clause 14.2)
      parse, are recorded, and collect: `cover <event> is [also]
      { item/cross/transition entries; option entries }` and `cover
      <event> is empty;` — item types and sampled expressions are
      structural, every `using` option clause and group option entry is
      recorded verbatim. The coverage data model (`src/coverage.rs`)
      merges `is also` extensions into their base group, parses
      `using ranges = { range([lo..hi], "label"); .. }` into explicit
      buckets, applies the 14.3 defaults (16 integer buckets, two
      boolean buckets), samples item values when the group's event
      fires, and grades covered-buckets-per-item (`run --coverage`
      prints the report). Derived items collect too: `transition item`
      derives previous→current pairs from the base item's consecutive
      samples (14.5, n samples → n-1 transitions, graded over the
      base's ordered bucket pairs) and `cross a, b` records every
      combination of the crossed items' bucket labels (14.4, graded
      over the cross product); unbucketed sources count without
      grading. Per-instance coverage grades per bucket with holes
      (14.3.2), the option entries the prose defines apply
      (`at_least`/`weight`/`per_instance` at item and group level,
      `no_collect`/`instance_no_collect` hiding the un-presented
      group/item per 14.2.2/14.3.4, the cross/transition `name`
      option per 14.4/14.5), and the 14.9 configuration is honored
      through the builder API (`max_int_buckets`, the coverage mode);
      runtime configuration enables collection. Per-unit-instance
      groups and group/basic-item `when` filters run; full option type
      checking, general real predicates, and composite derived-item filters remain
      unfinished.
      Predefined non-scalar types `file` and `event` are accepted in
      type positions; `for each <type> (v) in list` records the element
      type filter. Simple macros expand (clause 15): `define <name'
      category> "pattern" as { body };` compiles the match expression
      (15.4 — escaped literal terminals, `<[tag']type>` non-terminals,
      `[ ]` option, `( )` grouping, `|` alternation) and a pre-pass
      over the token stream expands every invocation site with
      backtracking matching (15.5.2) and parameter substitution
      (15.6), later definitions taking priority (15.5.1); bodies may
      invoke other macros, and computed bodies (15.3) evaluate at
      match time over a restricted statement subset (`var`/
      assignments, braced `if`/`else`, `return`, the implicit
      `result`; string parameters (their matched text), string
      and integer literals and arithmetic, list literals and indexing,
      boolean operators, `else if`, comparisons and a fixed set of
      side-effect-free methods); `reject_match()` and any
      unevaluable construct decline the definition so the next
      lower-priority definition applies, and the returned string
      tokenizes into the expansion. Matching is token-based (literals
      match one token each). `name`, `num`, `string`, `exp`, `type`,
      `action`, `statement`, `struct_member` and `block` captures are
      validated, after expanding nested invocations; `file`, `cmd` and
      unknown categories (E0821) and group repetition (E0820) are
      documented non-goals.
      Computed bodies beyond the subset (`is a` checks, unknown
      methods, sized literals) decline.
      `expect`/`assume` members (clause 11.4) parse their
      temporal expressions into the clause 12 grammar
      (`TemporalExpr`: `@event` atoms, `cycle`, `true(exp)`,
      `change/rise/fall(exp)` edge samples, `{;}` sequences, `=>`
      yield, `and`/`or`/`not`/`fail`/`eventually`, `[n]*`/`~[l..h]*`/
      `[l..h]*` repeats, the `te @event` sampling operator and
      `detach(te)`, `delay` and
      `exec`) with the `else` failure
      body parsed as ordinary actions, and temporal `wait` statements
      parse the same grammar (13.2.4, including the readability-only
      `until`), as do the `sync` synchronization actions (13.2.3, bare
      and TE forms). The temporal-engine core
      (`src/temporal.rs`) propagates the sampling event to sampled
      normal form (12.1.4) and evaluates tight satisfaction (12.1.1.2)
      and last-point success (12.1.1.12) over explicit finite paths
      (12.3) through caller-supplied expression callbacks — the
      interpreter drives it over the run's event log under the clause
      13.2.2 scheduler (see M3); the remaining timeline boundaries are
      TMP-01–TMP-12.
      `select { weight : choice; .. }`
      distribution
      expressions (clause 10) parse — weights structurally, choices
      verbatim — and the rejection sampler applies them (10.3.12.3):
      an arm is chosen with probability weight/(sum of all weights)
      over the field's current range, and `min`/`max`/`edges`/`others`
      and `normal(center, stddev)` map the choice to a value; choices
      evaluate constant integer expressions over the recorded tokens,
      including `define` names and predefined integers. Weight totals
      use checked arithmetic and support draws beyond 64 bits.
      Choices also accept values, range lists and `pass`, draw within
      the field's legal range and redraw on each attempt; a `select`
      ranks below the other soft constraints. Unevaluable choices
      report `E0426`, and an action-position select (`var x = select
      ...`) evaluates at runtime (GEN-06).
      Preprocessor directives (clause 21): `#ifdef` / `#ifndef` /
      `#define` / `#undef` / `#else` in statement, struct-member and
      action positions — `#define` records the flag and applies the
      21.3 replacement rules as a token pre-pass (the replacement
      text substitutes for every occurrence of the name in subsequent
      code, except inside string literals and the directives
      themselves; substitution is rescanned with cycle/depth bounds,
      backtick names normalize to plain rule keys, and imported files
      share replacement/flag state in include order), `#else` flips the
      included side of a conditional (both `} #else { .. };` and `}; #else {
      .. };` spellings; the 21.3 syntax examples are images in the
      local redline copy, so only the prose is implemented), and
      excluded branches are skipped without parsing. Spanned
      diagnostics and declaration/member/statement-level recovery. The
      CLI resolves `import a.b` to `a/b.e` or `a.b.e` beside the source
      and checks the merged declarations. The parser accepts a
      when-qualified template instance, including chained qualifiers.
      Remaining gaps include actual-category validation for original
      templates (8.7, NOTE 2), the full match-expression grammar
      (clause 15.4), and the remaining clause 14
      coverage model —
      general real predicates and general constant/type resolution,
      `never` and remaining derived-item filters;
      full option type checking;
      runtime configuration categories/options
      beyond coverage mode, `max_int_buckets`, `at_least` and
      `check_illegal_immediately` —
      the clause 12/13 temporal
      engine's remaining simulation integration (the scheduler itself
      has landed; see [STATUS.md](STATUS.md) and the next M3 item) —
      the scheduler runs
      started TCMs concurrently and waits/sync suspend, `@`-triggered
      TCM invocation gates the entry on the declared sampling event's
      occurrence (17.1.2), and `@sim`/event-port edge sampling
      (11.1.4.2, 9.7.3) fires at the scheduler's cycle boundaries
      through a real session or the injected signal-history test seam,
      including `@sim`-only `or` lists, `cycle`, `true(exp)` and grouped
      guards (TMP-08, live-HDL check passed in CI) —
      suspension re-entry reaches every compound statement now (waits
      inside `if`/`case`/`for`/`for each`/`repeat until` bodies suspend
      and resume through the statement-path cursor), while re-entry
      into statement-position method calls and `compute` preserves
      callee frames, arguments and composed-body positions, including
      recursive helpers and blocking resource calls. Scheduled instance
      calls in value expressions retain completed operands, receivers,
      arguments and results across suspension, including runtime-resolved
      receivers. List callbacks resume after a
      suspension (EX-03); scoped actions and observation remain atomic
      (classified in the
      [suspension legality matrix](ARCHITECTURE.md#suspension-legality-matrix)) —
      simulator time units for
      `delay`, select
      choice policies beyond the constant-expression subset (the
      full choice-expression grammar and soft-order interactions),
      `$1`-`$27` match captures, and cross-file include-order visibility now
      shares replacement/flag state in include order. Remaining preprocessor
      limits are the documented cycle/depth bounds.
- [x] Disambiguate adjacent tick-qualified names from apostrophe numerals:
      `when active_state'flag` and numeric-looking suffixes such as
      `p.active_state'hFF` retain separate tick/name tokens. Complete standalone
      numeral spellings remain numeric; partial numeric prefixes no longer split
      an identifier. Simple closed quoted HDL path tokens retain their quotes.
      Whitespace-separated complete radix forms retain numeral interpretation;
      escaped/indexed HDL path grammar is outside this lexical milestone
- [~] Add symbol resolution, types, diagnostics — well-formedness
      checks (duplicate declaration/field names, duplicate
      parameters/local variables/enumerals, unknown named/`like`/`extend`
      types including method signatures and `list of` elements, unknown
      `keep` identifiers checked against fields and enumerals, zero
      widths). The check runs on the import-merged declaration list.
      The post-composition conservative type pass (`src/typing.rs`)
      checks methods, field initial values, constraints, `on` bodies and
      coverage items, including synthesized when views. E0220–E0223
      report definite incompatible values, missing members, non-list
      indexing and invalid operands; unknown types stay silent.
      Declared parameters bind within each method; local `var x := e`
      declarations propagate known initializer kinds, homogeneous list
      element kinds and equal-kind conditional branches (clause 18).
      Scalar/list aliases resolve with bounded recursion. Unknown or
      ambiguous kinds and custom numeric dispatch remain conservative;
      there is no flow-sensitive inference, and interprocedural inference
      covers untyped parameters only (TS-02, partial). Coverage
      Boolean options now report definite mismatches in their owner,
      sampled-source and selected-unit contexts. Constant scalar defines,
      numeric list aggregate results and CRC-8 window arguments carry
      known kinds. Composite predicate operands and other option types remain
      unfinished. Every value use is bound under the runtime's frame rules
      (TS-01), and unresolved names are static diagnostics (TS-11). The pass traverses statement
      values and nested operands, including membership, casts, bit slices,
      tables, typed/untyped `evaluate` bodies, `new ... with` initializers
      and temporal rule/wait values. New initializers use a fresh frame;
      evaluate locals shadow and restore caller bindings. Known result
      kinds propagate for explicit evaluate, slices and in_table. Call
      arguments are inferred once, preventing duplicate nested diagnostics.
      Known declaration/assignment/field/parameter/return contexts now type
      untyped evaluate/new bodies, including indexed/static targets and
      qualified calls. Result metadata persists through TCM suspension;
      expression bodies and calls isolate outer hints. Template-instance
      kinds propagate and concatenation inference flattens list operands.
      Known list indexes and membership containers/element kinds now receive
      definite-kind checks; sets retain a kind without scalar-domain metadata.
      General bidirectional inference, full set-domain/numeric checks,
      pre-elaboration type-expression checking and general flow-sensitive narrowing
      remain incomplete. Retained type annotations now traverse widths, keyed-list
      keys (with an element-typed it), template value arguments and unresolved
      typeof/typeof_item expressions. Known non-integer width kinds report E0223;
      parameters bind before dependent annotations are checked. Type-position
      hints and conditional binding effects stay isolated from surrounding values.
      Explicit is-a binding kinds propagate on proven true/false guard paths,
      including lazy and/or/implication operands, branches, while bodies,
      check failure actions and ternary arms. Joins retain only agreed kinds;
      possible replacement bindings invalidate stale local kinds. Registered
      static fields and qualified call signatures now retain kinds. Static
      initializers/methods/handlers are checked once in their declaring
      scope, with omitted extension annotations inherited from the prototype.
      Bare static-field writes and alias defaulting are corrected. Bare calls
      in static scopes resolve in the declaring type and its ancestors.
      Full signature-equivalence checks remain a gap.
      Present concrete implementation prototypes now receive E0311 for definite
      interface contract mismatches (arity, annotation presence, scalar/list/
      nominal kinds, known widths, return types and static implementations).
      Lookup follows effective interfaces, like bases and extend blocks;
      missing implementations remain runtime E0414. Constant integer ranges
      compare through aliases and normalized scalar widths. Symbolic bounds,
      template/conditional-only implementations and general equivalence
      remain conservative. Composed extension blocks now report E0225 for
      definite arity, explicit parameter/result type or static-prefix changes;
      omitted annotations inherit. Checks include when views, static registries
      and substituted templates. Static registries compose declarations before
      extends even when the extend appears first in the file
- [x] Differential corpus against an authorized reference simulator where
      available — CI compares two source-pinned programs with their
      observations from authorized Specman 2025.03 runs. It compares all
      16 deterministic observations from the arithmetic and methods case
      and the literal and completion observations from the generation
      example. New candidates can run through the manifest-driven reference
      adapter. The seven candidates still await live Specman
      comparisons. See [qualification/README.md](../qualification/README.md).

## M2 — Elaboration and randomization
- [x] `extend`, `when`, units, structs and inheritance — native elaboration
      for the supported execution subset: `like` chains and `extend` blocks fold into one composed
      member list per type (`src/elab.rs`, `e1647 elab`), with
      inheritance-cycle, cross-declaration duplicate-field and
      unmodified-method-redefinition diagnostics. Qualified `when` field
      access preserves full value/field pairs and prefers views whose
      determinants hold. It initializes non-generative fields from their
      declarations and discards rejected generation candidates.
      `simple_port` members carry HDL paths taken from `hdl_path()` constraints, and
      `sequence` declarations are recovered into `Elaborated.sequences`.
      `on` members compose through the same fold, base types first and
      extends in declaration order — `on <port>$` members (clause
      11.3) included: event ports declare as `name: <dir> event_port
      [is instance];` (9.5), the `$` access operator names the port's
      event (9.5.2), `emit p$;` triggers the port, and the 11.3
      restriction holds — wait/sync/start/compute inside an `on`
      action block report `E0210`, at any statement depth including
      `repeat ... until` bodies (EX-08) and `evaluate`/`new ... with`
      bodies (EX-09), including bodies in `select` choices and temporal
      operands (EX-10); `select` choice `evaluate` bodies report
      `E0123` and waits in sampled temporal operands report `E0229` at
      check time (EX-11). Event ports joined by `keep bind` share
      occurrences, once per sampled edge, and event-port edges sample
      9-state MVL values (LANG-13). Bound simple ports share one value;
      conflicting HDL paths or an event port in a simple port's bound
      set report `E0427` (LANG-20). Event-port sampling honors
      `remap_hdl_path()` (LANG-23). Port direction and element type are
      checked (`E0428`/`E0429`, LANG-22) and method ports connect
      (`E0430`/`E0431`, LANG-19).
      `when` subtypes (6.7) resolve:
      each block (`when BUSY'kind`, the corpus's `when NO_CONSTRAINT
      env` space form, or a chained `when LO'kind HI'sel`) synthesizes
      a subtype view named with its values space-joined before the
      base (`LO HI pkt`) — the base's composed members with the when
      block's appended, marked with every (field, value) pair — and
      when-qualified field types (`f: LO pkt`, chained
      `f: LO HI pkt`) instantiate that view, so the when members
      (fields, constraints including select distributions, methods, on
      blocks) apply for those instances; a `when` member nested inside
      a when block applies on top of the enclosing view (a further
      combined view, budget-capped). Instantiated templates synthesize
      these views after substituting their actual parameters. Matching
      template extensions contribute to the same branch when the subtype
      modifiers agree. Template fields, HDL port paths, handlers, coverage
      item expressions and temporal expressions use the substituted values.
      `is a` checks use live determinants
      on base and `like` instances. Generation holds the selected
      determinants while solving coupled base and active-branch fields.
      Reduced ranges and sibling field values use declaration-specific
      storage. Event declarations, `on` actions, HDL event ports, coverage
      groups and temporal rules follow the live view. `start` and `compute`
      retain the selected method and entry event across suspension.
      Independent active branches can jointly constrain their shared fields
      with parent-only scalar predicates or solve supported integer,
      Boolean, list-length and list element constraints over shared and
      branch-local fields together. List indexes can use literals or
      arithmetic on inputs held fixed during generation. In a mandatory
      joint constraint, a list index can use up to three generated nonnegative
      integers and multiple nonnegative fixed offsets. A generated field
      can be multiplied by a fixed stride from one to eight. Addition and
      subtraction combine these terms, including nested differences whose
      lower bounds rule out unsigned wraparound. The joint model
      considers at most eight valid slots. Generated indexes can select from
      lists held fixed during generation using their current contents.
      A ternary with a fixed Boolean condition lowers only the selected
      arm. Logical AND, OR and implication also skip their right operand
      when a fixed Boolean left operand determines the result. Guards
      can combine scalar comparisons, integer arithmetic and Boolean
      operators over definitions and fields held fixed for the solve.
      Skipped reads impose no index or list-length bounds. When a read needs
      a generated Boolean field as a guard, the solver tries both values
      with separate bounds and retains the first valid assignment. It can
      split on up to four named guards, including a negated field. Soft
      constraints are relaxed only after testing all supported guard choices
      with those constraints enabled.
      A direct index can use a bounded signed generated field. Negative
      values are excluded from the slot choices. An unscaled signed
      field can also be combined with a bounded fixed operand using
      addition or an outer subtraction. The final slot must be in bounds.
      Each sibling retains its own local bindings and reduced
      ranges. The solver uses supported range constraints to find a feasible
      scalar assignment.
      Generation then computes each complete reduced range. For an inherited
      field, it intersects the parent and sibling contributions in their
      original views and stores one result at the field's declaration.
      Unsupported shapes still use staged generation. The conservative type
      pass checks composed views.
- [x] Constraint IR for bounded-integer `keep` expressions. `src/solve.rs`
      translates conjunctions of linear comparisons over bounded integer
      fields into a solver problem; range membership (`x in [lo..hi]`)
      translates to the two comparisons; unsupported shapes fall back to
      rejection sampling. Disjunctions (item-list membership, `||`) and
      negation trees translate. Linear disjunctions nested within
      conjunctions expand into flat branches for Pumpkin, with a limit
      of 64 combinations. Bounded polynomial problems of degree
      up to four use feature-independent enumeration with capped domain
      products. Enumeration selects the seed-indexed satisfying assignment.
      Coefficient and constant overflows defer to the fallback sampler.
      Comparisons involving a bounded field divided by a positive
      literal translate into a range, including signed dividends.
      Remainder equalities over nonnegative dividends expand into up to
      64 matching values. Larger sets of
      matches use a bounded quotient in Pumpkin. Inequality, negation,
      and ordered comparisons constrain the residual from that quotient.
      Signed remainder constraints use truncating division and a signed
      residual. Signed fields also accept negative literal divisors.
      Implication uses runtime evaluation. The IR models mathematical
      integers. Matching every interpreter precision and signedness rule
      remains open, along with wide domains, general division and modulo,
      and global constraints. Every `keep` is classified (GEN-07): value
      constraints gate `gen`; port `hdl_path()`, event-port `edge()`,
      `pack_options()`/`per_inst_cover()` and `keep bind` between the
      unit's own ports (or to `empty`) are recorded bindings/attributes;
      any other `keep bind`, `delayed()`, unit `hdl_path()`, non-event
      `edge()` and mixed attribute expressions report `E0424` at run start.
      `is instance` child units are generated after their parent under
      their types' constraints, with parent constraints rebased into the
      child and up to 32 tree attempts (GEN-13); `is instance` units in
      `when` views, `is inline` fields and the MAIN sequence started for a
      driver are generated too (GEN-17), with its `pre_generate()` and
      `post_generate()` hooks (GEN-19).
      `keep` predicates resolve literal defines, integer constant
      expressions in defines, and predefined integer constants. The solver
      folds named integer operands before translation.
      Connected field sets (10.3.6-10.3.7) scope generation, v1: `gen <obj>`
      inside a method gates the object with the enclosing instance's
      constraints that reference it — `p.v == select { .. }` rebases to
      `v == select { .. }` (depth-two paths; other shapes drop until
      full CFS lands), so when-view distribution policies drive field
      generation. Explicit `gen p`, `gen o.p`, scalar `gen` and
      `chosen_from` co-constraints also apply the instance's active `when`
      views' constraints (GEN-10). Under `solver-pumpkin`, later solves use
      per-solve seeds so sub-object retries reach enclosing constraints
      (GEN-14); the joint sibling solve includes active nested views'
      keeps (GEN-15), is reseeded per call (GEN-20) and leaves
      child-unit-path conjuncts to the unit-tree pass (GEN-21). Mixed set
      literals (`[3, 7 .. 9]`) work in `keep` and action expressions
      (LANG-21); cross-type enumerands report `E0223` and list sizes
      narrow through them (LANG-24), including member-path parts
      (LANG-25). Exhaustive small-domain tests compare the translated
      solution sets with the interpreter. An execution fixture verifies that
      a mixed supported and unsupported constraint uses runtime sampling
      and enforces the full predicate.
- [x] Pluggable constraint solver for the bounded integer IR. Built-in
      `enumerate` and optional `pumpkin` backends share the `SolverBackend`
      interface. `run --solver` selects a built-in backend, and library
      callers can provide their own implementation with `run_with_solver`.
      `auto` preserves the existing policy: enumeration for polynomial
      problems and Pumpkin for supported linear problems when compiled in.
      An unsupported result defers to runtime sampling. Tests exercise
      satisfiable, unsatisfiable, and unsupported problems on both backends.
- [x] Reproducible seeded randomized objects — `gen` is a seeded
      rejection sampler by default and, with `solver-pumpkin`, a seeded
      Pumpkin solve; values may differ between backends for the same seed
      (different algorithms), but runs are deterministic per backend.
      The CLI regression compares complete nested objects and lists
      across fresh processes, covering both implicit generation and `gen`.
      The rejection sampler narrows each field's sampling domain to the
      intersection of the type's constant range/equality constraints
      (without this, a constrained unsized `int` is unhittable in 1000
      attempts). Explicit integer widths above 31 bits use this sampler
      at the runtime width. Direct scalar field generation also narrows
      its fallback sampling domain using the owning type's hard bounds.
      Constant integer item lists constrain the fallback sampler to the
      exact permitted values, including in wide fields. `select` draws
      from those values and projects normal draws to the closest one.
      Constant `not in` intervals and item lists remove excluded integer
      values from the sampling domain.
      An `or` unions the integer domains of its alternatives for fields
      bounded in every branch. Object generation can choose a compatible
      branch before sampling related fields. Candidate validation checks
      the full disjunction.
      Integer `in_table` columns use exact unions of known cell values,
      intervals and reflected type sets. The generated tuple still has
      to match one complete row.
      Object generation samples correlated integer fields from compatible
      table rows before validating dynamic cells and other constraints.
      Integer subtype bounds apply through aliases to scalar fields,
      locals, list elements, and range-generated fields. The solver and
      `select` distributions use these bounds when choosing values.
      A `keep` conjunction can combine `select` with hard constraints;
      the fallback sampler verifies the hard conjuncts for each candidate.
      Generation relaxes `keep soft` predicates and distributions by
      priority (GEN-05): later-declared soft constraints win, and each
      site keeps the best satisfiable subset by priority, exact up to five
      soft constraints (earlier ones are grouped beyond that; at most 33
      passes per site including the final hard-only pass). The priority
      rule awaits reference-simulator confirmation.
      Explicit `gen` on a `chosen_from` target can also relax soft
      co-constraints using the same evaluated candidate list.
      Data fields are implicitly generated before `run()`
      (skipping `!` and unit-typed fields). Constant `list.size()`
      equalities, comparisons and intervals shape list lengths up to
      65536 elements. Unconstrained lists keep the default 0–3 slots,
      and a larger lower-only bound sets the generated length.

## M3 — Behavioral execution
- [~] Interpreter and method calling conventions — partial. Shared execution
      plans implement `is first`/`is also`/`is only` ordering, replacement,
      wrapper-local return, scalar parameter handoff and implicit result slots.
      Ancestor wrappers surround subtype replacements, including tested when
      views and templates. Atomic/static calls, suspended inline/started TCMs,
      lifecycle hooks and inline sequence MAIN use the same policies; full
      language execution and reference-simulator qualification remain gaps. The
      statement subset in `src/interp.rs` executes expressions, `var`,
      assignment, calls, `if`/`while`/`for`/`case`, `repeat until`
      (clause 20.2.3 — the body at least once), `break`/`continue`,
      `return`, `print`/`out`/`outf`/`message`, `check that` with a
      DUT-error count, `pack`, `append`, lists with the clause 27
      pseudo-method subset (the 27.3 modifiers
      `push`/`push0`/`add`/`add0`/`pop`/`pop0`/`insert`/`delete`/
      `fast_delete`/`clear`, the no-argument general forms
      `size`/`is_empty`/`exists`/`copy`/`reverse`/`top`/`top0`, the
      `min`/`max`/`min_index`/`max_index` extremes with optional per-item
      key expressions, the
      no-argument `sum`/`product`/`and_all`/`or_all` aggregates with
      their stated empty-list results, and `is_a_permutation`; the
      numeric expression aggregates and the predicate queries `has`,
      `count`, `all` and `all_indices`; the complete current list-query
      subset is in [../spec/STATUS.md](../spec/STATUS.md#list-queries),
      and remaining `E0405` fallbacks belong to EX-06/LANG-11),
      list containment with duplicate counts (4.11.6), scalar/list membership
      in integer/Boolean/enumeral sets, and
      struct instances, sequence `do` (generates the struct item in place
      with optional `keeping` predicates over `it.f`, `.f` and bare item
      fields, LANG-13), and `gen`. The optional `do`
      sugar on `if`/`while` — including the one-statement
      `if cond do <statement>;` form — parses and runs. Entry point is
      the built-in `sys` unit's `run()` methods, and implicit
      generation plus
      a MAIN sequence start also run when no explicit `run()` exists.
      Integers are stored unbounded `i128`; the 5.6.3 precision rules
      (the 2019 migration's Phase 7) truncate binary results to the
      32/64-bit modes where the operand static types pin them (untyped
      operand pairs stay unbounded). The clause 13.2.2 event-driven
      scheduler runs started TCMs concurrently (see the next item and
      [STATUS.md](STATUS.md)); sequence bodies declared as TCMs are scheduled
      too, with the `do`/`get_next_item`/`item_done` driver handshake and
      sub-sequences (EX-05)
- [~] Events, temporal expressions and time-consuming methods — started:
      event triggers are stored, `emit` records a firing and executes the
      event's `on` action blocks inline, in composition order (clause
      11.2; each block with a fresh locals frame on the owning
      instance), and `compute` calls a TCM synchronously. The clause
      13.2.2 scheduler runs concurrent TCMs: `start` enqueues a
      coroutine with the implicit sync cycle before it commences, and
      coroutines take round-robin turns that run atomically from one
      synchronization action to the next — `wait`/`sync` suspend (with
      the captured locals frame and a skip-cursor that re-enters `while`
      chains mid-iteration), and a cycle passes when nothing is
      eligible. The clause 12 temporal-engine core
      (`src/temporal.rs`) is driven by the run loop's timelines (the global
      `temporal_log` was retired in wave 38; monitors read through timeline
      cursors): `emit`
      records occurrences in per-cycle states, temporal `wait`s
      (`@event`, sequences, propositions, event repeats, with 13.2.4's
      readability-only `until`) re-evaluate at every turn against the
      grown timelines, a temporal wait unsatisfied for 1,000 cycles (or the
      5,000-cycle shared budget) reports `E0409`, and
      `expect`/`assume` rules (elaborated per type) stream through
      per-rule monitors at finalized cycle boundaries; invariants fail
      when violated, and obligation verdicts finalize when their windows
      close (12.3.3). A failed rule runs its `else` body (or prints the
      failure when there is none) as a check error. One global
      timeline. Proposition and repeat-bound values are retained per
      state and evaluation context: rules sample before a global cycle
      closes and at quit, and waits sample at each check, preserving
      their local context. Later matching uses recorded values. Raw
      `change`/`rise`/`fall` expressions sample Boolean, integer, enumeral
      and finite real values; non-finite real samples are not retained.
      Explicit event-clock gating and
      late-arriving clock samples for suspended waits are supported.
      Numeric rise/fall compare magnitude. The first observation establishes
      a baseline.
      Template value arguments substitute into temporal waits, syncs and
      rules, including failure actions and rules on matching template
      extensions. Each same-cycle occurrence of an event is its own
      sampling point; sampling points follow emission order. History keeps
      operand results, read at the sampling event's occurrence (TMP-02). MVL/custom-numeric edges, static edge-width checks and
      general event-specific and per-instance histories remain gaps.
      Suspension re-enters compound
      statements, including `if`/`case`/`for`/`for each`/`repeat until`;
      statement-position calls and `compute` carry call-stack
      continuations, including TCM entry-event waits. Scheduled value calls
      also carry evaluation continuations through assignments, conditions,
      arguments, receivers, returns, print parts and loop headers. Completed
      operator/formatting results do not replay. Scoped evaluate/constructor
      actions, static methods and `on` blocks remain atomic (list callbacks
      resume, EX-03);
      generation, coverage observation and check/expect failure actions are
      permanently atomic with `E0425`/`E0228` (EX-04); see the
      [suspension legality matrix](ARCHITECTURE.md#suspension-legality-matrix). Combined execution/typing fixtures verify saved parameter
      and return metadata through nested waits, resource calls, entry events
      and composed bodies. Compute arguments receive parameter hints. Physical
      event identities isolate owners across waits/entry clocks/edge sampling;
      bare/dotted/alias spellings agree without duplicate on/coverage work.
      Callee parameter scopes bind entry events. Each created instance owns
      rule monitors and failure/sample contexts; new instances join monitoring.
      Static temporal event paths parse. Rechecked waits preserve age and new
      waits reset it. Indexed temporal paths bind to the selected receiver
      where an attempt starts, and later attempts follow a rebound reference
      (TMP-04). Complete event-specific timelines remain a gap.
- [x] Coverage data model and reports — `src/coverage.rs`
      builds buckets and grades from the recorded groups (14.3's
      ranges/defaults, 14.6 merging), the interpreter samples on the
      group's event, derived items collect (14.5 transitions as
      previous→current pairs, 14.4 crosses over the sources' bucket
      labels), `per_instance = TRUE` grades per bucket with holes
      (14.3.2 — the group grade is the weighted instance grades plus
      the per_type bucket), `at_least`/`weight` apply from the option
      tokens (the group-level spellings included, 14.9.3/14.9.4), the
      `no_collect`/`instance_no_collect` options hide the group/item
      from reports while retaining sampling storage (14.2.2/14.3.4), the
      cross/transition `name` option renames the derived item
      (14.4/14.5), and `run --coverage` reports instances; the 14.9
      configuration is honored through the builder API
      (`max_int_buckets`, the coverage mode) and runtime `set_config(cover, ...)`.
      Default integer and Boolean buckets follow owner field types and
      scalar alias chains. Resolvable integer widths cap the default
      bucket count.
      Runtime collection starts disabled until enabled explicitly.
      Per-unit scoping follows the nearest requested unit in the field
      tree, including inherited units, flattened lists and unsampled
      instances. Group/basic-item `when` filters run in the owner context.
      Hidden sources remain available to derived items. The shared
      `per-unit-reporting.e` fixture verifies separate unit grades, hidden
      sources, and filtered transitions in the native CLI and browser API.
      The next milestone tracks remaining coverage option semantics and
      type checking.
- [x] Coverage configuration (14.9) and per-unit-instance options (14.2.2)
      for the supported sampler. The configuration record (`CoverageConfig`: the
      coverage mode per 14.2's NOTE, `max_int_buckets` per 14.3's
      bracket) is honored through the `build_with_config` builder API,
      and through `set_config(cover, ...)` (29.9). Modes `normal` and
      `count_only` collect; `off` pauses without clearing counts;
      Boolean values also control enablement. `max_int_buckets` accepts
      0–65536 before sampling; after sampling, changes report E0402.
      `set_config_max(cover, ...)` raises the numeric `max_int_buckets`
      and `at_least` options and shares the same validation and timing.
      Coverage callbacks reject requests that would rebuild the schema.
      Basic `per_instance` flags validate Boolean literals and inherit the
      composed group default unless explicitly overridden.
      `per_instance` and `no_collect` accept grouped Boolean literals.
      Flag and unit-scope assignments require a value after `=`.
      `per_unit_instance [= unit_type]` and `instance_no_collect` with
      `inst` collect and present per-unit data (14.2.2/14.3.4).
      Counts follow the physical unit when aliases move it to a new path.
      Structural option/scope errors are E0224. Unknown or unsupported option
      names are diagnosed at their declaration, including options placed on a
      group or item kind that cannot apply them. Other runtime configuration
      categories/options, composite-valued predicates,
      general real predicates, general constant/type resolution,
      remaining filter semantics and full option type checking
      remain gaps. Derived name options and range labels evaluate supported
      literal-string concatenation/grouping and decode runtime string escapes.
      Basic integer items use `radix = DEC`, `HEX`, or `BIN` for generated
      bucket labels, while explicit range names stay as written.
      Items without their own radix inherit the group's composed default.
      Crosses and transitions can override direct numeric source labels
      while preserving explicit names and the labels of nested sources.
      Enumeral items accept explicit ranges in declaration order and
      contribute ordered buckets to crosses and transitions. The schema
      follows named alias chains and resolves inline enumeral field types.
      Basic ignore/illegal predicates classify enumeral buckets by
      evaluating their declared members.
      Derived predicates can also classify direct enumeral sources,
      including previous and current values of a transition.
      Real items accept finite constant intervals with decimal bounds
      in reports and use their buckets for grades and derived combinations.
      Bounds and widths accept pure arithmetic and initialized real
      const fields, including aliases and qualified static references.
      Positive widths subdivide real ranges with exclusive upper bounds
      until the final bucket, which includes the range endpoint.
      An integral `range()` given as a mixed set literal makes one bucket
      over the union of its parts (COV-12); real items too (COV-13).
      Direct constant comparisons and Boolean combinations classify basic
      real buckets, including their open endpoints.
      Cross and transition predicates compare direct real sources using
      interval proofs, with bounded evaluation for unresolved regions.
      Basic and derived masks prove finite real arithmetic over intervals
      and subdivide unresolved regions within their classification budget.
      Invalid derived names report E0224; computed names participate in graph
      lookup and duplicate checking. Supported initialized const fields resolve
      after composition, including inherited fields and qualified static consts,
      in names/ranges/goals/weights. Pure integer/string dependencies fold to
      literal initializers shared with runtime storage. Resolution is bounded;
      alias chains resolve to the supported scalar representations. Known
      int/uint widths 1–127 and star widths participate when initial values
      already fit; no general storage narrowing is added. Runtime arithmetic
      shares representation/width resolution for direct operands, including
      static fields. Unresolved widths, enums, dynamic initializers and general
      constant expressions remain incomplete.
      Integral range widths and per-range goals run with
      range/item/group/global precedence; zero-goal buckets are ungraded
      and do not show holes. Explicit construction is capped at 65536
      buckets per item; checked i128 arithmetic diagnoses unsupported or
      overflowing parameters (E0224). Global at_least changes are allowed
      before sampling and report E0402 afterwards. Basic-item ignore/illegal
      and per-unit instance variants exclude observations and whole buckets;
      illegal values produce immediate or deferred DUT errors. Interval masks
      and bounded arithmetic classification preserve derived bucket identity.
      Cross/transition when, visibility, hit-goal and weight options run over
      basic and previously declared derived sources. Derived grades enter the
      weighted per-type aggregate in
      mixed per-instance groups; filtered transitions retain source history.
      Derived source graphs preserve nested key identities, current-round
      freshness, masks and per-unit histories. Source order/name/arity errors
      are E0224; expanded tuples are capped at 65536 scalar components.
      Scalar cross/transition ignore/illegal predicates and instance variants
      filter observations and classify finite integral/Boolean combinations.
      Transitions bind prev_<source> snapshots. Basic and derived masks commit
      together. Conservative interval proofs handle supported relations, logic,
      membership and safe arithmetic; unknown regions split iteratively and
      retain concrete evaluation. The per-item budget is 65536 scalar-domain
      work units. Full signed-domain splitting avoids midpoint overflow;
      checked negation diagnoses the storage limit rather than panicking.
      Unbucketed real/string/enumeral sources filter points without grades.
      Composite-valued predicates and general wide-domain classification remain
      gaps; constant predicates work over nested sources. Unit scope freezes
      after all instance-dependent coverage options. Source-kind-aware metadata
      lookup resolves aliased items despite physically earlier extensions.
      A mixed per-unit regression checks ignore/illegal overlap, deferred
      diagnostics, callback evaluation counts, and count retention across a
      pause and resume. Broader filter-side-effect behavior remains open.
- [~] Part 2 predefined routine library — started with the reflection
      set: `set_of_values(<type>)`/`full_set_of_values(<type>)`
      (5.10.5/5.10.6 — the argument parses as a type) build the
      `Value::Set` of all legal values (5.2.12 canonical intervals:
      sorted, merged, non-neighboring). For integer subtypes with
      constant bounds, `set_of_values` reflects the declared range and
      `full_set_of_values` reflects the underlying representation.
      Both forms work in `in_table`. The 28.5 set pseudo-methods
      query and combine (`size`/`uint_size`/`min`/`uint_min`/
      `int_min`/`max`/`uint_max`/`int_max`, the `_is_uint` guards,
      `union`/`intersect`/`diff`), `to_string()` renders scalars and
      sets, and `as_a` to an enumeral type maps the integer index to
      the enumerand (5.10.2). The clause 27 list pseudo-methods run the
      no-expression subset on list values (the 27.3 modifiers, the
      no-argument general forms and aggregates, numeric expression
      aggregates, and extrema with optional key expressions bound to
      `it`. Keyed extrema select the original item/index, prefer the
      latest tied item and snapshot traversal. `has`/`count`/`all`/
      `all_indices` accept one Boolean expression, preserve order and return
      fresh filtered/index lists. Item expressions bind `it` and the
      zero-based snapshot `index`.
      `and_all` and `or_all` accept a Boolean item expression and
      evaluate it for each item (27.5.1/2). `first`, `last`, and their
      index forms short-circuit when a predicate matches. `all_different`
      accepts an optional key expression, and `unique` returns the first
      original item for each raw value or key. `sort` returns a stable sorted copy
      using raw items or one scalar key expression. `sort_by_field` uses a
      named scalar field on each struct item. `get_indices` selects multiple
      indexes in argument order and shares individual indexing's bounds checks.
      Real `product()` uses the multiplicative identity. The numeric
      `min_value` and `max_value` methods reject nonnumeric results, including
      singleton lists. A struct method sharing an aggregate name evaluates
      its receiver once before dispatch.
      Declared keyed lists support `key`, `key_exists`, and `key_index` (27.7) for
      scalar keys and non-null struct references drawn from the item itself
      or a named field. Struct references compare by identity. Lookups read
      current field values and positions. `key_index` returns the highest
      matching zero-based position or `UNDEF` (`-1`) for a missing key.
      `key` returns the matching original item or the element's default
      on a miss. `apply` maps an item expression onto a fresh list.
      `split` groups consecutive struct items with matching scalar keys.
      An empty `average` returns `UNDEF`. For an empty list, signed
      `min_value`/`max_value` return `MAX_INT`/`MIN_INT`, and the unsigned
      forms return zero. `flatten` copies leaves of nested lists into a
      regular list. `crc_8` calculates the raw 8-bit remainder over a
      byte window in a bit or byte list. Typed nested lists accept a row
      as a single item in the add, push and insert routines. A typed list
      at the same depth splices its rows. Item-returning routines carry
      declared element types to chained calls and contextual constructors.
      The conservative type pass also retains item kinds for top and pop
      variants and list kinds through copies and reversals. It checks known
      index kinds in exists, delete, fast_delete, insert and get_indices,
      verifies item or list arguments for add, push and insert, and checks
      the argument forms of is_a_permutation and sort_by_field.
      Empty list extrema with a long integer result report E0402.
      The type checker recognizes the integer byte-window arguments and
      integer results of all three CRC routines. The native CRC engine
      handles both widths, byte and bit windows, reflection and signed
      results. The 32-bit runtime routines still need reference settings,
      and empty real extrema still need reference qualification.
      `resize(size)` preserves the prefix and
      applies the declared element default to newly allocated slots.
      `resize(size, filler[, keep_old])` evaluates the filler per slot,
      accepts `UNDEF` for typed defaults and can replace the entire list.

## M4 — Simulator integration
- [x] The native HDL bridge uses xezim and VPI. `src/hdl.rs` spawns `xezim` with the
      control bridge in `c/xezim_bridge.c` and speaks a line protocol
      (`SET`/`GET`/`RUN`/`FINISH`). The interpreter exposes `hdl_load` /
      `hdl_set` / `hdl_get` / `hdl_run` / `hdl_finish` and routes quoted
      HDL paths (`'top.count'`) through that session (`E0408` when no
      simulator is loaded). The binding sits behind a `Simulator` seam
      (`load`/`name`/`set`/`get`/`run`/`finish`): the xezim VPI bridge is
      the `XezimSimulator` backend (native targets — under wasm32 it is
      not compiled), the `NullSimulator` is the no-op backend where no
      simulator exists (its operations report the honest no-simulator
      error, and it is the tests' dispatch double), and a third backend
      (VHPI — not implemented) plugs in with one `Simulator` impl and one
      registry arm. The two-argument `hdl_load` uses the platform default.
      An optional third argument selects a registered backend by name.
      Session startup/commands/finish now have bounded handshakes,
      strict reply grammar and checked error/exit propagation. The bridge
      transports signed 32-bit VPI values, and simple ports also carry
      packed four-state vectors (run against live xezim in CI). Integer
      writes to wider signals use the vector write (also run against live
      xezim in CI). The pinned Linux profile verifies explicit and default
      backend selection, signal I/O, explicit stepping, shutdown, and
      optional waveform instrumentation. See [HDL qualification](HDL_QUALIFICATION.md).
- [x] SystemVerilog integration tests and event ordering at the explicit
      xezim step boundary. `hdl_run` returns at the target tick's writable
      post-NBA checkpoint. The mixed-language regression checks immediate
      reads, zero-tick and one-tick steps, and delayed nonblocking updates.
      CI runs it on the pinned simulator alongside both mixed examples,
      VCD transitions, and HDL code coverage. Automatic coordination of
      the e and HDL schedulers remains future work. See
      [HDL_QUALIFICATION.md](HDL_QUALIFICATION.md).
- [x] Experimental single-source WASM build and browser sandbox API:
      versioned parse/check/run ABI, spanned diagnostics, console text,
      DUT failure counts and basic/derived coverage summaries. Disposable workers
      provide cancellation/deadlines; the shipped default-feature module
      has zero host imports and a 128 MiB linear-memory maximum. Real
      Chromium tests cover the ABI, pipeline, worker lifetime and demo;
      CI repeats those tests. Cross/transition summaries include sources,
      goals/weights, totals, grades and observed combination arrays; hidden
      sources and duplicate labels retain the native reporting semantics.
      Imports/native HDL are unavailable; other browser engines and a security audit
      remain outside this scoped milestone. See
      [BROWSER_SANDBOX.md](BROWSER_SANDBOX.md)

## Migration to IEEE 1647-2019

The implementation target moved from IEEE 1647-2016 to **IEEE 1647-2019**.
The task plan (per-task specs, syntax shapes, test cases and the diagnostic-code
allocation) lives in
[e1647-rs_IEEE1647-2019_migration_plan.md](e1647-rs_IEEE1647-2019_migration_plan.md);
this section tracks what has landed. Checkboxes move in the same PR that lands
the work.

- [x] Phase 0 — Groundwork: the clause-number sweep 2016 → 2019 across
      `src/`, `tests/`, `README.md`, `docs/` (per the plan's §1.4 map; the
      few sub-clause numbers the plan does not pin were shifted by the same
      insert-an-Introduction mechanism and are flagged in the PR), Table 8
      keyword alignment (the 2019 additions `annotation`, `chosen_from`,
      `conditions`, `implementing`, `in_table`, `interface`,
      `numeric_type`, `repeatable` are keywords; the remaining Table 8
      words stay contextual, each documented in `src/lexer.rs`), and the
      2019 designation in `README.md`, `AGENT.md`, `docs/REFERENCES.md`
      and the verification-log header
- [x] Phase 1 — Lexical/syntactic foundation (T1.1–T1.13): standard
      multi-line comments (span lines and code segments, non-nesting —
      4.2.4), statements spanning code segments (4.2.3), brace-grouped
      statements and members (4.3.2/4.3.3), `longint`/`longuint` with
      E0207 for subtypes of either (5.2.3.1), the Table 12 row order
      pinned by a precedence test (4.6), `list_ptr==`/`!list_ptr=` over
      reference-identity lists (4.11.4, E0411), `in_table` (4.11.8,
      E0121/E0412, gen narrows to the rows' projection), `evaluate`
      (4.17.7, E0122/E0123), `typeof()`/`typeof_item()` in type position
      (5.9, E0208/E0209), subtype qualifiers in dot access (4.17.3,
      E0413), field initial values (6.9, E0211/E0213/E0214; E0212 waits
      for Phase 2 with the contextual `static` prefix), the 4.4.2.2
      `extend global` rewording, and the 4.4.5.3 literal-`global`
      ordering recorded (the global struct itself is not modelled yet)
- [x] Phase 2 — Static members (T2.1–T2.4): static fields and `::` access,
      static methods and their restrictions, static events and `on
      Type::event`, keyed-list key restrictions
- [x] Phase 3 — Interfaces (T3.1–T3.5): `interface` declarations,
      `implementing`, interface types and casts, dynamic dispatch
- [x] Phase 4 — Templates rework (T4.1–T4.7): value parameters,
      `conditions` bounding, `implementing` in templates, `template
      extend`, derived defaults, template interfaces/numeric types
- [x] Phase 5 — Range-generated fields (T5.1–T5.4): the `~` modifier,
      reduced-set generation, `rgf=`, the rgf routines
- [x] Phase 6 — `chosen_from` (T6.1)
- [x] Phase 7 — Custom numeric types and precision (T7.1–T7.4):
      `numeric_type` + `numeric_i`, operator dispatch, six-way precision
      rules
- [x] Phase 8 — Execution phases and library surface (T8.1–T8.12):
      `extract`/`check`/`finalize`, generation sub-phases, port
      binding methods, unit queries, coverage API additions, message
      hooks, numeric list pseudo-methods, `deep_copy`, honest `E0419`
      stubs (`rerun()` was later implemented by LANG-14)
- [x] Phase 9 — Tables (T9.1–T9.3): the `table … with { … }` preprocessor,
      `table from` operators + `csv_to_table`, the `table_manager` API
      (`excel_to_table` and the Excel readers over `.xlsx` followed, STD-02)
- [x] Phase 10 — Annotations (T10.1–T10.3): `annotation @name`, attaching
      annotations, the annotation API
- [x] Phase 11 — Reflection catalogue (T11.1–T11.2): `E0419` stubs for the
      32.1 names, `docs/REFLECTION_2019.md`, `instance_iterator`
- [x] Phase 12 — Final docs/claims pass (T12.1)

Per-phase limits and approximations live in the PRs (#40–#49) and the
verification-log entries; the honest-gap summary lives in
[ARCHITECTURE.md](ARCHITECTURE.md) and the README status line.

All stages require standards-aware conformance testing; compatibility with commercial products is not assumed.
