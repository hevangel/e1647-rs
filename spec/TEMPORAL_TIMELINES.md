# Event-specific temporal timeline design (TMP-01)

This is the implementation design for task **TMP-01** in
[REMAINING_WORK.md](REMAINING_WORK.md). It is a design, not a claim that
compound timelines are implemented. TMP-02 (value history), TMP-03
(same-cycle samples), TMP-04 (rebinding/indexed paths) and HDL-02 (scheduler
coordination) build on it.

## Current model

The interpreter keeps one global cycle log. `emit` appends an event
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
- Slice 3 (event clocks) and slice 4 (per-instance compound timelines):
  partly. Event keys are physical instance keys, so each instance's event
  has its own timeline and compound events do not share matches across
  instances. A path cursor still reads every event timeline instead of
  only the operands' timelines, and explicit event clocks still select
  cycles (`temporal_sampling_occurs`) rather than being sample streams of
  their own.
- Slice 5 (same-cycle samples, TMP-03): not started. `PathCursor` folds
  the occurrences of one cycle into one `State` with a count, so
  occurrences in one cycle are still collapsed for temporal evaluation.
  Splitting them needs the path to carry one state per `(cycle, sequence)`
  and a decision on how cycle-based operators count them.
- Slices 6 and 7 (rebinding/indexed paths, HDL edges): not started.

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
