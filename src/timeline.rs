//! Event-timeline model (TMP-01).
//!
//! Defines the occurrence/sample/timeline identities from
//! `spec/TEMPORAL_TIMELINES.md`. The interpreter appends every event
//! occurrence here and answers "did this event occur in this cycle"
//! from these timelines. Compound-event monitors and rules read their sampled
//! path through [`PathCursor`]s over these timelines.

use crate::ast::{EdgeRoutine, Expr};
use crate::temporal::State;
use std::collections::{BTreeMap, BTreeSet};

/// Stable identity of one event firing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OccurrenceId(pub u64);

/// Stable identity of one sampling timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimelineId(pub u32);

/// Identity of one sample: timeline, cycle and within-cycle sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleId {
    pub timeline: TimelineId,
    pub cycle: u64,
    pub sequence: u32,
}

/// The sampling clock or event stream behind a timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelineKind {
    GlobalCycle,
    EventClock(OccurrenceId),
    InstanceEvent {
        instance: u64,
        event: OccurrenceId,
    },
    SimulatorEdge(String),
    /// Expression samples (propositions, numeric bounds, edge results)
    /// recorded for one rule or wait context.
    ContextSamples(u64),
}

/// One recorded expression sample (12.2.4, 12.2.18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub expr: Expr,
    pub kind: ProbeKind,
    /// The explicit-clock sample this probe was taken at: the first
    /// occurrence of the sampling event in the probe's cycle on the
    /// clock's own timeline. `None` for the global cycle clock.
    pub clock: Option<SampleId>,
    /// The key of the explicit sampling event whose occurrences the
    /// operand is read at; `None` for the global cycle clock.
    pub event: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeKind {
    Boolean(Option<bool>),
    Numeric(Option<i128>),
    Edge(EdgeRoutine, Option<bool>),
}

impl Probe {
    /// Two probes name the same sample slot when the expression and kind
    /// (and edge routine) match; a later value replaces the earlier one.
    fn same_slot(&self, other: &Probe) -> bool {
        self.expr == other.expr
            && self.event == other.event
            && match (&self.kind, &other.kind) {
                (ProbeKind::Boolean(_), ProbeKind::Boolean(_))
                | (ProbeKind::Numeric(_), ProbeKind::Numeric(_)) => true,
                (ProbeKind::Edge(a, _), ProbeKind::Edge(b, _)) => a == b,
                _ => false,
            }
    }
}

/// A value captured at a sampling point. The runtime's full `Value` type
/// is intentionally not referenced here: temporal history keeps operand
/// results only (spec/TEMPORAL_TIMELINES.md, value history).
#[derive(Debug, Clone, PartialEq)]
pub enum SampleValue {
    Bool(bool),
    Int(i128),
    Real(f64),
    Text(String),
}

/// One sampled state on one timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub id: SampleId,
    pub values: Vec<(String, SampleValue)>,
    pub probes: Vec<Probe>,
}

/// One independent sampling timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    pub id: TimelineId,
    pub kind: TimelineKind,
    samples: Vec<Sample>,
    sequences: std::collections::BTreeMap<u64, u32>,
}

impl Timeline {
    fn new(id: TimelineId, kind: TimelineKind) -> Self {
        Self {
            id,
            kind,
            samples: Vec::new(),
            sequences: std::collections::BTreeMap::new(),
        }
    }

    /// Append one sample. Multiple samples in one cycle receive distinct
    /// sequence numbers, so occurrence identity is never lost.
    pub fn append(&mut self, cycle: u64, values: Vec<(String, SampleValue)>) -> SampleId {
        let sequence = self.sequences.entry(cycle).or_insert(0);
        let id = SampleId {
            timeline: self.id,
            cycle,
            sequence: *sequence,
        };
        *sequence += 1;
        self.samples.push(Sample {
            id,
            values,
            probes: Vec::new(),
        });
        id
    }

    /// Record an expression sample at `cycle`. A cycle has one sample
    /// per context timeline; re-sampling the same slot in the same cycle
    /// replaces the earlier value.
    pub fn upsert_probe(&mut self, cycle: u64, probe: Probe) {
        if self
            .samples
            .last()
            .is_none_or(|last| last.id.cycle != cycle)
        {
            self.append(cycle, Vec::new());
        }
        let Some(last) = self.samples.last_mut() else {
            return;
        };
        match last.probes.iter_mut().find(|held| held.same_slot(&probe)) {
            Some(held) => *held = probe,
            None => last.probes.push(probe),
        }
    }

    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    /// Samples whose cycle lies in `from..to`. Samples are appended in
    /// cycle order, so this is a binary search.
    pub fn range(&self, from: u64, to: u64) -> &[Sample] {
        let lo = self
            .samples
            .partition_point(|sample| sample.id.cycle < from);
        let hi = self.samples.partition_point(|sample| sample.id.cycle < to);
        &self.samples[lo..hi.max(lo)]
    }

    /// Drop every sample (a finished monitor releasing what it owned).
    pub fn release(&mut self) {
        self.samples = Vec::new();
        self.sequences.clear();
    }

    /// Number of samples appended in `cycle` (the next within-cycle
    /// sequence number).
    pub fn count_in_cycle(&self, cycle: u64) -> usize {
        self.sequences.get(&cycle).copied().unwrap_or(0) as usize
    }

    pub fn get(&self, id: SampleId) -> Option<&Sample> {
        self.samples.iter().find(|sample| sample.id == id)
    }

    /// The first sample appended in `cycle`, if any.
    pub fn first_in_cycle(&self, cycle: u64) -> Option<SampleId> {
        self.range(cycle, cycle.saturating_add(1))
            .first()
            .map(|sample| sample.id)
    }
}

/// A monitor's read cursor into one timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorCursor {
    pub timeline: TimelineId,
    pub position: usize,
    pub retained: Vec<SampleId>,
}

impl MonitorCursor {
    pub fn new(timeline: TimelineId) -> Self {
        Self {
            timeline,
            position: 0,
            retained: Vec::new(),
        }
    }
}

/// Collection of independent timelines for one run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimelineSet {
    timelines: Vec<Timeline>,
}

impl TimelineSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create(&mut self, kind: TimelineKind) -> TimelineId {
        let id = TimelineId(self.timelines.len() as u32);
        self.timelines.push(Timeline::new(id, kind));
        id
    }

    pub fn get(&self, id: TimelineId) -> Option<&Timeline> {
        self.timelines.get(id.0 as usize)
    }

    pub fn get_mut(&mut self, id: TimelineId) -> Option<&mut Timeline> {
        self.timelines.get_mut(id.0 as usize)
    }

    pub fn timelines(&self) -> impl Iterator<Item = &Timeline> {
        self.timelines.iter()
    }

    /// Append a sample to one timeline.
    pub fn append(
        &mut self,
        timeline: TimelineId,
        cycle: u64,
        values: Vec<(String, SampleValue)>,
    ) -> Option<SampleId> {
        Some(self.get_mut(timeline)?.append(cycle, values))
    }

    /// Record an expression sample on a context timeline.
    pub fn upsert_probe(&mut self, timeline: TimelineId, cycle: u64, probe: Probe) {
        if let Some(timeline) = self.get_mut(timeline) {
            timeline.upsert_probe(cycle, probe);
        }
    }

    /// Consume samples appended since the cursor's last position. The
    /// cursor records the sample IDs it retained, so a later attempt
    /// cannot silently switch to newer values.
    pub fn poll(&mut self, cursor: &mut MonitorCursor) -> Vec<Sample> {
        let Some(timeline) = self.timelines.get(cursor.timeline.0 as usize) else {
            return Vec::new();
        };
        let new = timeline.samples[cursor.position..].to_vec();
        cursor.position = timeline.samples.len();
        cursor.retained.extend(new.iter().map(|sample| sample.id));
        new
    }
}

/// A monitor's materialized sampling path. Each cycle `from..` contributes
/// one state per sampling point, built from the operand events' occurrences
/// in emission order: events share a point until one already in it occurs
/// again, which starts the next point. A cycle where nothing repeats is one
/// point. The last point is the cycle close. Cycles before the open cycle
/// are final and are consumed once; the open cycle is re-read because more
/// samples can still be appended to it.
///
/// Counting decision (TMP-03): the path counts sampling points. Event atoms
/// and event repeats (`[n]*@e`) see every occurrence. `cycle` (and so
/// `[n]*cycle`, delays and `wait [n]*cycle`) consumes whatever is left of
/// the current cycle plus one whole cycle, so cycle counts are unchanged
/// by extra occurrences. Propositions and edges are sampled once per cycle
/// and belong to the cycle close (the other points read "no edge"), so
/// repeated occurrences never repeat a sample. Numeric repeat bounds are
/// readable at every point.
#[derive(Debug, Clone, Default)]
pub struct PathCursor {
    from: u64,
    states: Vec<State>,
    /// States belonging to final cycles, and the number of those cycles.
    final_len: usize,
    final_cycles: u64,
    scope: Option<PathScope>,
}

/// The timelines one monitor reads: the event keys of its operands and
/// sampling clocks, and its own expression-sample context. A cursor
/// without a scope reads every timeline (unit tests only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathScope {
    pub events: BTreeSet<String>,
    pub context: u64,
    /// Occurrences emitted up to this emission order precede the attempt
    /// and are not sampled.
    pub after: Option<i128>,
    /// Set for a `wait`: the cycle it started in and the last occurrence
    /// emitted before it. Neither completes a `cycle` (TMP-13).
    pub started: Option<(u64, Option<i128>)>,
}

/// The timelines a path is read from: event timelines keyed by event
/// path, and expression-sample timelines keyed by rule/wait context.
pub struct PathSources<'a> {
    pub timelines: &'a TimelineSet,
    pub events: &'a BTreeMap<String, TimelineId>,
    pub contexts: &'a BTreeMap<u64, TimelineId>,
}

impl PathCursor {
    pub fn new(from: u64) -> Self {
        Self {
            from,
            ..Self::default()
        }
    }

    /// A cursor restricted to one monitor's operand timelines and its own
    /// context sample timeline.
    pub fn scoped(scope: PathScope) -> Self {
        Self {
            scope: Some(scope),
            ..Self::default()
        }
    }

    /// Bring the path up to cycle `end` (exclusive). `open` is the
    /// current cycle: states before it never change again.
    pub fn sync(&mut self, sources: &PathSources, from: u64, end: u64, open: u64) -> &[State] {
        if from != self.from {
            *self = Self {
                from,
                scope: self.scope.take(),
                ..Self::default()
            };
        }
        self.states.truncate(self.final_len);
        let begin = from + self.final_cycles;
        if end > begin {
            self.states
                .extend(materialize(sources, self.scope.as_ref(), begin, end));
        }
        let closed = end.min(open).saturating_sub(from).max(self.final_cycles);
        self.final_cycles = closed;
        self.final_len = self
            .states
            .iter()
            .take_while(|state| state.point().0 < from + closed)
            .count();
        &self.states
    }

    pub fn states(&self) -> &[State] {
        &self.states
    }
}

/// The sampling points of cycles `begin..end` (see [`PathCursor`]).
fn materialize(
    sources: &PathSources,
    scope: Option<&PathScope>,
    begin: u64,
    end: u64,
) -> Vec<State> {
    let events: Vec<(&String, &Timeline)> = sources
        .events
        .iter()
        .filter(|(key, _)| scope.is_none_or(|scope| scope.events.contains(*key)))
        .filter_map(|(key, id)| Some((key, sources.timelines.get(*id)?)))
        .collect();
    let mut occurrences: Vec<Vec<(i128, &String)>> = vec![Vec::new(); (end - begin) as usize];
    for (key, timeline) in &events {
        for sample in timeline.range(begin, end) {
            let order = emission_order(sample);
            if scope.is_some_and(|scope| scope.after.is_some_and(|after| order <= after)) {
                continue;
            }
            occurrences[(sample.id.cycle - begin) as usize].push((order, *key));
        }
    }
    // Points follow emission order: a new one starts where an event
    // already in the current point occurs again.
    let mut cycles: Vec<Vec<State>> = (begin..end)
        .zip(occurrences)
        .map(|(cycle, mut occurred)| {
            occurred.sort();
            let mut points = Vec::new();
            let mut current = State::at(cycle, 0);
            for (order, key) in occurred {
                if current.holds(key) {
                    let next = State::at(cycle, current.point().1 + 1);
                    points.push(std::mem::replace(&mut current, next));
                }
                current.record(key);
                let before = scope
                    .and_then(|scope| scope.started?.1)
                    .is_some_and(|last| order <= last);
                current.set_stale(key, before);
            }
            points.push(current);
            points
        })
        .collect();
    for (context, id) in sources.contexts {
        if scope.is_some_and(|scope| scope.context != *context) {
            continue;
        }
        let Some(timeline) = sources.timelines.get(*id) else {
            continue;
        };
        for sample in timeline.range(begin, end) {
            let points = &mut cycles[(sample.id.cycle - begin) as usize];
            let Some((close, earlier)) = points.split_last_mut() else {
                continue;
            };
            for probe in &sample.probes {
                close.record_probe(*context, probe);
                for point in earlier.iter_mut() {
                    match probe.kind {
                        ProbeKind::Boolean(_) => {}
                        ProbeKind::Numeric(_) => point.record_probe(*context, probe),
                        ProbeKind::Edge(routine, value) => {
                            let none = value.map(|_| false);
                            let mut probe = probe.clone();
                            probe.kind = ProbeKind::Edge(routine, none);
                            point.record_probe(*context, &probe);
                        }
                    }
                }
            }
        }
    }
    let mut states = Vec::new();
    for mut points in cycles {
        share_cycle_view(&mut points);
        let count = points.len();
        for (index, mut point) in points.into_iter().enumerate() {
            if scope
                .and_then(|scope| scope.started)
                .map(|(cycle, _)| cycle)
                == Some(point.point().0)
            {
                point.set_starting();
            }
            point.set_more_in_cycle(index + 1 < count);
            states.push(point);
        }
    }
    states
}

/// The position of an occurrence among all occurrences of the run (its
/// within-timeline sequence for samples that carry none).
pub(crate) fn emission_order(sample: &Sample) -> i128 {
    sample
        .values
        .iter()
        .find_map(|(name, value)| match value {
            SampleValue::Int(order) if name == "occurrence" => Some(*order),
            _ => None,
        })
        .unwrap_or(i128::from(sample.id.sequence))
}

/// Give each point of a split cycle the view of the whole cycle.
fn share_cycle_view(points: &mut [State]) {
    let Some(close) = points.last().filter(|_| points.len() > 1) else {
        return;
    };
    let mut view = close.clone();
    let mut last_of_cycle = vec![BTreeSet::new(); points.len()];
    let mut seen = BTreeSet::new();
    for (index, point) in points.iter().enumerate().rev() {
        for (key, _) in point.occurrence_counts() {
            if seen.insert(key.to_owned()) {
                last_of_cycle[index].insert(key.to_owned());
                view.set_stale(key, point.is_stale(key));
            }
        }
    }
    for key in &seen {
        if !view.holds(key) {
            view.record(key);
        }
    }
    let view = std::rc::Rc::new(view);
    for (point, last) in points.iter_mut().zip(last_of_cycle) {
        point.set_cycle_view(view.clone(), last);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_cycle_samples_keep_distinct_identity() {
        let mut timeline = Timeline::new(TimelineId(0), TimelineKind::GlobalCycle);
        let first = timeline.append(7, vec![("a".into(), SampleValue::Int(1))]);
        let second = timeline.append(7, vec![("a".into(), SampleValue::Int(1))]);
        assert_ne!(first, second);
        assert_eq!(first.sequence, 0);
        assert_eq!(second.sequence, 1);
        assert_eq!(timeline.samples().len(), 2);
    }

    #[test]
    fn instance_event_timelines_are_independent() {
        let mut set = TimelineSet::new();
        let a = set.create(TimelineKind::InstanceEvent {
            instance: 1,
            event: OccurrenceId(10),
        });
        let b = set.create(TimelineKind::InstanceEvent {
            instance: 2,
            event: OccurrenceId(10),
        });
        let a_sample = set
            .append(a, 3, vec![("v".into(), SampleValue::Bool(true))])
            .expect("timeline a");
        let b_sample = set
            .append(b, 3, vec![("v".into(), SampleValue::Bool(false))])
            .expect("timeline b");
        assert_eq!(a_sample.sequence, 0);
        assert_eq!(b_sample.sequence, 0);
        assert_ne!(a_sample.timeline, b_sample.timeline);
        assert_eq!(
            set.get(a)
                .and_then(|timeline| timeline.get(a_sample))
                .map(|sample| sample.values.clone()),
            Some(vec![("v".to_owned(), SampleValue::Bool(true))])
        );
        assert!(
            set.get(a)
                .and_then(|timeline| timeline.get(b_sample))
                .is_none()
        );
    }

    #[test]
    fn monitor_cursor_consumes_each_sample_once() {
        let mut set = TimelineSet::new();
        let timeline = set.create(TimelineKind::EventClock(OccurrenceId(1)));
        let mut cursor = MonitorCursor::new(timeline);
        assert!(set.poll(&mut cursor).is_empty());
        let first = set
            .append(timeline, 1, vec![("x".into(), SampleValue::Int(10))])
            .expect("first sample");
        let second = set
            .append(timeline, 1, vec![("x".into(), SampleValue::Int(11))])
            .expect("second sample");
        let polled = set.poll(&mut cursor);
        assert_eq!(polled.len(), 2);
        assert_eq!(polled[0].id, first);
        assert_eq!(polled[1].id, second);
        assert_eq!(cursor.retained, vec![first, second]);
        assert!(set.poll(&mut cursor).is_empty());
    }

    fn probe(value: Option<bool>) -> Probe {
        Probe {
            event: None,
            expr: Expr::IntLiteral {
                text: "1".to_owned(),
                span: (
                    crate::lexer::Position {
                        byte: 0,
                        line: 1,
                        column: 1,
                    },
                    crate::lexer::Position {
                        byte: 0,
                        line: 1,
                        column: 1,
                    },
                ),
            },
            kind: ProbeKind::Boolean(value),
            clock: None,
        }
    }

    #[test]
    fn path_cursor_reads_each_timeline_independently() {
        let mut set = TimelineSet::new();
        let a = set.create(TimelineKind::EventClock(OccurrenceId(0)));
        let b = set.create(TimelineKind::EventClock(OccurrenceId(1)));
        let ctx = set.create(TimelineKind::ContextSamples(7));
        set.append(a, 1, Vec::new());
        set.append(a, 1, Vec::new());
        set.append(b, 2, Vec::new());
        set.upsert_probe(ctx, 1, probe(Some(false)));
        set.upsert_probe(ctx, 1, probe(Some(true)));
        let events = BTreeMap::from([("a".to_owned(), a), ("b".to_owned(), b)]);
        let contexts = BTreeMap::from([(7, ctx)]);
        let sources = PathSources {
            timelines: &set,
            events: &events,
            contexts: &contexts,
        };
        let mut cursor = PathCursor::default();
        let path = cursor.sync(&sources, 0, 3, 2);
        // Cycle 1 has one point per occurrence of `a`.
        let points: Vec<_> = path.iter().map(State::point).collect();
        assert_eq!(points, [(0, 0), (1, 0), (1, 1), (2, 0)]);
        assert_eq!(path[1].occurrence_count(&["a".to_owned()]), 1);
        assert_eq!(path[2].occurrence_count(&["a".to_owned()]), 1);
        assert_eq!(path[3].occurrence_count(&["b".to_owned()]), 1);
        let mut expected = State::default();
        expected.record("a");
        assert!(path[1].equivalent(&expected), "no sample before the close");
        expected.record_boolean(7, &probe(None).expr, Some(true));
        assert!(path[2].equivalent(&expected), "re-sampling replaces");
    }

    #[test]
    fn scoped_cursor_reads_only_its_operand_and_context_timelines() {
        let mut set = TimelineSet::new();
        let a = set.create(TimelineKind::EventClock(OccurrenceId(0)));
        let b = set.create(TimelineKind::EventClock(OccurrenceId(1)));
        let mine = set.create(TimelineKind::ContextSamples(7));
        let other = set.create(TimelineKind::ContextSamples(8));
        set.append(a, 0, Vec::new());
        set.append(b, 0, Vec::new());
        set.upsert_probe(mine, 0, probe(Some(true)));
        set.upsert_probe(other, 0, probe(Some(true)));
        let events = BTreeMap::from([("a".to_owned(), a), ("b".to_owned(), b)]);
        let contexts = BTreeMap::from([(7, mine), (8, other)]);
        let sources = PathSources {
            timelines: &set,
            events: &events,
            contexts: &contexts,
        };
        let mut cursor = PathCursor::scoped(PathScope {
            events: BTreeSet::from(["a".to_owned()]),
            context: 7,
            after: None,
            started: None,
        });
        let path = cursor.sync(&sources, 0, 1, 1);
        assert_eq!(path[0].occurrence_count(&["a".to_owned()]), 1);
        assert_eq!(path[0].occurrence_count(&["b".to_owned()]), 0);
        let mut expected = State::default();
        expected.record("a");
        expected.record_boolean(7, &probe(None).expr, Some(true));
        assert!(path[0].equivalent(&expected));
    }

    #[test]
    fn path_cursor_rereads_only_the_open_cycle() {
        let mut set = TimelineSet::new();
        let a = set.create(TimelineKind::EventClock(OccurrenceId(0)));
        let events = BTreeMap::from([("a".to_owned(), a)]);
        let contexts = BTreeMap::new();
        let mut cursor = PathCursor::default();
        set.append(a, 0, Vec::new());
        {
            let sources = PathSources {
                timelines: &set,
                events: &events,
                contexts: &contexts,
            };
            assert_eq!(cursor.sync(&sources, 0, 1, 0).len(), 1);
        }
        set.append(a, 0, Vec::new());
        set.append(a, 1, Vec::new());
        let sources = PathSources {
            timelines: &set,
            events: &events,
            contexts: &contexts,
        };
        let path = cursor.sync(&sources, 0, 2, 1);
        let points: Vec<_> = path.iter().map(State::point).collect();
        assert_eq!(points, [(0, 0), (0, 1), (1, 0)]);
        assert!(path.iter().all(|state| state.holds("a")));
    }
}
