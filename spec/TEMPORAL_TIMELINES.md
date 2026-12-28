# Event-specific temporal timeline design (TMP-01)

This is the implementation design for task **TMP-01** in
[REMAINING_WORK.md](REMAINING_WORK.md). It is a design, not a claim that
compound timelines are implemented. TMP-02 (value history), TMP-03
(same-cycle samples), TMP-04 (rebinding/indexed paths) and HDL-02 (scheduler
coordination) build on it.

## Original model

Before the migration slices below, the interpreter kept one global cycle log. `emit` appends an event
occurrence to the current cycle state; temporal waits and rules retain
expression-result samples and re-evaluate over that log. This works for the
tested single-timeline subset, but it has three structural limits:

- multiple occurrences in one cycle collapse to one sampled state;
- event-specific sampling clocks share a global sequence;
- per-instance monitor ownership does not imply per-instance compound event
  timelines.

Changing the log format without a model would make these limits harder to
remove. The design separates **occurrences**, **sampling clocks** and
**monitor cursors**.

## Design goals

- Deterministic ordering for identical seeds and identical HDL input.
- One occurrence identity per event firing, even when several firings share
  a cycle.
- Independent sampling streams for explicit event clocks and per-instance
  compound events.
- No unbounded history retention: each monitor declares what it needs and
  retires it when finished.
- Backward compatibility through a shadow/comparison phase before replacing
  the global log.

## Core model

```text
OccurrenceId(u64)       monotonic within one run
TimelineId(u32)         one sampling clock or event stream
SampleId { timeline, tick, sequence }
Timeline {
    id,
    kind: GlobalCycle | EventClock(EventId) | InstanceEvent(InstanceId, EventId)
          | SimulatorEdge(SignalPath),
    samples: Vec<Sample>
}
Sample {
    id,
    cycle: u64,
    sequence: u32,         // ordering within a cycle
    values: SampleValues,  // expression results or signal values
    occurrences: Vec<OccurrenceId>
}
MonitorCursor {
    monitor_id,
    timelines: Vec<TimelineId>,
    positions: Vec<usize>, // consumed prefix per timeline
    retirement: RetireWhen
}
```

`SampleValues` stays deliberately narrower than a full variable snapshot.
TMP-02 decides which variable/list values must be captured and their
resource bounds. TMP-01 only defines where those values live.

## Timeline construction

- A global cycle timeline remains for ordinary cycle-based waits and the
  scheduler's deterministic turn order.
- Each explicit event clock gets an event timeline. A firing appends one
  occurrence and one sample, even if another firing occurred in the same
  cycle.
- Each created instance gets its own monitor registry. A compound event on
  an instance samples the timelines named by that event's operands.
- HDL edge sources get simulator-edge timelines. The HDL bridge supplies
  ordered samples; the interpreter does not infer an ordering the bridge did
  not observe.
- Bare, dotted and object-alias event references must resolve to the same
  `(owner, event)` identity before a timeline is selected.

## Monitor evaluation

A temporal wait or rule is compiled into a monitor with:

1. the set of timelines it reads;
2. a cursor per timeline;
3. a sampling-point rule (cycle close, event occurrence, quit, or an HDL
   sampling point);
4. a retention rule (last value, bounded window, or full attempt history).

At each scheduler turn, the monitor consumes only newly appended samples.
For compound events, the evaluator aligns operands by occurrence identity
and clock semantics, not by assuming that equal cycle numbers mean the same
state. A match records the exact sample IDs used, so failure actions and
resumed attempts cannot accidentally switch to newer values.

## Rebinding and indexed paths

Event references bind when a wait/rule attempt starts. Rebinding during an
active attempt must be an explicit operation:

- existing attempts retain their timeline IDs;
- new attempts use the rebound reference;
- indexed event receivers resolve to a stable receiver/event identity
  before timeline selection;
- static event paths remain type-qualified and instance-independent.

If the standard does not define a rebinding case, the implementation must
keep the current conservative behavior and document the boundary rather
than choosing a new semantics.

### Implemented binding rules (TMP-04)

These are implementation decisions; no conformance is claimed.

- A `wait`/`sync` is one attempt. It binds its event paths, receivers and
  list indexes when it starts, and keeps them while suspended. The next
  `wait` binds again.
- An `@event` TCM binds its sampling event at the start and body entry; the
  path may index a list (`run() @items[1].clk`) or a static list field
  (`@sys::shared[0].clk`).
- An `expect`/`assume` rule starts attempts at every sampling point. Where a
  cycle closes, its paths are bound again, and attempts starting in that
  cycle use that binding. Attempts already started keep theirs. For `=>` the
  attempt is the left side together with the obligation it opens.
- A NULL receiver binds to no event, so attempts started then do not match.
  A path that cannot be evaluated (an index out of range) reports its
  diagnostic once and new attempts keep the previous binding.
- A success-required rule (no `=>`, `not` or `fail`) is satisfied by a
  success under any binding, and a rule still fires at most once.
- Each distinct binding keeps one monitor for the rest of the run. A rule
  instance has at most 64; a further one reports `E0900` and keeps the
  previous binding.

## Same-cycle ordering

Every occurrence gets `(cycle, sequence)`. `sequence` increases in the order
the scheduler commits occurrences. Same-cycle samples are distinct even
when values compare equal. Temporal operators that are defined over states
may still coalesce states, but the coalescing is an explicit operation on a
known timeline, not an accidental property of the log.

## Scheduler and HDL boundary

The scheduler owns cycle advancement and monitor turns. The HDL bridge owns
observed simulator edge order. HDL-02 adds automatic coordination by
mapping an HDL sample to the interpreter cycle and sequence at the defined
checkpoint. Until then, `hdl_run` keeps its explicit post-NBA boundary, and
injected histories remain the deterministic test seam.

## Memory and resource bounds

- Each monitor declares a retention bound at construction. Unbounded
  obligations keep only the state required by their temporal operator.
- Finished/expired monitors release cursors and samples they exclusively
  own.
- A shared sample is reference-counted by timeline, not copied per monitor.
- Exceeding a configured history bound reports a bounded diagnostic rather
  than growing without limit.
- End-of-run exhaustion of an unbounded obligation remains clause 12.3.3
  semantics, not an error.

## Migration slices

1. **Shadow timeline instrumentation.** Assign occurrence/sample IDs and
   compare current monitor results against the existing log. No behavior
   change.
2. **Global cycle timeline.** Move ordinary waits/rules to timeline cursors
   with one sample per cycle, preserving current results.
3. **Event clocks.** Add event timelines and explicit sampling clocks.
4. **Per-instance compound timelines.** Enable compound events with
   independent operand streams and per-instance monitor registries.
5. **Same-cycle samples.** Stop collapsing occurrences and add TMP-03
   regressions.
6. **Rebinding/indexed paths.** Implement TMP-04 with attempt-scoped
   binding semantics.
7. **HDL coordination.** Feed simulator edges into the same model, then
   tackle HDL-02.
8. **Retire the global-only log.** Remove compatibility paths after
   fixture, native and reference comparisons pass.

## Slice status

- Slice 1 (shadow instrumentation): landed.
- Slice 2 (global cycle timeline): landed. Every event occurrence,
  including static `emit`, is appended to the global cycle timeline and to
  its event's timeline. Boolean, numeric and edge samples live on one
  sample timeline per rule/wait context (`TimelineKind::ContextSamples`,
  one sample per cycle, re-sampling a slot replaces its value).
  `temporal::succeeds` waits and rule `observe` read their sampled path
  through a `PathCursor`: closed cycles are consumed from the timelines
  once, and only the open cycle is re-read. The occurrence queries (event
  sampling clocks, "already emitted this tick") also read the event
  timelines.
- Slice 8 (retire the global-only log): landed for the log itself. While
  both existed, every cursor path and occurrence answer was compared with
  the old per-cycle `temporal_log`, and the comparison was clean over all
  `tests/fixtures/**/*.e` programs and the unit tests. The log was then
  removed. `RunResult::shadow_divergences` now counts timeline
  inconsistencies (global cycle timeline versus the sum of event
  timelines, per cycle); it is 0 on all fixtures.
- Slice 3 (event clocks): landed for explicit `@event` sampling in rules
  and waits, and for the default clock of a TCM body (the counting rules are
  below).
- Slice 4 (per-instance compound timelines): landed. Event keys are
  physical instance keys, a path cursor reads only its operands' event
  timelines and its own sample context, and a finished monitor releases
  that context's samples.
- Slice 5 (same-cycle samples, TMP-03): landed for event occurrences; the
  counting rules are below.
- Slice 6 (rebinding/indexed paths, TMP-04): landed (rules above).
- Slice 7 (HDL edges): landed with HDL-02 (`hdl_sync`).

## Counting same-cycle occurrences (TMP-03)

A monitor's path has one state per sampling point, built from the operand
events' occurrences in emission order (TMP-12). Events share a point until
one already in it occurs again, which starts the next point. A cycle where
nothing repeats is one point, so events that occur once each are
simultaneous in either order. `y`, `x`, `x` gives `{y, x}` then `{x}`, which
matches `{@y; @x}` and not `{@x; @y}`. The last point is the cycle close.

- Event atoms, sequences, event repeats (`[n]*@e`) and `=>` see each
  occurrence. `wait [2]*@e` completes on two emissions in one cycle, and
  `@e => q` opens one obligation per occurrence.
- `cycle`, `[n]*cycle` and delays consume whatever is left of the current
  cycle plus one whole cycle, so extra occurrences do not change cycle
  counts.
- Propositions and edges are sampled once per cycle, at the cycle close.
  The other points read "no edge", and neither a proposition nor its `not`
  or `fail` holds there. Repeated occurrences therefore never repeat a
  sample.
- `and` at the cycle close reads every event of the cycle and its samples,
  so a conjunction of events and propositions does not depend on how
  repeats split the cycle.

Limits:

- Order between two events that share a sampling point is not
  represented.
- Expression values are not re-sampled per occurrence: a cycle has one
  result per operand (see value history below).

A sequence holds tightly only when its last item ends at the last state of
the path (TMP-11). A repeat item with a zero count takes no state.

## Explicit event clocks

An `@event` moves down to the atoms it samples, and an inner `@event`
overrides it (12.1.4, 12.2.6). `cycle`, `sys.any`, `new_time` and `sim`
are the per-cycle context clock. An atom under any other event holds over
one period of that event: the sampling points after its previous occurrence
up to and including the next one.

- An event atom succeeds at the end of the period when the event occurred
  anywhere in it, once per period. `cycle @q` is one period of `q`, so
  `[2]*@a @q` needs `a` in two consecutive periods.
- A proposition or edge is read when the clock occurs and holds where the
  period ends (see value history below). Neither it nor its `not` or `fail`
  holds between occurrences of the clock.
- An occurrence counts only within the attempt: one that precedes the
  start of a wait or the end of the preceding sequence item is not sampled.

## Value history (TMP-02)

These are implementation decisions; no conformance is claimed.

History holds operand results, never variables. For each rule or pending
wait a sample keeps the Boolean result of a `true(..)`, the integer of a
repeat bound or `delay`, and the result of an edge routine. An edge also keeps
the one previous scalar it compares with. No list, struct or variable is
copied, and no expression can read an older value of one.

When an operand is read:

- Under an explicit `@event`, including a TCM's default clock, at the first
  occurrence of the event in the cycle that the rule or wait sees, when it is
  emitted and before its `on` blocks and waiters run. Later occurrences in
  the same cycle reuse that result. A rule or wait created after the
  occurrence reads the operand when it is first checked.
- On the cycle clock, for a rule at the cycle close and for a wait when the
  waiting TCM takes its turn.

What a later change does:

- A recorded result never changes. Writing a variable, adding to or clearing
  a list, or writing a struct field affects later samples only.
- An operand is evaluated through references: a list or struct alias reads
  the shared object's contents at the sampling point, and rebinding a field
  changes which object later samples read.
- A wait's operands see the locals of the waiting method's frame.
- Edge routines compare Boolean, integer, enumeral and finite real values.
  Another operand, such as a list, cannot be evaluated: the rule reports
  that and a wait is `E0402`.

Resource bounds:

- At most one result per operand, per rule or wait, per cycle.
- A wait's samples are released when it completes or is abandoned, and a
  temporal wait that stays unsatisfied for 1,000 cycles is `E0409`.
- A rule keeps its samples until it fires or the run ends. The run's cycle
  budget (5,000 cycles, `E0409`) bounds that history.
- A rule has at most 64 event bindings (`E0900`).

## detach, delay and exec

These are implementation decisions (TMP-06); no conformance is claimed.

- `detach(te)` succeeds where `te` does, with `te` started anywhere from the
  start of the enclosing attempt rather than where the enclosing sequence
  reaches it. A `detach` that is the whole expression, or an `or`
  alternative of it, is its operand.
- `delay(n)` counts time, and the run loop's time unit is one virtual cycle;
  a simulator's time units are not read. No sampling event applies to it,
  including a TCM's default clock. At the start of an attempt it succeeds `n`
  cycles after that start; after a preceding sequence item (or as the right
  side of `=>`) it succeeds `n` cycles after what precedes it. The next
  sequence item is sampled after that. `delay(0)` succeeds at once. A negative
  or non-integer value is `E0402` in a wait and reported by the rule.
- `te exec { actions }` runs the actions at each sampling point where `te`
  succeeds, once per point, however many attempts succeed there. `te` is
  started where the enclosing expression would start it: a sequence item
  after the preceding items, the right side of `=>` after the left. Blocks of
  sub-expressions run before those of the expressions containing them. In a
  wait they run in the method's frame, up to the point where the wait
  succeeds; in a rule they run on the declaring instance until the rule
  fires. The actions are atomic: a `wait` or `sync` written there is `E0902`,
  and one reached through a call is `E0425`.

## `cycle` at the start of a wait (TMP-13)

A temporal wait starts after the current cycle's occurrence, so that cycle
never completes a `cycle`: `wait {cycle}` resumes in the next cycle and
`wait {[2]*cycle}` two cycles later, like `wait cycle` and `wait [2]*cycle`.
Under `@event`, an occurrence emitted before the wait does not close a
`cycle` of that event, while a later one in the same cycle does. Event atoms
are unchanged: `emit e; wait @e` still completes at once. `delay(n)` counts
time from the start of the wait and is unchanged. This is an implementation
decision; no conformance is claimed.

## Default clock of a TCM

In the body of an `@event` TCM, `event` (bound to the instance's physical
event when the body starts) is the sampling event of every temporal action
that names none (12.1.4, 17.1.2). Every-cycle events keep the global clock.

- `wait cycle`, `wait [n]*cycle` and `sync` resume at the n-th later
  occurrence of the clock. `wait [0]` does not suspend.
- A temporal `wait`/`sync` is sampled as if written `(te) @event`; an inner
  `@other` still overrides it. A `detach` of an atom with no clock of its own
  is that atom.
- The attempt starts after the clock occurrence the TCM is at: that
  occurrence and everything emitted before it are not sampled.
- A negation of a sequence, repeat, `and` or `or` is decided only where one
  of its clocks occurs.
- The waiting TCM resumes in the cycle of the clock occurrence. A completion
  in the cycle the action started consumes one unit of the cycle budget, so
  TCMs that emit each other's clock end with `E0409`.
- A called TCM uses its own event; an ordinary method does not inherit one.
  A TCM body run outside the scheduler counts cycles.

## Test matrix

- two identical emissions in one cycle, and two different emissions;
- event clock before/after a waiter's turn;
- two instances with same-named events and compound waits;
- alias/dotted/bare references to the same physical event;
- event reference rebinding before and during an active attempt;
- indexed event receivers;
- `change`/`rise`/`fall` on Boolean, integer, enumeral, finite real, MVL and
  custom-numeric operands (MVL/custom remain later implementation tasks);
- static event paths in temporal expressions;
- long-running obligations with bounded retention;
- HDL injected histories with multiple edges at one target tick.

## Completion criteria for TMP-01

TMP-01 is complete when the interpreter uses explicit occurrence/sample
identities and per-timeline cursors for compound events, existing tests
still pass through the compatibility comparison, and TMP-02/TMP-03/TMP-04
can be implemented without changing the timeline model again.
