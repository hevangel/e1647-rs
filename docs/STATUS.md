# Status

**Pre-alpha.** The implementation target is **IEEE 1647-2019** — code
comments, diagnostics and docs cite 2019 clause numbers (historical
verification-log entries cite 2016; see [REFERENCES.md](REFERENCES.md)).
Everything below is backed by tests (`cargo test --all-targets`) and the
verification log; nothing here claims IEEE conformance. This page says
what runs today — the staged plan is [ROADMAP.md](ROADMAP.md), the
designs behind the claims are [ARCHITECTURE.md](ARCHITECTURE.md).

## The pipeline, end to end

- **Interface contracts.** Concrete present prototypes are checked against
  effective implemented interfaces, including inherited/extended contributors.
  Definite parameter/result/arity/static mismatches report E0311. Plain aliases
  use the current representation model; constant widths and short unsigned
  bases normalize. Constant ranges compare through aliases in interface and
  extension signatures. Missing methods remain runtime E0414. Symbolic
  bounds, template/conditional-only implementations and full signature
  equivalence remain incomplete.
  Composed method extensions report E0225 for definite contract changes,
  including when views and substituted templates; omitted annotations inherit.
  Static declarations now precede extend contributions even when the extend
  appears first in source. Shared method execution plans implement first/also/only
  ordering and replacement, preserving ancestor wrappers around subtype bodies.
  First wrappers can update scalar arguments for their older subtree; also
  wrappers receive their original arguments and the older result. Returns end
  the current wrapper subtree while later outer also wrappers still run. Typed
  methods have an implicit result slot (reference defaults are NULL), checked
  conservatively for assignments. Atomic/static calls, suspended inline/started
  calls, lifecycle hooks and inline sequence MAIN share these policies. Full
  language execution and reference-simulator qualification remain incomplete.
- **Browser sandbox.** An experimental parse/check/run API (one source or a
  multi-file bundle) and
  local demo execute the default-feature WASM library in disposable workers.
  Structured diagnostics, output, DUT failure counts and basic/derived coverage
  summaries are tested in Chromium, Firefox and WebKit. Derived crosses/transitions retain source
  names, goals/weights, domain totals, grades and observed combination arrays,
  including duplicate labels and per-unit ownership. The shipped module has zero host imports,
  a 128 MiB linear-memory cap and host cancellation/deadlines. Single-source
  requests reject imports; ABI revision 2 source bundles (WEB-01) resolve
  imports only against the bundle's own paths. Native HDL is unavailable;
  CI runs the browser suite on all three engines.
See [BROWSER_SANDBOX.md](BROWSER_SANDBOX.md).
- **Front end.** A source tokenizer and a recursive-descent parser for a
  declared subset: struct/unit/extend/type/interface/annotation and
  template declarations, fields, scalar/list/named/enumeral types,
  `keep`/`keep soft` constraints, `when` subtype members, ports, events,
  sequences, and methods with statement bodies. `import` loads a sibling
  file once; cyclic imports report `E0226` and chains deeper than 64
  files `E0227`. Member composition folds `like` chains and `extend` blocks into
  per-type member lists. Failures produce spanned diagnostics with
  fixture-tested output (`tests/fixtures/`).
  Glued tick suffixes remain identifiers even when numeric-looking; separate
  complete apostrophe numerals remain numbers. Partial prefixes no longer split
  names, and simple numeric-looking quoted HDL paths keep their quotes.
  Escaped and indexed HDL paths retain their exact path text through parsing
  and runtime lookup; full Verilog escape-termination semantics remain
  outside the declared subset. Based and MVL numerals evaluate under the profile in `src/numeral.rs` (`Value::Mvl`, E0500-E0507); MVL vectors also have
  bitwise, shift, slice, index and concatenation operators, a static vector
  type and width checks on every integer store (E0780-E0784, LANG-29).
  Reduction operators are not supported (E0860), a `bits:` size must be
  constant (E0861), `typeof` of a vector literal is E0862 and assigning a
  bit or slice of a vector is E0863.
- **Elaboration.** The composed types feed the interpreter: `when`
  subtypes synthesize subtype views whose members apply. Whole-object
  generation fixes the sampled determinants and solves coupled constraints
  across the base and a selected `when` branch. Range-generated fields in
  active views produce their own reduced sets. Dynamic event declarations,
  `on` actions, HDL event ports, coverage groups, and temporal rules follow
  live determinants. Independent active branches share a bounded joint
  solve where supported and retain separate storage. Joint list reads can
  be gated by generated Boolean fields.
  Type positions such as `typeof()` and `typeof_item()` resolve. Template
  instances monomorphize (actuals substitute for formals, method bodies included)
  and `template extend` blocks apply to the instances whose actuals
  match. Ordinary and template-extended `when` blocks compose into concrete
  template subtype views, including nested qualifiers. Static members
  register per type. After composition, the
  conservative type check ([`typing`]) walks every method body, field
  init value, `keep` constraint, `on` body, coverage item/Boolean option and synthesized
  `when` view, and reports definite mismatches only: a value that cannot be
  the target it is stored into (E0220), a member a known when-less
  receiver does not have (E0221), indexing a non-list (E0222), an
  operator on incompatible operand kinds (E0223) — anything uncertain
  stays silent. The same pass reports an event path that names no declared
  event (E0740; receivers of unknown type, HDL paths and coverage event
  names stay unchecked), a bare enumerand several types declare in an
  untyped `var` initializer or a `print`/`out`/`outf`/`append` argument
  (E0741, since wave 48 also casts, member receivers and two ambiguous
  operands, and since wave 53 set values and `in_table` tuples), a repeated
  event declaration without `is only` (E0742), an unresolved value, method or
  type qualifier (E0745) and static/instance misuse (E0746). Traversal includes nested membership/casts/slices/tables,
  scoped `evaluate` and `new ... with` bodies, all statement value children,
  and temporal rule/wait proposition and repeat-bound expressions. Explicit
  `evaluate`, bit-slice and `in_table` results retain known kinds. Known
  list indexes require integer/enum kinds; membership checks known container
  and scalar/list element compatibility. A set kind represents declared sets,
  literals and set_of_values results, without tracking scalar domains. Unknown
  receivers/operands stay conservative. General bidirectional inference,
  pre-elaboration type-expression checking and full set-domain typing remain
  incomplete. Retained type annotations traverse width/key/template-value and
  typeof expressions in their enclosing scopes, with an element-typed it for
  keyed lists. Definite non-integer scalar widths report E0223. All parameters
  bind before dependent annotations; type-position hints/bindings stay isolated.
  Explicit is-a bindings retain their matched kinds on proven Boolean paths:
  lazy and/or/implication operands, if branches, while bodies, check failure
  actions and ternary arms. Ambiguous joins and possible replacement bindings
  discard kinds; operand narrowing and general flow-sensitive inference remain
  incomplete.
  Known declaration/assignment/field/parameter/return kinds now contextually
  type untyped evaluate/new bodies. Runtime contexts include indexed/static
  targets, qualified calls, supported inferred-value shapes and return
  metadata saved across TCM suspension. Calls, init actions and expression
  bodies isolate their contexts; missing runtime contexts still report E0122
  for evaluate and E0402 for new. Materialized template kinds propagate and
  concatenation inference flattens list operands like the value model.
  Registered static field accesses and qualified call signatures retain
  kinds; static methods/handlers and initializers are checked once in their
  declaring contexts. Static extensions can inherit omitted annotations
  from their declaration. Bare field writes work without an instance in
  static methods/handlers, including inherited fields. Unqualified calls
  in static scopes resolve against the declaring type and its ancestors. Scalar/list/reference alias defaults
  follow their representation with a 64-alias bound (E0402 on excess).
  Declared method parameters bind within their method, and type-inferring
  local declarations retain known initializer kinds (clause 18),
  including homogeneous list literals and equal-kind ternary branches.
  Scalar/list aliases resolve with a recursion bound; custom numeric
  dispatch stays outside the conservative lattice.
- **Execution.** `e1647 run` executes the built-in `sys` unit through
  the Table 1 phases — `setup`, generation (with `pre_generate`/
  `post_generate` and the `connect_pointers`/`connect_ports`/
  `check_generation` sub-phases), the clause 13.2.2 scheduler running
  `start`ed TCMs and TCM sequence bodies concurrently (`run()` of every
  unit and struct in the tree first), then `extract` → `check` →
  `quit`/`finalize`, also after `stop_run()`. `emit` feeds an event log; temporal waits
  re-evaluate against it; `expect`/`assume` rules stream through
  per-rule monitors ([`temporal::RuleMonitor`]) — at every scheduler
  cycle boundary the monitor consumes the newly finalized states, an
  invariant rule (`not`/`fail`) whose forbidden behavior occurred
  fires at that cycle, and the obligation rules (`=>`, `eventually`)
  report their end-of-run verdicts when their windows close. The
  clause 33 blocking TCMs (`up()`/`down()`/`lock()`) yield at the call
  and park blocked calls on a per-object FIFO wake pass.
  Statement-position method calls and `compute` retain callee frames
  across suspension, including recursive helpers, composed method
  bodies and entry-event synchronization. Receivers and arguments
  are retained across resumption. Scheduled instance calls in statement
  value expressions also suspend: assignments, conditions, arguments,
  receivers, returns, print parts and loop headers retain completed values.
  Lazy branches keep their chosen path; while conditions start fresh after
  each body, and a suspended repeat-until condition resumes after its body.
  Operator/formatting callbacks completed before a later suspension do not
  replay. Runtime-resolved instance receivers use the same call engine.
  List callbacks resume at the same item over the same snapshot (EX-03).
  Scoped evaluate/constructor actions, static methods and
  on blocks remain atomic; `E0210` checks every statement depth of an
  `on` block, including `repeat ... until` bodies (EX-08) and the bodies
  of `evaluate { .. }` and `new ... with { .. }` (EX-09), including those
  reached through `select` choices and the operands of temporal
  expressions (EX-10). A `wait`, `sync` or `return` in a choice's
  `evaluate` body reports `E0123` at check time, and a `wait` or `sync` in
  an action body inside an `expect`/`assume` temporal expression or an
  `event` definition reports `E0229` (EX-11). A time-consuming method
  called from such an operand reports `E0425`/`E0421` (EX-12). Generation, coverage observation and
  check/expect failure actions are permanently atomic: a `wait` or `sync`
  reached there is `E0425` (`E0228` when written directly in a failure
  action) (EX-04); the [suspension legality matrix](ARCHITECTURE.md#suspension-legality-matrix)
  classifies each boundary and its follow-up. Compute arguments receive
  declared parameter hints,
  including contextual constructors and evaluate expressions. Physical event
  keys distinguish owners and unify bare/dotted/alias references. Emission
  receivers evaluate once, including calls/indexes; on actions and coverage
  sample once. Entry events bind in the callee's owner/parameter scope.
  Static Type::event paths also parse in temporal expressions. Every created
  instance owns rule monitors and expression/failure-action contexts; new
  instances join monitoring, while unused declarations create no monitors.
  Event references, including indexed receivers, bind where an attempt
  starts; later attempts follow a rebound reference (TMP-04). Full
  event-specific timelines remain a gap.
  A suspended wait keeps its age across rechecks; successive waits reset it.
- **Membership.** Scalar/list membership (4.11.6) executes over lists and
  integer/Boolean/enumeral sets. List-to-list containment is order-independent
  and requires distinct matches for repeated left values. Iterative matching
  handles overlapping mixed numeric comparisons; operands are evaluated once
  and comparisons use snapshots. Set membership tests each left item without
  consuming set entries. Real-valued set membership remains unsupported.
  Declared keyed lists support `key`, `key_exists`, and `key_index` for scalar
  keys and non-null struct references (27.7), taken from the item itself
  or a key field. Struct references compare by identity. `key_index`
  returns the highest matching position in current list order or `UNDEF`
  (`-1`) when the key is missing. `key` returns the matching item or the
  element's default. `apply` maps item expressions into a fresh list.
  `split` groups consecutive struct items by scalar keys. `flatten`
  copies nested list leaves in order. Empty extrema support signed and
  unsigned integer defaults.
- **String matching and checks.** `~`/`!~` evaluate native patterns
  (case-insensitive, whole string, `...` and `*`) and `/.../` AWK-style
  regular expressions with a linear-time matcher; malformed or unpinned
  forms report `E0410`. A successful `~` sets the `$0`–`$N` captures,
  which read as strings; assigning to them reports `E0402` (LANG-18).
  Named `check <name> that` failures count once. `set_check` (message
  match) and `set_check_by_name` (exact name) rules select the
  ERROR/ERROR_CONTINUE/ERROR_BREAK_RUN/WARNING/IGNORE effects; the last
  matching rule wins and warnings are counted in `RunResult::dut_warnings`.
  `ERROR_AUTOMATIC` reports `E0419`, and whether `ERROR` halts the run is
  not confirmed (it continues). `raise_objection`/`drop_objection` keep
  one run-wide `TEST_DONE` count whose final drop ends TCM scheduling;
  per-unit counters and drain time are not modelled.
  `files.flush_log_file()` is recorded in `RunResult::log_flushes`.
- **Randomization.** `gen` is a seeded rejection sampler by default;
  for translatable `keep` constraints it solves instead: linear
  problems through the backend conjunction solver (the
  `solver-pumpkin` cargo feature), non-linear polynomial problems
  (`a * b == c`, squares) through a feature-independent bounded
  enumeration solver — disjunctive shapes (`||`, `not`, item-set
  membership) translate in both paths, and every run is deterministic
  per seed within each backend. Non-joint generation falls back when
  the solver's mathematical integers could differ from the
  interpreter's 32-bit wrapped arithmetic; bounded joint generation
  searches up to 262,144 candidates under the interpreter's own
  semantics before declaring a wrapped problem unsatisfiable. Larger
  joint domains report E0407 naming the search budget, and coupling
  constraints beyond the slot, index-field or guard bounds report E0980
  (GEN-11). The CLI regression
  verifies complete nested objects and lists across separate processes
  for both implicit generation and explicit `gen`. `select` distributions
  bias the sampler (see below).
  Soft constraints relax by priority: later-declared soft constraints win
  and each generation site keeps the best satisfiable subset, exact up to
  five soft constraints (earlier ones are grouped beyond that). This
  priority rule is an assumption pending reference-simulator confirmation.
  Every `keep` is either a value constraint that gates `gen`, a recorded
  binding/attribute (port `hdl_path()`, event-port `edge()`,
  `pack_options()`/`per_inst_cover()`, `keep bind` between the unit's own
  ports or to `empty`), or reports `E0424` at run start (other `keep bind`,
  `delayed()`, unit `hdl_path()`, non-event `edge()`, mixed attribute
  expressions) (GEN-07). `is instance` unit fields below `sys` are
  generated parent first under their types' constraints; parent
  constraints that reach into a child are rebased and re-checked, with up
  to 32 tree attempts before `E0407` (GEN-13). `is instance` units
  declared only in a `when` view, `is inline` fields and the MAIN sequence
  started for a driver are generated too; an Unsat MAIN sequence reports
  `E0407` and its body does not start (GEN-17). The MAIN sequence's
  `pre_generate()` and `post_generate()` run around its generation
  (GEN-19). View unit fields without `is instance` get a default unit
  object that is never generated, and deactivated views release their
  child units (GEN-18); `is inline` on a unit field reports `E0230`. `select` choices cover values, range lists, `min`, `max`,
  `edges`, `others`, `normal` and `pass` within the legal range, rank below
  other soft constraints, and evaluate in action position; unevaluable
  choices report `E0426` (GEN-06). Explicit
  `gen p`, `gen o.p`, scalar `gen` and `chosen_from` apply the active
  `when` views' constraints (GEN-10). Under `solver-pumpkin`, solves after
  the first in a run use per-solve seeds derived from the run seed, so a
  sub-object retry can reach an enclosing constraint (GEN-14). The joint
  sibling solve includes the keeps of active nested `when` views (GEN-15)
  and draws a per-solve seed on each call (GEN-20); constraints over
  child-unit paths are left to the unit-tree pass (GEN-21). When a child
  unit's generation fails, `E0407` is reported but the child keeps a
  violating value and the run continues, an implementation decision
  awaiting qualification (GEN-22; stopping the run is GEN-23). Mixed set literals
  such as `x in [3, 7 .. 9]` parse and evaluate in `keep` and action
  expressions, the solver and coverage filters (LANG-21). A set literal
  that mixes enumerands of two enumerated types reports `E0223`, and
  list-size constraints narrow through mixed sets (LANG-24), including
  parts typed by field, list-item and method-call paths (LANG-25).
  The CLI can select `enumerate` or `pumpkin` through `--solver`.
  Library callers can supply a `SolverBackend` to `run_with_solver`.
- **Observability.** Coverage groups (clause 14) collect basic-item
  buckets and grades on their sampling event after
  `set_config(cover, mode, normal)` enables collection. Collection
  starts disabled; `off` pauses it without clearing counts, and
  `count_only` collects counts. `TypeCoverage::counts()` reads the recorded
  basic-bucket and derived combination counts without re-enabling collection.
  `max_int_buckets` accepts 0–65536 before sampling starts; explicit
  ranges and Boolean buckets retain their declared/default shapes.
  `run --coverage` reports collected groups; `print`/`out` and the
  message hooks produce the run log.
  Unknown or unsupported declarative options report `E0224` during elaboration.
  `per_unit_instance [= unit_type]` collects separate groups for the
  nearest containing unit of that type, including unsampled units.
  Group/basic-item `when` expressions gate sampling in their owning
  struct context. `instance_no_collect` uses `inst` to suppress a unit's
  group or item in reports. Hidden items remain available to crosses and
  transitions; filtered-out sources do not reuse stale cross values.
  Integral range widths subdivide inclusive bounds and preserve short
  final buckets. A `range()` written as a mixed set literal, such as
  `range([0, 3 .. 5])`, makes one bucket over the union of its parts; a
  width splits each part, and `ignore`/`illegal` apply per part (COV-12,
  an implementation decision); real items take the same union form
  (COV-13). Hit goals resolve range → item → group → global;
  zero-goal buckets retain counts without contributing to bucket grades.
  `set_config(cover, at_least, N)` configures the default before sampling.
  `set_config(print, radix, dec|hex|bin)` sets the `print` action's integer
  radix and `set_config(memory, gc_threshold, N)` is validated and recorded
  without effect; each call commits atomically and other categories report
  `E0419` ([RUNTIME_CONFIG.md](RUNTIME_CONFIG.md), COV-07). Item, cross and
  transition `using also` entries in `cover ... is also` extensions
  override the earlier item's options, with `prev` composing its filters;
  the list may be parenthesised. `never` remains unsupported (COV-01).
  `covers.set_per_inst_for_struct`, `set_unicov_hier`,
  `set_cross_instance_collection` and `get_top_size_items` store and
  query a coverage hierarchy, and `run --coverage` prints cross-instance
  aggregates of basic items (LANG-16). Their semantics are implementation
  decisions in [RUNTIME_CONFIG.md](RUNTIME_CONFIG.md), not
  reference-checked; the browser JSON omits the aggregates.
  Explicit range construction is capped at 65536 buckets per item.
  Basic-item `ignore`/`illegal` expressions use their item and constants;
  `instance_ignore`/`instance_illegal` additionally allow `inst` fields in
  per-unit groups (14.3/14.3.4). Ignored/illegal values add neither hits nor
  derived samples; wholly excluded buckets leave grade denominators and
  hole lists. Illegal values produce DUT errors after check hooks, or at
  observation when `check_illegal_immediately` is TRUE (29.9). The per-unit
  fixture verifies that ignore wins overlapping matches and deferred
  errors appear after `check()` and before `finalize()`.
  Integral/Boolean bucket masks classify comparisons/membership/Boolean
  compositions symbolically, or enumerate at most 65536 candidate visits
  per item refresh for other pure expressions. Wider arithmetic reports
  E0402. Real/string unbucketed items only filter observed values.
  Cross/transition `when`, `no_collect`, `instance_no_collect`, `at_least`
  and `weight` options run over basic or derived sources (14.4/14.5). Transition
  history advances through legal source samples even when the derived item
  is filtered. Goals inherit item → group → runtime precedence. Zero goals
  are ungraded; zero weights contribute nothing. Hidden derived items keep
  collection data but leave report/grade views. Derived grades participate
  in the weighted per-type aggregate of mixed per-instance groups.
  Named crosses/transitions may source earlier basic or derived items in
  the same group. Stable observation references preserve nested histories,
  duplicate bucket labels, masks and per-unit collections. Parent filters
  cannot leak stale values into child crosses. Source order, names and
  cardinality are validated with E0224, including across group extensions.
  Expanded tuples are capped at 65536 scalar components. Unbucketed source
  histories retain real/string labels but remain ungraded. Cross/transition
  ignore/illegal predicates bind participating basic scalar values; transition
  predicates also bind prev_<source> snapshots. Instance variants bind inst.
  Integral/Boolean masks use conservative interval proofs and iterative range
  splitting to find legal tuple witnesses, considering basic filters and
  removing wholly excluded combinations. Supported proofs include comparisons,
  Boolean logic, membership and checked arithmetic bounds. Unknown shapes
  retain ordinary evaluation. The budget is 65536 scalar-domain work units
  per derived item refresh, charging proofs and concrete checks; excess work
  reports E0402. Storage-boundary wrapping and short-circuit errors are
  preserved. Basic metadata lookup selects item declarations even when an
  extension's transition physically precedes its aliased source. Unbucketed
  real/string values only filter actual observations and remain ungraded
  with an explicit note; enumeral items use declaration-order buckets.
  Masks commit atomically across basic and derived items and propagate to
  descendants. Composite predicate operands remain unsupported (E0224), and
  source-dependent classification over mixed composite inputs reports E0402.
  Whole-node constant predicates support nested sources. Full option type
  checking remains unfinished.
  Derived name options and range labels evaluate literal string expressions
  (concatenation/grouping) with runtime escape decoding. Full option values are
  consumed; invalid derived names report E0224 rather than accepting a prefix
  or silently using a default. Computed names share graph lookup and duplicate
  checks. Initialized plain integer/string const fields resolve in names,
  range bounds/widths/labels/goals and group/item goals/weights, including
  inherited and qualified static consts. Their supported pure initializers
  fold to literals for runtime storage too. Arithmetic reuses direct-operand
  precision contexts; cycles, unsupported dependencies and overflowing
  untyped arithmetic remain diagnostic cases. Aliases resolve through their scalar representation with a bounded walk;
  known int/uint widths 1–127 and star widths participate when initializers
  already fit. The runtime uses the same direct-operand representation/width
  resolution, including qualified static fields. General storage narrowing,
  unresolved widths, enums in constant expressions, dynamic initialization, derived real range masks and
  item-domain width proofs
  remain unfinished.

## What runs, by 2019 feature

| Feature | Clause | Notes |
| --- | --- | --- |
| Standard `/* */` comments, segment-spanning statements, brace groups | 4.2.3, 4.2.4, 4.3.2–4.3.3 | non-nesting comments, statements across code segments |
| `longint` / `longuint`, the six-way precision rules | 5.2.3.1, 5.6.3 | 32/64/unbounded/real modes truncate where operand types pin them |
| `list_ptr==` / `!list_ptr=`, list literals, `in_table`, `evaluate`, `typeof` | 4.6, 4.11.4, 4.11.8, 4.17.7, 5.9 | lists carry reference identity |
| Subtype qualifiers in dot access (`p.red'good'x`) | 4.17.3 | resolved against the synthesized when views |
| Field initial values | 6.9.1–6.9.4 | `const`/`!`/`~` prefix grammar |
| Static fields, methods, events; `Type::member` | 6.9.3, 17.2, 11.1.4.1, 11.2 | per-type store; the 17.2.2 restrictions checked |
| Interfaces: `interface`, `implementing`, casts, dynamic dispatch | 6.13 | E0414 for a missing implementation |
| Templates rework: value parameters, `conditions`, `template extend`, derived defaults, template interfaces/numeric types | 8.2–8.7 | canonical instance names computed after binding |
| Range-generated `~` fields, `rgf=`, the rgf routines | 6.9.7, 10.3.13, 18.6, 29.13 | reduced-set generation, deterministic concrete value |
| `keep target chosen_from read_only(list)` | 10.5.8 | seeded uniform pick among satisfying elements; solved with the other fields of the same `gen` (GEN-08) |
| Custom numeric types + `numeric_i` dispatch | 5.2.15, clause 31 | values by value; missing `numeric_*` method is E0418 |
| Simple macros | 15 | expand before parsing; captures are validated per category (E0821 for `file`, `cmd` and unknown ones; group repetition E0820) |
| `repeat until`, the `do` sugar | 20 | |
| Tables: `table … with { … }`, `csv_to_table`, `excel_to_table`, the `table_manager` API | 26, 32.3 | token pre-pass between `#define` and macro expansion; `.xlsx` only, read by the project's own reader (no styles, so dates stay numbers; `.xls` refused) |
| Annotations: `annotation @name`, attachments, the 35.4 query calls | 35 | recorded metadata, no semantic effect; `is_applicable` returns TRUE and the element/definition queries report precise `E0402` diagnostics |
| `semaphore` / `rdv_semaphore` / `locker`, the resource-sharing TCMs | 33 | blocking `up()`/`down()`/`lock()` park on a FIFO wake pass; `try_up()`/`try_down()` never switch; `set_value`/`set_max_value` rules enforced |
| Reflection catalogue + `instance_iterator` | 32.1–32.2 | catalogue in [REFLECTION_2019.md](REFLECTION_2019.md); the base iterator walks the instance tree |
| Set/list pseudo-method subsets, `set_of_values` | 5.10.5–6, 28.5, 27 | `set_of_values` reflects constant integer subtype bounds, including through aliases. `full_set_of_values` uses the representation bounds. List numeric aggregates, keyed extrema, filters and Boolean reductions support per-item expressions |
| Simulator side | 23 | `rise/fall/change(HDL expression) @sim` events and `hdl_path()`-bound event ports sample each virtual cycle (a live xezim session, or an injected history); `@sim`-only `or` lists, `cycle @sim`, bare `@sim`, `true(exp) @sim` and grouped `and`/`or` guards are wired (`and` binds first), and a trigger combining `@sim` with other events reports `E0903` (TMP-08, and the TMP-10 mixed-group step, passed in CI); TCMs declared `@event` commence on the event |

Recognised-but-unimplemented 2019 library names (the full list sits in
`UNIMPLEMENTED_2019` in `src/interp.rs`) parse, arity-check, and report
**E0419** with their clause at run time instead of failing as unknown
names. `rerun()`, `do_bind_unit()` and `remap_hdl_path()` are
implemented; binding/lifecycle routines outside their legal phase report
`E0420`, and `connect()` joins method ports (below, LANG-14, LANG-19).

Simple ports joined by `keep bind` share one value: the set's single
`hdl_path()` if it has one, else an interpreter-held value written to
every member. Two different `hdl_path()`s in one bound set, or an event
port bound into a simple port's set, report `E0427` on access. A bound
event-port set occurs once per sampled edge (LANG-20). These rules are
implementation decisions awaiting qualification. Elaboration keeps port direction and element type: a write to an `in`
port or a second `out` port in a bound set reports `E0428`, and
mismatched element types or a wrongly typed write report `E0429`
(LANG-22, implementation decisions awaiting qualification; checks at
`keep bind` elaboration are LANG-26). Event-port sampling
reads the path set by `remap_hdl_path()` (LANG-23, an implementation
decision).

Method ports (9.13): `method_type` and `method_port` declarations parse
and are checked at elaboration (`E0430`: unknown `method_type`, an `in`
port without a matching `port$` method, an `out` port with one).
`p.connect(q)` joins an `out` port to an `in` port of the same
`method_type`, and `p$(args)` calls through the connection; direction,
type and target conflicts and calls through an unconnected `out` port
report `E0431`, and `do_bind_unit()` rejects method ports with `E0402`.
These rules are implementation decisions awaiting qualification.
`keep bind` on method ports, static argument type checks and
`method_type` annotations are open (LANG-27).

## Differential qualification

CI replays two source-pinned examples against observations recorded
from authorized Specman 2025.03 runs. The replay executes the current
native interpreter. The nine newer candidates still await live
reference comparisons.

`scripts/qualify.py` checks a self-contained manifest corpus against independently
expected values. It supports native-only checks and a configured reference
adapter with strict case/source/seed identity and success envelopes. Reports
retain owned result data and fingerprints, not vendor output dumps. All nine
candidates pass natively and CI verifies the runner protocol. Two of them
use seed-repeated generation summaries (`"observation": "generation_summary"`,
QUAL-07) so generated objects are compared through constraint-implied
properties rather than raw values; authoring them exposed native `E0407`
fallbacks tracked as GEN-16 (closed in wave 36 for the default build). No licensed
Specman adapter or actual reference comparison of these candidates is qualified
yet; native-only reports explicitly record reference-not-run. See
[qualification/README.md](../qualification/README.md).

## Native HDL profile

The [explicit xezim 0.11.3 profile](HDL_QUALIFICATION.md) runs real VPI
simulation, checking named and default backend selection, signed 32-bit
transfers, both mixed counter examples, error diagnostics, VCD transitions
and HDL code coverage. The native session
has bounded startup/command/finish handshakes, per-session tagged reply
framing and, on Unix, owned process-group cleanup for descendant processes.
Reserved design output cannot forge a bridge reply without the session tag.
Checked shutdown reports transport/process failures; the older error-ignoring
public finish path is gone. Simple ports also carry packed
four-state vectors, with E0800 for a width mismatch, and so do `'path'`
expressions, `hdl_get` and `hdl_set` (HDL-09). The CI profile
runs the vector path against live xezim. Integer writes to ports and `'path'`
expressions above 32 bits go through `SETV`; their live `port-write` case
passes in CI. `MVL_U`/`W`/`N` writes and signals wider than 256 bits are
permanently rejected.
E1647_XEZIM_WAVE enables optional wave instrumentation. `hdl_sync(ticks)`
runs the simulator at every e cycle boundary (HDL-02). Explicit `hdl_run`
resumes at the target tick's writable post-NBA checkpoint. Default cargo tests cover transport and
frontend mechanics. A separate CI job builds the current Dockerfile and runs
the real profile, retaining owned evidence and image identity. The Dockerfile
image and both qualify-hdl/verify Compose services have also passed locally,
including 513 all-feature tests; see the profile's recorded build identity.

## Tests and the two revisions

The suite targets **2019 only** — there is no 2016 mode and no
per-revision test split. Coverage comes from two layers: the
pre-migration tests (authored against 2016-era behavior) pin the
**shared subset**, valid because the 2019 revision is almost purely
additive; the `tests/fixtures/s2019_*` fixtures and the migration's
tests pin the **2019-only additions**. The 2016-era corpus files under
the verification log's regression set (etl, cover-edges, the golden
testbenches) act as the legacy-behavior check — they were re-run on
every migration merge. Where a rule genuinely changed between the
revisions (the migration plan's §1.2 items: `extend global`'s wording,
bool in `set_of_values`, the numeric list aggregates, set iteration,
`deep_copy`'s generality, the phase naming, the 64-bit precision
rules), the pinning tests carry a "differential reading" comment
saying what 2016 did differently; the tool implements the 2019
reading, nothing else.

## What does not work yet

- A full type system (the [`typing`] conservative pass reports definite
  mismatches across method bodies, field init values, `keep`
  constraints, `on` bodies, coverage items and the synthesized `when`
  views; local declarations propagate known initializer kinds, but
  ambiguous kinds stay unknown. Since wave 53 an untyped parameter takes the
  kind all calls of that method name agree on (TS-02, partial: none when the
  program has ports or implemented interfaces), and there is no full
  name-resolution pass. The scope/binding model
  in `src/resolve.rs` is built once per program, shared by the checker,
  elaboration and interpreter. Declaration and composition lookups go
  through it (TS-12), and the type pass binds every value use through it
  (TS-01). Unresolved and ambiguous names and static/instance misuse are
  static diagnostics (TS-11); run-time binding identity (TS-13) is open.
  Supported coverage option syntax and unit scopes are checked. Boolean filters/visibility and
  ignore/illegal predicates report definite type mismatches with owner,
  sampled-source and selected-unit bindings. Constant scalar defines,
  numeric list aggregates and CRC-8 windows participate in definite-kind
  checks. Composite operands and full option type checking remain unfinished).
- General temporal sampling remains incomplete. Temporal
  `change/rise/fall` retain Boolean, integer, enumeral and finite real
  samples. Numeric rise/fall compare magnitude after a baseline sample.
  Explicit event clocks gate edge sampling; active waits retain edges
  arriving after their turn. Propositions and repeat bounds retain their
  sampled values: rules sample before each global cycle closes and at quit;
  waits sample when checked, with a separate context for each suspended
  wait. Rescans use those recorded values, including through mutable
  list references. This is expression-result history, not an arbitrary
  snapshot of every variable or a general event-specific timeline. Physical
  event and rule ownership is per instance.
  Each same-cycle occurrence of an event is its own
  sampling point, while propositions and edges are sampled once per cycle.
  Sampling points follow emission order, events that share a point are
  simultaneous, and a sequence match ends at the end of its path. Finite real samples are retained; non-finite real samples are
  not. MVL/custom-numeric edges and static edge-width checks (TMP-05),
  remain
  unsupported. History keeps operand results only, read at the sampling
  event's occurrence (TMP-02). `detach`,
  `delay` (in virtual cycles) and `exec` execute (TMP-06). Occurrences and samples live in the timeline model in
  `src/timeline.rs`. The global `temporal_log` was retired in wave 38 and
  expect rules and temporal waits read through timeline cursors; a
  cursor reads only its operands' timelines. Temporal atoms under an explicit
  `@event` are sampled over that event's periods. In an `@event` TCM, `wait`
  and `sync` without an explicit event use that event of the running
  instance.
  Unbounded obligation windows exhaust when the run ends — that is the
  12.3.3 semantics, not a limitation.
- Constraint solving beyond bounded shapes (`gen` handles the linear
  and bounded-enumerable non-linear subsets — polynomial products of
  total degree ≤ 4 over capped domain products, and quotients and
  remainders with general divisors (GEN-03); wide domains still defer to rejection sampling; `chosen_from` and the
  rgf reduced sets are the sampling-side exceptions). Reactivated view units regenerate only on the next generation (GEN-23) and some small
  relation/list-size shapes that fell back to `E0407` (GEN-16) now use a
  bounded seeded search and a partial-problem path in the default build
  (the Pumpkin backend was not exercised). Solver `Unsat` over the 31-bit
  domain of an unsized `int`/`uint` is no longer reported unless it holds
  over the full type (GEN-01). `all_different`, list sums and permutations
  of constants constrain generation and wide linear problems take checked
  solver candidates (GEN-02). `gen`
  of a nested path enforces enclosing and sibling constraints, sibling
  sub-objects are solved together and whole-object equalities bind one
  object (GEN-04).
- When-qualified extensions such as `extend INC'kind s_seq` (the qualifier
  is ignored; write `when INC'kind` inside `extend s_seq`), automatic
  coordination of the e and HDL schedulers, and a VHDL backend.
- TLM (ports, sockets and `using prefix=` connections) is an explicit
  exclusion: `interface_port`, `tlm_initiator_socket` and
  `tlm_target_socket` member declarations report `E0744`.
- The remaining out-of-scope list of the 2019 migration plan (the legacy `.xls` format, vendor coverage-database interchange (the
  project-owned `.ucd` format landed in wave 37,
  [COVERAGE_DATABASE.md](COVERAGE_DATABASE.md)), message-manager
  tables, encryption, the full reflection model) — semaphores moved out
  of it when the clause 33 structs landed.

The dependency-ordered task breakdown for these gaps is
[../spec/REMAINING_WORK.md](../spec/REMAINING_WORK.md). After wave 53,
107 of its 143 tasks (74.8%) are checked; the 85% goal needs 122, a gap of
15 tasks.

**No IEEE conformance is claimed.** Where this implementation's reading
of a clause is an approximation, the approximation is documented in the
nearest code comment and the PR that introduced it.
