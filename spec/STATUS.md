# Detailed implementation status

This is the detailed, claim-by-claim inventory that used to live in
`README.md`. It is written for contributors who need the exact scope of a
feature. The shorter human-facing summary is in
[../README.md](../README.md); the pipeline-level summary is in
[../docs/STATUS.md](../docs/STATUS.md); the staged plan is in
[../docs/ROADMAP.md](../docs/ROADMAP.md).

**Pre-alpha.** The implementation target is **IEEE 1647-2019**. Everything
below is backed by tests (`cargo test --all-targets`) and the verification log;
nothing here claims IEEE conformance.

## Scope and execution

Today the tool tokenizes, parses and elaborates a declared subset of the
language and executes it: `e1647 run` generates seeded-random data under `keep`
constraints, drives the Table 1 execution phases, runs TCMs on the clause 13
scheduler, monitors temporal `expect`/`assume` rules and collects coverage.
Selected IEEE 1647-2019 additions run: static members, interfaces, the template
rework, range-generated fields, `chosen_from`, custom numeric types, tables,
annotations, the clause 33 resource-sharing structs
(`semaphore`/`rdv_semaphore`/`locker`), and the reflection catalogue with
`instance_iterator`. A full type system (a conservative definite-mismatch
check includes coverage items and Boolean options, typed parameters and
inferred locals), full temporal value history, general constraint solving and
general testbench execution do **not** exist yet.

Composed methods execute first/also/only wrappers with subtype replacement,
implicit result slots and retained suspension state in the tested subset.

## Browser sandbox

An experimental [browser sandbox](../docs/BROWSER_SANDBOX.md) exposes
single-source parse/check/run, diagnostics, output and basic/derived coverage
through a local demo and versioned WASM API; the API also accepts multi-file
source bundles. Disposable workers provide cancellation and deadlines. Chromium, Firefox and WebKit runtime tests cover
the shipped default-feature build. Single-source requests reject imports;
ABI revision 2 bundles resolve imports only against the bundle's own paths
(WEB-01). Native HDL is unavailable in the browser.
Coverage derived names and range labels support grouped/concatenated string
literals with runtime escape decoding. Supported initialized integer/string
const fields resolve in coverage schema options and fold to runtime
initializers after composition, following aliases and supported known widths
when initializers already fit. General storage narrowing, unresolved widths,
enums and dynamic constant evaluation remain gaps.

## Temporal and event semantics

Temporal rules and waits retain sampled proposition and repeat-bound values,
so later state matching uses the recorded values. Temporal `change`/`rise`/`fall`
also sample Boolean, integer, enumeral and finite real expressions;
non-finite real samples are not retained. Each same-cycle occurrence of an
event is its own sampling point, while propositions and edges are sampled
once per cycle. Sampling points follow emission
order, a sequence match ends at the end of its path, and temporal atoms
under an explicit `@event` are sampled over that event's periods. In an
`@event` TCM that event is the default clock of `wait` and `sync`. A braced
`cycle` wait is as long as the plain spelling: the cycle a wait starts in
never completes a `cycle` (TMP-13). History
keeps operand results, never variables, read when the sampling event occurs
([TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md#value-history-tmp-02)). The
remaining edge gaps are MVL/custom-numeric edges and static
edge-width checks (TMP-05).

Each created instance owns its expect/assume monitors and expression samples;
failure actions run on that instance. Newly created instances join monitoring,
and declarations without instances create no monitors. Event paths, indexed
ones included, bind where an attempt starts and an attempt keeps its binding
(TMP-04; [TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md#rebinding-and-indexed-paths)). `detach`, `delay`
and `exec` execute under the rules in
[TEMPORAL_TIMELINES.md](TEMPORAL_TIMELINES.md#detach-delay-and-exec) (TMP-06).
Simulator-side `@sim` triggers sample at virtual cycle boundaries: single
edges, `or` lists, `cycle @sim`, bare `@sim`, `true(exp) @sim` and grouped
`and`/`or` guards, where `and` binds tighter than `or`. A trigger that
combines `@sim` items with items on other events is rejected with E0903.
The injected-history tests pass and the live-HDL fixture, including its
mixed `and`/`or` step, passed in CI (TMP-08, TMP-10).

Scheduled instance calls preserve nested callee frames across waits and
blocking resource calls, including calls in assignments, conditions,
arguments, receivers and return expressions. Completed expression values,
operator results and formatted print parts survive resumption without replay.
Expression-taking list routines resume at the same item over the snapshot
taken at entry (EX-03).
Scoped `evaluate`/constructor actions, static methods and
`on` blocks remain atomic and are outside this scheduled value-call support.
A scheduled sequence body's `do` blocks until its driver's
`get_next_item()`/`item_done`, and `do` of a sequence-typed field runs that
sub-sequence (EX-05).

`extend <enum type>: [..];` adds enumerals (E0206 for a duplicate, E0981 for
a type that is not enumerated). Sequence kinds are declared that way,
described in `when KIND'kind` blocks and selected with
`do s keeping { .kind == KIND }` (EX-14). The qualifier of
`extend KIND'kind s_seq` is still ignored, so its members apply to every
kind.
Generation, coverage observation and check/expect failure actions are
permanently atomic: a `wait` or `sync` reached there reports E0425, and one
written directly in a failure action reports E0228 at check time (EX-04).
A `wait`, `sync` or `return` in a `select` choice's `evaluate` body reports
E0123 at check time, and a `wait` or `sync` in an action body inside an
`expect`/`assume` temporal expression or an `event` definition reports
E0229; a time-consuming method called from such an operand reports E0425 or
E0421 at run time (EX-11, EX-12); other evaluation errors there are
still swallowed and E0229 does not follow calls (EX-13). The
[suspension legality matrix](../docs/ARCHITECTURE.md#suspension-legality-matrix)
classifies each boundary. Static methods are not TCMs, and on actions
prohibit time-consuming actions. Compute arguments
now receive the same declared parameter contexts as ordinary/started calls.
Instance events use physical owner identities: bare, dotted and object-alias
references resolve to the same event, while same-named events on different
instances stay separate. Emission receivers (including indexed/call receivers)
evaluate once; hooks and coverage sample once. Static event paths also work in
temporal expressions.

## Macros

Clause 15 simple and computed macros expand on tokens before parsing.
Literals match one token each. `name`, `num` and `string` captures are one
token; `exp`, `type`, `action`, `statement` and `struct_member` captures must
parse in that position, and a `block` capture is one `{ ... }` action block. A
capture holding a nested invocation is expanded before it is checked. `file`,
`cmd` and unknown categories report E0821 and group repetition reports E0820.
The category in the definition header does not restrict where an invocation
is expanded. See the module documentation in `src/macros.rs`.

## Type checking and elaboration

Type checking traverses nested value operands, `evaluate` and `new ... with`
bodies, statement values, and temporal rule/wait values. Explicit evaluate,
bit-slice and table-test results retain known kinds. Selected list routines
retain item and list kinds and diagnose definite argument mismatches.
Registered `Type::field` accesses and `Type::method(...)` signatures also
retain kinds, and static bodies use their declaring namespace without an
instance. Bare static method calls are an explicit non-goal; a bare name
that resolves to a static method on another type reports E0401 with the
required qualified form.

Explicit `is a T(name)` bindings retain their matched types along proven
Boolean guard paths, including short-circuit operands and guarded branches.
Ambiguous joins and possible rebinding remain conservative; general
flow-sensitive narrowing is unfinished.

Retained type annotations now check embedded widths, keyed-list keys and
template/typeof arguments in scope. Definite non-integer widths report E0223;
expressions already replaced during elaboration remain outside this pass.

Present concrete methods now receive interface contract checks for definite
parameter, result, arity and static mismatches (E0311). Missing implementations
remain runtime errors; full signature equivalence remains unfinished.
Composed extensions report E0225 for definite signature changes and inherit
omitted annotations, including substituted templates and when views.

Known variable, assignment, field, parameter and return contexts now type
untyped `evaluate` and `new` expressions. This includes qualified calls,
indexed targets and result metadata retained across TCM suspension. Calls and
expression bodies establish their own contexts. Unknown contexts still need
an explicit type; general bidirectional inference and full name resolution
remain unfinished.

Known list indexes and membership operands now receive definite-kind checks.
Membership accepts scalar lookup and list containment; list-to-list containment
respects duplicate counts without changing either input. Integer/Boolean/
enumeral sets support scalar and contained-list queries. Empty lists are
contained. Full set-domain typing, real-valued set membership and reference
qualification remain unfinished.

Scalar/list/reference aliases default through their declared representation.
Defaulting more than 64 aliases reports a bounded diagnostic; cyclic default
chains are rejected by that bound.

Wave 48: an enumerand that several types declare takes the type the context
expects, in the type pass and at run time; `E0741` also covers casts such as
`red.as_a(int)`, member receivers and `red == red`. A temporal `keep`
constraint reports `E0743` (GEN-12); it is not solved.

Wave 50: in a list literal and in `add`, `add0`, `push`, `push0` and
`insert` arguments, a shared enumerand takes the list's element type.

Value uses (TS-01, wave 52): the type pass binds each one as the runtime
finds it. A local stays bound after the block that declared it, so a later
use of the name reads the local, not a field, once the declaration has run.
Where the pass cannot tell whether it ran, the use has a definite kind only
if every candidate has that kind. A port read by name is no longer treated
as a same-named enumerand (`E0741`).

Typed expressions (TS-02, partial, wave 53): `typing::infer_program` returns
each expression's kind. An untyped parameter takes the kind all calls of that
method name supply, unless the program has ports or implemented interfaces, a
call of the name has a receiver of unknown type or the body stores another
kind into it. A member declared only in subtypes has the kind their
declarations share. The interpreter does not read the table.

Unresolved names (TS-11, wave 53): a value, method or `Type::` qualifier that
nothing declares is `E0745`, and static/instance misuse is `E0746`, both
before execution. The pass leaves a use to run time when it cannot prove it
wrong: subtype members, unknown receivers, template bodies and predefined
names or routines that are not implemented. A shared enumerand takes its type
from a comparison, membership, list method or typed context, and is `E0741`
where nothing supplies one.

Name diagnostics of the type pass (TS-01, wave 43): `E0740` for an event
path that names no declared event (event definitions, `on`, `expect`,
`assume`, TCM sampling events, `wait`, `sync`, `emit`); `E0741` for a bare
enumerand that several enumerated types declare, written as an untyped `var`
initializer or a `print`/`out`/`outf`/`append` argument; `E0742` for an
event declared twice in one type without `is only`. `E0740` accepts events,
event ports, `name: event` fields and coverage group names of any type on the
same `like`/`when` base chain, and skips coverage sampling events, HDL (`$`)
paths, `global` paths and receivers of unknown type. An ambiguous enumerand in
another position that supplies no type is still resolved without a
diagnostic.

## String matching, checks and soft constraints

`~` and `!~` evaluate native patterns (case-insensitive whole-string match,
`...` and `*`) and `/.../` AWK-style regular expressions through a
linear-time matcher. Malformed or unpinned pattern forms report E0410. The
semantics are independently authored and not reference-qualified. A
successful `~` sets the `$0`–`$N` captures, which read as strings;
assigning to one reports E0402 (LANG-18).

`check <name> that` names a check, and a failing check counts once.
`set_check` and `set_check_by_name` install effect rules (ERROR,
ERROR_CONTINUE, ERROR_BREAK_RUN, WARNING, IGNORE); the last matching rule
wins. `ERROR_AUTOMATIC` reports E0419. `raise_objection`/`drop_objection`
keep one run-wide `TEST_DONE` count; per-unit counters and drain time are
not modelled. Expect-rule and coverage `illegal` failures are not routed
through check-effect rules.

Soft constraints relax by priority: later-declared soft constraints win and
each generation site keeps the best satisfiable subset, exact up to five
soft constraints. This rule awaits reference-simulator confirmation.

`select` choices accept values, range lists, `min`, `max`, `edges`,
`others`, `normal` and `pass`. Each draw stays within the field's legal
range and repeats on every attempt, and a `select` ranks below the other
soft constraints (an implementation decision awaiting qualification). An
action-position `select` evaluates at runtime. Unevaluable choices, bad
weights and unsupported field types report E0426 (GEN-06). `min`, `max`
and `others` do not consider constraints that relate several fields.
Mixed set literals such as `x in [3, 7 .. 9]` also parse and evaluate in
`keep` and action expressions, in solver membership and in coverage
filters (LANG-21). A set literal that mixes enumerands of two enumerated
types reports E0223, and list-size constraints narrow through mixed sets
(LANG-24). Parts typed by field, qualified, list-item and method-call
paths such as `x.c` join that check; compound parts such as ternaries and
`as` casts are skipped (LANG-25).

An inline `do ... keeping` block constrains the item through `it.f`, `.f`
or a bare field name and reads outer names as snapshots; a constraint on
the whole `it` reports E0402. Event ports joined by `keep bind` share
occurrences, and event-port edges sample 9-state MVL values; an integer
read of an X value reports E0408 (LANG-13). The MVL edge rules are an
implementation decision, not reference-checked. Bound simple ports share
one value, the set's single `hdl_path()` or an interpreter-held value; two
different HDL paths in a set, or an event port bound into a simple port's
set, report E0427, and a bound event-port set occurs once per sampled
edge (LANG-20). These rules are implementation decisions awaiting
qualification. Elaboration keeps port direction and element type: a
write to an `in` port or a second `out` port in a bound set reports
E0428, and mismatched element types or a wrongly typed write report
E0429 (LANG-22, implementation decisions awaiting qualification;
elaboration-time checks are LANG-26). Method ports are modelled:
declaration errors report E0430, connection and call conflicts E0431
(LANG-19, implementation decisions awaiting qualification; gaps are
LANG-27). Event-port sampling reads the path set by
`remap_hdl_path()`, an implementation decision awaiting qualification
(LANG-23).

Every `keep` is a value constraint, a recorded binding/attribute (port
`hdl_path()`, event-port `edge()`, `pack_options()`/`per_inst_cover()`,
`keep bind` between the unit's own ports or to `empty`), or an unsupported
form that reports E0424 at run start (GEN-07). `is instance` unit fields
below `sys` are generated after their parent under their types'
constraints. A parent constraint that reaches into a child is rebased onto
the child and re-checked, and the tree retries up to 32 times before E0407
(GEN-13). `is instance` units declared only in `when` subtypes, `is
inline` fields and the MAIN sequence started for a driver are generated as
well; an Unsat MAIN sequence reports E0407 and its body does not start
(GEN-17). View unit fields without `is instance` get a default unit object that is
never generated, deactivated views release their child units, and `is
inline` on a unit-typed field reports E0230 (GEN-18; reactivated child
regeneration is GEN-23). The MAIN sequence's `pre_generate()` and `post_generate()` run
around its generation (GEN-19). Explicit `gen p`, `gen o.p`, scalar `gen` and `chosen_from`
co-constraints apply the instance's active `when` views' constraints
(GEN-10). Under `solver-pumpkin`, solves after the first in a run use
per-solve seeds, so sub-object retries reach enclosing constraints
(GEN-14). The joint sibling solve includes the keeps of active nested
views (GEN-15) and draws a per-solve seed on each call (GEN-20).
Conjuncts over child-unit paths are left out of the joint solve and
checked after the children are generated (GEN-21). A child unit whose
generation fails reports E0407 but keeps a violating value, and the run
continues, an implementation decision awaiting qualification (GEN-22;
stopping the run is GEN-23).

Solver and interpreter integer semantics (GEN-01): the IR accepts only
shapes whose signedness agrees with 5.6.3, and tests compare every
selectable backend with the interpreter point by point over small domains.
The solver domain of an unsized `int` or `uint` is 31 bits. Its `Unsat` is
reported only when no operation can wrap and the constraints stay
unsatisfiable over the 32-bit type; otherwise `gen` falls back to sampling.
A selected `when` view's solver answer is checked by the interpreter before
it is kept. A joint solve too large to search reports E0407 "no solution
found ... within the search budget" rather than "unsatisfiable". The joint
solve of active `when` views allows 64 slots and 8 generated fields per
list index and 8 split guards; a constraint coupling the views beyond one of
these reports E0980 (GEN-11). Shapes the joint solver cannot express still
fall back to view-by-view generation. Different backends may pick different
solutions for the same seed.

`keep {a; b; c}.all_different(it)` and `keep <list>.all_different(it)`
constrain generation (GEN-02). So do `keep <list>.sum(it) <op> <constant>`
and `keep <list>.is_a_permutation({..})` over integer constants: the items
are drawn to add up to a total in range, or shuffled from the constants, and
then checked. A sum or permutation that depends on another field is only
checked, so sampling may end in E0407. A constraint list too wide for exact solving
takes checked solver candidates after 100 failed samples, within the search
budget; beyond it `gen` reports E0407.

Quotients and remainders with any divisor expression solve with truncation
toward zero (GEN-03). A generation candidate that divides by zero is
rejected; a constant zero divisor reports E0403.

`gen` of a nested struct path applies and checks the constraints of every
enclosing instance over that path, including those reading sibling fields
(GEN-04). Sibling sub-objects are solved together over their integer
leaves, after 100 failed samples at the top level, and `keep p == q` makes
both fields refer to one object. Paths deeper than 8 fields and Boolean,
enumeral and list leaves are only sampled and checked, so a relation that
sampling cannot hit ends in E0407.

A `chosen_from` target and the other fields of the same `gen` are solved
together (GEN-08): the element is chosen and the rest solved around its
integer leaves. `==` and `!=` against the whole target are evaluated. If
the list is itself generated by that `gen`, elements are only filtered. An
explicit `gen` of the target alone filters the list, because the other
fields are inputs.

A range-generated field's reduced set comes from interval algebra over
comparisons, memberships, `&&`, `||`, `=>` and `not`. Conjunctions over
several fields reduce each field (GEN-09). Other shapes of one field, such as
arithmetic, are evaluated over every value of types with at most 65536
values. E0317 reports a constraint relating two range-generated fields, a
wider field under such a shape, and `select` or bitwise operators.

## List queries

List extrema `min`, `max`, `min_index` and `max_index` accept an optional
per-item key expression such as `it.score`. They return the selected
original item or its index; the latest item wins a tie.

List queries `has`, `count`, `all` and `all_indices` accept one boolean
expression with `it` bound to each item. Filtering preserves order and
returns a fresh list; item expressions bind both `it` and the zero-based
`index` snapshot, including in `all_indices`, `count`, and `apply`.
`and_all` and `or_all` also accept an expression and reduce its Boolean
results across the list.
`first`, `last` and their index forms stop at the first match in the
search direction. A search with no match reports `E0402`.
`all_different` checks for duplicate items or expression keys.
`unique()` and `unique(expr)` return the first original item for each
distinct value or key in a fresh list.
`sort()` and `sort(expr)` return stable sorted copies for comparable
integer, real, or string keys of one kind.
`sort_by_field(field)` sorts struct items by a named scalar field.
`get_indices(indexes)` returns a fresh list in index order, including duplicates.
`resize(size)` changes a list in place, keeping its prefix and filling
new slots with the element type's defaults. An optional second argument
supplies an expression evaluated for each new slot. Pass `FALSE` as the
third argument to replace the entire list, and use `UNDEF` as the second
argument to select typed defaults. One call can fill up to 65536 slots.

## Coverage

Coverage starts disabled. Enable it in a `sys.setup()` extension:

```e
extend sys {
    setup() is also {
        set_config(cover, mode, normal, max_int_buckets, 16);
    };
};
```

Declarative options outside the supported group or item scope report `E0224`.
`run --coverage` reports collected data. Mode `off` pauses collection
without clearing counts; `count_only` also collects counts. Boolean
values can enable or disable collection. The bucket limit accepts
0–65536 and can change before the first sampling event.
`set_config(print, radix, dec|hex|bin)` sets the `print` action's integer
radix; `set_config(memory, gc_threshold, N)` is validated and recorded
without effect. Each call commits atomically. Other configuration
categories/options report E0419 (COV-07,
[../docs/RUNTIME_CONFIG.md](../docs/RUNTIME_CONFIG.md)). Item, cross and
transition `using also` overrides in `cover ... is also` extensions
replace the earlier item's options, with `prev` composing its filters;
The option list may be parenthesised, `using also (...)`, an
implementation decision. `never` remains unsupported (COV-01).
`covers.set_per_inst_for_struct`, `covers.set_unicov_hier`,
`covers.set_cross_instance_collection` and `covers.get_top_size_items`
store and query a coverage hierarchy (`RunResult::runtime_config`), and
`run --coverage` prints cross-instance aggregates of basic items. These
semantics are implementation decisions documented in
[../docs/RUNTIME_CONFIG.md](../docs/RUNTIME_CONFIG.md), not
reference-checked; the browser JSON does not include the aggregates
(LANG-16).
`set_config(cover, at_least, N)` sets the default hit goal before sampling.
`set_config_max(cover, ...)` raises `max_int_buckets` and `at_least`
before sampling and accepts a lower or equal request as a no-op.
Range goals override item goals, which override group/global defaults.
Integral ranges support a bucket width and per-range goal, for example
`range([0..9], "", 3, 2)` creates buckets 0–2, 3–5, 6–8 and 9, each
with goal 2. A named range uses `UNDEF` for its width. Zero-goal buckets
retain counts but do not contribute to bucket grades or show holes.
Explicit range construction is limited to 65536 buckets per item.
An integral `range()` written as a mixed set literal, such as
`range([0, 3 .. 5])`, makes one bucket over the union of its parts; a
width splits each part separately and `ignore`/`illegal` apply per part
(COV-12, an implementation decision awaiting qualification). Real items
take the same union form, and reports print each interval (COV-13).
Enumeral ranges use declaration order, including aliases and inline
field types. Real items accept finite constant bounds and positive
widths, including supported arithmetic over initialized const fields.
Subdivided intervals are upper-exclusive until the
last bucket, which includes the range endpoint. Basic real bucket
masks support comparisons, Boolean combinations, and bounded interval
classification of real arithmetic. Cross and transition masks use the
same arithmetic proofs on direct sources. Wider unresolved predicates
and general constant/type resolution remain gaps.
Run the independently authored example with
`cargo run -- run examples/coverage_config.e --seed 1 --coverage`.
The range example is `examples/coverage_ranges.e`.

Basic items accept `ignore` and `illegal` Boolean predicates over their own
value and constants. Per-unit `instance_ignore` and `instance_illegal`
also bind `inst` to the containing unit. Excluded observations do not add
hits or derived combinations; wholly excluded buckets leave grades and
holes. Illegal observations add DUT errors after check hooks by default;
`set_config(cover, check_illegal_immediately, TRUE)` reports them at sampling.
The example is `examples/coverage_effects.e`. Simultaneous ignore/illegal
matches currently prefer ignore; this policy and deferred phase ordering
have not been compared against Specman.

Cross/transition `ignore` and `illegal` predicates can use participating
basic scalar items. Transitions also bind `prev_<source>` to the previous
sampled value, even inside one bucket. Instance variants additionally bind
`inst`. Excluded observations do not reach child items; wholly excluded
combinations leave grades. Integral/Boolean classifiers use interval proofs
for supported comparisons, logic, membership and safe arithmetic, then split
uncertain ranges and test concrete witnesses. The per-item refresh budget is
65536 scalar-domain work units, including proofs and concrete checks; excess
work reports E0402. See `examples/coverage_domain_proofs.e` for wide ranges.
Real/string/enumeral sources filter observations without finite grades.
Composite-valued predicate operands remain unsupported; whole-node constant
filters work over nested sources. See `examples/derived_effects.e`.

Crosses and transitions accept their own `when`, `no_collect`,
`instance_no_collect`, `at_least` and `weight` options. A filtered transition
still follows consecutive legal source observations. Derived goals inherit
item → group → runtime precedence; zero goals are ungraded, and hidden
items leave group grades. Crosses and transitions can consume previously
named basic, cross or transition items in the same group. Nested histories
preserve bucket identities and per-unit masks; filtered parents provide no
fresh child source. E0224 diagnoses unknown/forward references, duplicate
names and malformed source counts. Expanded tuples are limited to 65536
scalar components; this is a resource bound, not a standard restriction.
Run `examples/coverage_derived.e` for a filtered cross/transition example
and `examples/coverage_graphs.e` for nested transition history.

Coverage groups can use `per_unit_instance` (or
`per_unit_instance = unit_type`) to keep separate counts for containing
units. Group/basic-item `when` expressions filter sampling; per-unit
`instance_no_collect = inst.flag` expressions filter presentation.
`no_collect` hides an item while preserving its values for crosses and
transitions. See `examples/coverage_units.e` for a runnable unit example.
Scope follows the field tree under `sys`; shared objects use their first
visited path, with the existing bounded instance walk. A detached owner
without the requested containing unit reports an error.

Coverage state can be saved to and restored from a project-owned `.ucd`
text file with `covers.set_ucd_path`, `write_ucd` and `read_ucd`
([../docs/COVERAGE_DATABASE.md](../docs/COVERAGE_DATABASE.md), COV-11).
`e1647 run --ucd-load FILE` and `--ucd-save FILE` load and save it around
a run (COV-14; CI's check-wasm job compiles the wasm32 branch). `messagef` and
`message` require a LOW, MEDIUM or HIGH first argument (STD-07). `set_config(message,
...)` options are described in
[../docs/RUNTIME_CONFIG.md](../docs/RUNTIME_CONFIG.md) (STD-03, partial).

## HDL bridge

The native HDL bridge has an
[explicit xezim qualification profile](../docs/HDL_QUALIFICATION.md) covering
signed 32-bit transfers, counter edges, errors, VCD and HDL code coverage.
Startup and command waits are bounded; simple ports also carry packed four-state vectors
(E0800 for a width mismatch), a path the CI profile runs against live
xezim. Integer writes to wider signals use the vector write, which the
profile also runs against live xezim. A separate CI job builds the image and runs the real profile. Explicit
`hdl_run` returns after due SystemVerilog nonblocking updates at the target
tick. The e scheduler advances independently.

## Qualification

CI checks the native interpreter against recorded observations from two
source-pinned Specman 2025.03 runs. A separate case runner checks newer
candidates against their expected values and accepts a configured authorized
reference adapter for live comparison. See the
[qualification corpus](../qualification/README.md) and
[../docs/VERIFICATION.md](../docs/VERIFICATION.md).
