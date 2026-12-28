//! The temporal-engine core (clause 12): sampling propagation
//! (12.1.4) and tight-satisfaction evaluation over finite paths
//! (12.1.1.2, 12.3) for the parsed [`TemporalExpr`] trees.
//!
//! This module is a pure core the interpreter drives: a path is an
//! explicit sequence of states (each state = the events that occurred in
//! that sampling period), expressions use recorded samples or caller
//! supplied callbacks, and nothing here touches simulation time or the
//! run loop — the `wait`/scheduler integration and the clause 11.4
//! rule monitoring ([`RuleMonitor`]) live in `interp.rs` and feed this
//! core.
//!
//! Coverage of the grammar:
//! - evaluated: event atoms, `cycle`, `true(exp)` (via the callbacks),
//!   sequences, `=>` yield, `and`/`or`/`not`/`fail`/`eventually`,
//!   fixed, true-match and first-match repeats, sampling and grouping,
//!   recorded `change/rise/fall(exp)` scalar edge results, and
//!   `detach(te)` (the operand's own attempts start with the enclosing
//!   attempt, see [`Attempt`]), `delay(exp)` (in virtual cycles) and the
//!   success points of `te exec { .. }` ([`exec_successes`]);
//! - not evaluated: edges without a supported recorded sample
//!   ([`EvalError::EdgeSample`]).
//!
//! Semantics are documented per function against their subclauses.

use crate::ast::{EdgeRoutine, RepeatKind, TemporalExpr};
use std::collections::{BTreeMap, BTreeSet};

/// One state of a path (12.1.1.9): which events occurred in this
/// sampling period, plus scoped proposition and numeric-bound samples.
/// Event identities are opaque string keys matching EventRef paths.
/// External callers may use dotted names; the interpreter binds physical
/// instance keys before feeding this pure core.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    occurred: BTreeMap<String, usize>,
    booleans: Vec<(u64, crate::ast::Expr, Option<bool>)>,
    numerics: Vec<(u64, crate::ast::Expr, Option<i128>)>,
    edges: Vec<(u64, EdgeRoutine, crate::ast::Expr, Option<bool>)>,
    /// Samples of operands under an explicit sampling event, by event key.
    clocked: Vec<(u64, crate::timeline::Probe)>,
    /// The sampling point `(cycle, sequence)` this state stands for.
    point: (u64, u32),
    /// A later sampling point of the same cycle follows this one.
    more_in_cycle: bool,
    /// Set on every point of a cycle that has several: the cycle as a
    /// whole, with every event of the cycle and the close's samples.
    view: Option<std::rc::Rc<State>>,
    /// In such a cycle, the events whose last occurrence is this point.
    last_of_cycle: std::collections::BTreeSet<String>,
    /// A point of the cycle a `wait` started in: its every-cycle
    /// occurrence is already past (TMP-13).
    starting: bool,
    /// Events whose occurrence at this point preceded that `wait`.
    stale: std::collections::BTreeSet<String>,
}

impl State {
    /// An empty state at sampling point `(cycle, sequence)`.
    pub fn at(cycle: u64, sequence: u32) -> Self {
        Self {
            point: (cycle, sequence),
            ..Self::default()
        }
    }

    pub fn point(&self) -> (u64, u32) {
        self.point
    }

    pub(crate) fn set_starting(&mut self) {
        self.starting = true;
    }

    pub(crate) fn set_stale(&mut self, key: &str, stale: bool) {
        if stale {
            self.stale.insert(key.to_owned());
        } else {
            self.stale.remove(key);
        }
    }

    pub(crate) fn is_stale(&self, key: &str) -> bool {
        self.stale.contains(key)
    }

    pub fn set_more_in_cycle(&mut self, more: bool) {
        self.more_in_cycle = more;
    }

    /// Attach the whole-cycle view and the events occurring here for
    /// the last time in the cycle.
    pub fn set_cycle_view(
        &mut self,
        view: std::rc::Rc<State>,
        last_of_cycle: std::collections::BTreeSet<String>,
    ) {
        self.view = Some(view);
        self.last_of_cycle = last_of_cycle;
    }

    /// The state whose expression samples an event clock reads here: the
    /// cycle's samples at the clock's last occurrence of the cycle, so
    /// each occurrence does not read them again.
    fn sample_point(&self, clock: &[String]) -> &State {
        match &self.view {
            Some(view) if self.last_of_cycle.contains(&clock.join(".")) => view,
            _ => self,
        }
    }

    pub fn new(occurred: &[&str]) -> Self {
        let mut state = Self::default();
        for event in occurred {
            state.record(event);
        }
        state
    }

    /// Whether the event key occurred at this point.
    pub fn holds(&self, key: &str) -> bool {
        self.occurred.contains_key(key)
    }

    pub fn occurs(&self, path: &[String]) -> bool {
        self.occurrence_count(path) != 0
    }

    /// Every recorded event key with its occurrence count, in key order.
    pub fn occurrence_counts(&self) -> impl Iterator<Item = (&str, usize)> {
        self.occurred
            .iter()
            .map(|(key, count)| (key.as_str(), *count))
    }

    /// Number of times this event fired in the sampling period.
    pub fn occurrence_count(&self, path: &[String]) -> usize {
        self.occurred.get(&path.join(".")).copied().unwrap_or(0)
    }

    /// Whether two states hold the same samples, ignoring record order.
    pub fn equivalent(&self, other: &State) -> bool {
        fn same<T: PartialEq>(a: &[T], b: &[T]) -> bool {
            a.len() == b.len() && a.iter().all(|item| b.contains(item))
        }
        self.occurred == other.occurred
            && same(&self.booleans, &other.booleans)
            && same(&self.numerics, &other.numerics)
            && same(&self.edges, &other.edges)
            && same(&self.clocked, &other.clocked)
    }

    /// Record one timeline expression sample in this state.
    pub fn record_probe(&mut self, context: u64, probe: &crate::timeline::Probe) {
        use crate::timeline::ProbeKind;
        if probe.event.is_some() {
            self.clocked.push((context, probe.clone()));
            return;
        }
        match probe.kind {
            ProbeKind::Boolean(value) => self.record_boolean(context, &probe.expr, value),
            ProbeKind::Numeric(value) => self.record_numeric(context, &probe.expr, value),
            ProbeKind::Edge(routine, value) => {
                self.record_edge(context, routine, &probe.expr, value);
            }
        }
    }

    /// Record one event occurrence in this state.
    pub fn record(&mut self, path: &str) {
        *self.occurred.entry(path.to_owned()).or_default() += 1;
    }

    /// Record a proposition at this sampling point, scoped to its rule
    /// or wait. Structural expression identity survives monitor cloning.
    pub fn record_boolean(&mut self, context: u64, expr: &crate::ast::Expr, value: Option<bool>) {
        if let Some(sample) = self
            .booleans
            .iter_mut()
            .find(|(id, key, _)| *id == context && key == expr)
        {
            sample.2 = value;
        } else {
            self.booleans.push((context, expr.clone(), value));
        }
    }

    pub fn record_numeric(&mut self, context: u64, expr: &crate::ast::Expr, value: Option<i128>) {
        if let Some(sample) = self
            .numerics
            .iter_mut()
            .find(|(id, key, _)| *id == context && key == expr)
        {
            sample.2 = value;
        } else {
            self.numerics.push((context, expr.clone(), value));
        }
    }

    /// Record an edge result computed from consecutive sampled values.
    pub fn record_edge(
        &mut self,
        context: u64,
        routine: EdgeRoutine,
        expr: &crate::ast::Expr,
        value: Option<bool>,
    ) {
        if let Some(sample) = self
            .edges
            .iter_mut()
            .find(|(id, kind, key, _)| *id == context && *kind == routine && key == expr)
        {
            sample.3 = value;
        } else {
            self.edges.push((context, routine, expr.clone(), value));
        }
    }
}

/// Defined scalar edge comparison (12.2.18). Boolean samples use 0/1;
/// integer rises/falls compare magnitude, rather than testing for 1/0.
/// With no previous sample, the current value establishes a baseline.
pub fn sampled_edge(routine: EdgeRoutine, previous: Option<i128>, current: i128) -> bool {
    edge_from_ordering(routine, previous.map(|previous| current.cmp(&previous)))
}

pub(crate) fn edge_from_ordering(
    routine: EdgeRoutine,
    ordering: Option<std::cmp::Ordering>,
) -> bool {
    use std::cmp::Ordering::{Greater, Less};
    match routine {
        EdgeRoutine::Change => matches!(ordering, Some(Less | Greater)),
        EdgeRoutine::Rise => ordering == Some(Greater),
        EdgeRoutine::Fall => ordering == Some(Less),
    }
}

/// `true(exp)` propositions: `Some(TRUE/FALSE)` when evaluated.
pub type BooleanEval<'a> = Box<dyn Fn(&crate::ast::Expr) -> Option<bool> + 'a>;
/// Numeric expressions (repeat bounds): `Some(value)` when evaluated.
pub type NumericEval<'a> = Box<dyn Fn(&crate::ast::Expr) -> Option<i128> + 'a>;

/// The expression-evaluation callbacks of one evaluation: `true(exp)`
/// propositions and numeric repeat bounds use either the context's
/// recorded samples or caller-supplied expression callbacks.
pub struct EvalCallbacks<'a> {
    /// A recorded rule/wait context. When set, missing history stays
    /// unevaluated instead of falling back to current expression values.
    /// None retains the callback-only API for caller-supplied paths.
    pub context: Option<u64>,
    /// `true(exp)` propositions: `Some(TRUE/FALSE)` when evaluated.
    pub boolean: BooleanEval<'a>,
    /// Numeric expressions (repeat bounds): `Some(value)` when
    /// evaluated.
    pub numeric: NumericEval<'a>,
}

/// Why a temporal expression could not be evaluated on a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvalError {
    /// `change/rise/fall(exp)` has no recorded result, or its sampled
    /// value/clock is outside the supported subset.
    EdgeSample(&'static str),
    /// A construct the evaluator does not handle (`delay`/`exec` never
    /// parse) or an expression the callbacks could not evaluate.
    Unsupported(&'static str),
}

/// Sampling propagation (12.1.4): return the sampled normal form
/// `S(t, q)` — every temporal atom under `t` carries the sampling event
/// `q` unless it carries its own. Per 12.2.6 the sampling event
/// "applies to all sub-expressions" and can be "overridden for a
/// sub-expression by attaching a different sampling event". The clause's
/// worked example `{@a; ~[..]*cycle; @b} @q` becomes
/// `{@a @q; ~[..]*cycle @q; @b @q} @q`: each direct sub-expression
/// carries the event attached to it as a unit, the braces themselves
/// keep `@q`, and the interior of a repeat is left alone (`cycle`
/// already denotes one cycle of the context event, 12.2.3).
pub fn sampled_normal_form(te: &TemporalExpr, sampling: &TemporalExpr) -> TemporalExpr {
    normal_form(te, sampling)
}

/// The sampled normal form of `te` whose own sampling event is `q`.
fn normal_form(te: &TemporalExpr, q: &TemporalExpr) -> TemporalExpr {
    let sampled = |inner: TemporalExpr| crate::ast::TemporalExpr::Sampled {
        te: Box::new(inner),
        event: Box::new(q.clone()),
    };
    let sub = |child: &TemporalExpr| sub_form(child, q);
    match te {
        // Temporal atoms (12.1.1.13): the sampling event attaches to
        // the atom.
        crate::ast::TemporalExpr::EventRef { .. }
        | crate::ast::TemporalExpr::IndexedEventRef { .. } => sampled(te.clone()),
        crate::ast::TemporalExpr::Cycle => sampled(te.clone()),
        crate::ast::TemporalExpr::True { expr } => {
            sampled(crate::ast::TemporalExpr::True { expr: expr.clone() })
        }
        crate::ast::TemporalExpr::EdgeSample { routine, expr } => {
            sampled(crate::ast::TemporalExpr::EdgeSample {
                routine: *routine,
                expr: expr.clone(),
            })
        }
        // The sequence keeps the sampling on the braces (12.1.4's
        // worked example) while each item carries it too (12.2.9: the
        // items are evaluated over the same sampling event's periods).
        crate::ast::TemporalExpr::Sequence { items } => {
            sampled(crate::ast::TemporalExpr::Sequence {
                items: items.iter().map(&sub).collect(),
            })
        }
        // The worked example shows the repeat sampled as a unit —
        // `~[..]*cycle @q` — with its interior untouched: `cycle`
        // already means one cycle of the context sampling event
        // (12.2.3).
        crate::ast::TemporalExpr::Repeat {
            kind,
            low,
            high,
            te: inner,
        } => sampled(crate::ast::TemporalExpr::Repeat {
            kind: *kind,
            low: low.clone(),
            high: high.clone(),
            te: Box::new((**inner).clone()),
        }),
        // The remaining compounds propagate into their operands (12.2.6:
        // the sampling event "applies to all sub-expressions"); 12.2.14
        // states the context event applies to both sides of a yield.
        crate::ast::TemporalExpr::Yield { lhs, rhs } => crate::ast::TemporalExpr::Yield {
            lhs: Box::new(sub(lhs)),
            rhs: Box::new(sub(rhs)),
        },
        crate::ast::TemporalExpr::And(a, b) => {
            crate::ast::TemporalExpr::And(Box::new(sub(a)), Box::new(sub(b)))
        }
        crate::ast::TemporalExpr::Or(a, b) => {
            crate::ast::TemporalExpr::Or(Box::new(sub(a)), Box::new(sub(b)))
        }
        crate::ast::TemporalExpr::Not(inner) => crate::ast::TemporalExpr::Not(Box::new(sub(inner))),
        crate::ast::TemporalExpr::Fail(inner) => {
            crate::ast::TemporalExpr::Fail(Box::new(sub(inner)))
        }
        crate::ast::TemporalExpr::Eventually(inner) => {
            crate::ast::TemporalExpr::Eventually(Box::new(sub(inner)))
        }
        // A detached operand inherits the context sampling event; only
        // its attempt start differs (see `holds_tight`).
        crate::ast::TemporalExpr::Detach(inner) => {
            crate::ast::TemporalExpr::Detach(Box::new(sub(inner)))
        }
        // An explicit sub-sampling overrides the context for everything
        // below it (12.2.6); the normal form is rebuilt under its own
        // event, whose wrapper is the result — no extra sampling layer.
        crate::ast::TemporalExpr::Sampled { te: inner, event } => normal_form(inner, event),
        crate::ast::TemporalExpr::Exec { te: inner, body } => crate::ast::TemporalExpr::Exec {
            te: Box::new(sub(inner)),
            body: body.clone(),
        },
        // Groups are transparent to sampling.
        crate::ast::TemporalExpr::Group(inner) => normal_form(inner, q),
    }
}

/// A direct sub-expression of a compound: one that carries its own
/// sampling event keeps it (12.2.6's override — the context does not
/// descend past it), any other carries the context event.
fn sub_form(child: &TemporalExpr, q: &TemporalExpr) -> TemporalExpr {
    match child {
        crate::ast::TemporalExpr::Sampled { .. } => child.clone(),
        _ => normal_form(child, q),
    }
}

/// Whether `te` succeeds at the last point of `path` (12.1.1.12): there
/// is a sub-path ending at that point over which the expression holds
/// tightly. Propositions (`true(exp)`) and numeric repeat bounds are
/// evaluated through the callbacks; `None` from a callback means the
/// expression could not be evaluated.
///
/// The path is a sequence of consecutive sampling states of the
/// expression's sampling event (in sampled normal form every atom
/// shares it, so evaluation walks the same event's points).
///
/// Each suffix is a separate attempt of `te`: a `detach` operand starts
/// with the suffix (see [`Attempt`]).
pub fn succeeds(
    te: &TemporalExpr,
    path: &[State],
    callbacks: &EvalCallbacks,
) -> Result<bool, EvalError> {
    let te = &attached(&push_clocks(te));
    // Success at the last point: some suffix holds tightly.
    for start in 0..path.len() {
        let suffix = &path[start..];
        if holds_tight(te, suffix, Attempt::fresh(suffix), callbacks)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// [`succeeds`] for a sub-expression inside an attempt that started
/// earlier: `path` begins at `attempt.at`, and every suffix keeps the
/// enclosing attempt's start.
fn succeeds_in(
    te: &TemporalExpr,
    path: &[State],
    attempt: Attempt,
    callbacks: &EvalCallbacks,
) -> Result<bool, EvalError> {
    for start in 0..path.len() {
        if holds_tight(te, &path[start..], attempt.shift(start), callbacks)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// One attempt of a top-level expression: `states` begins at the
/// sampling point where the attempt started, and the slice currently
/// being checked begins at `states[at]`. Only `detach` reads it: the
/// detached operand runs its own attempts from the enclosing attempt's
/// start up to the current point, independently of where the enclosing
/// sequence has got to. Every other operator just forwards it.
#[derive(Clone, Copy)]
struct Attempt<'s> {
    states: &'s [State],
    at: usize,
    /// Nothing of the attempt precedes the slice: a `delay` starting here
    /// elapses from the slice's first state, not from the one before it.
    head: bool,
    /// Inside a `delay`, which counts time units from the state the
    /// attempt starts in and not occurrences of `cycle`.
    timed: bool,
}

impl<'s> Attempt<'s> {
    fn fresh(states: &'s [State]) -> Self {
        Attempt {
            states,
            at: 0,
            head: true,
            timed: false,
        }
    }

    /// An attempt at a right side of `=>`, which follows the left side.
    fn following(states: &'s [State]) -> Self {
        Attempt {
            head: false,
            ..Attempt::fresh(states)
        }
    }

    fn shift(self, by: usize) -> Self {
        Attempt {
            states: self.states,
            at: self.at + by,
            head: self.head && by == 0,
            timed: self.timed,
        }
    }

    /// The attempt inside a repeat of `kind` over `n` periods.
    fn within(self, kind: RepeatKind, n: usize) -> Self {
        Attempt {
            timed: self.timed || (kind == RepeatKind::Delay && n > 0),
            ..self
        }
    }
}

/// Tight satisfaction (12.1.1.2) of `te` over the whole path: "a TE
/// holds tightly on a path iff the path exhibits the behavior described
/// by the TE" — every state of the path must be accounted for. This is
/// deliberately distinct from [`succeeds`] (12.1.1.12), which only asks
/// for a sub-path ending at the last point; 12.2's preamble illustrates
/// the difference with `cycle @q`, which holds tightly only on the
/// single-state path where `q` occurs.
pub fn holds_tightly(
    te: &TemporalExpr,
    path: &[State],
    callbacks: &EvalCallbacks,
) -> Result<bool, EvalError> {
    holds_tight(&push_clocks(te), path, Attempt::fresh(path), callbacks)
}

/// The event path of an explicit sampling event. `cycle` (and so every
/// every-cycle event the interpreter binds to it) is the context clock.
fn clock_path(event: &TemporalExpr) -> Option<&[String]> {
    match event {
        TemporalExpr::Group(inner) => clock_path(inner),
        TemporalExpr::EventRef { path } => Some(path),
        _ => None,
    }
}

/// Move every explicit sampling event down to the atoms it samples
/// (12.1.4, 12.2.6): an inner `@event` overrides the enclosing one. In
/// the result a `Sampled` node wraps only an atom.
pub fn push_clocks(te: &TemporalExpr) -> TemporalExpr {
    push_clock(te, None)
}

fn push_clock(te: &TemporalExpr, clock: Option<&TemporalExpr>) -> TemporalExpr {
    let push = |child: &TemporalExpr| Box::new(push_clock(child, clock));
    match te {
        TemporalExpr::EventRef { .. }
        | TemporalExpr::IndexedEventRef { .. }
        | TemporalExpr::Cycle
        | TemporalExpr::True { .. }
        | TemporalExpr::EdgeSample { .. } => match clock {
            Some(clock) => TemporalExpr::Sampled {
                te: Box::new(te.clone()),
                event: Box::new(clock.clone()),
            },
            None => te.clone(),
        },
        TemporalExpr::Sampled { te, event } => {
            push_clock(te, clock_path(event).is_some().then_some(&**event))
        }
        TemporalExpr::Sequence { items } => TemporalExpr::Sequence {
            items: items.iter().map(|item| push_clock(item, clock)).collect(),
        },
        TemporalExpr::Yield { lhs, rhs } => TemporalExpr::Yield {
            lhs: push(lhs),
            rhs: push(rhs),
        },
        TemporalExpr::And(a, b) => TemporalExpr::And(push(a), push(b)),
        TemporalExpr::Or(a, b) => TemporalExpr::Or(push(a), push(b)),
        TemporalExpr::Not(inner) => TemporalExpr::Not(push(inner)),
        TemporalExpr::Fail(inner) => TemporalExpr::Fail(push(inner)),
        TemporalExpr::Eventually(inner) => TemporalExpr::Eventually(push(inner)),
        TemporalExpr::Group(inner) => TemporalExpr::Group(push(inner)),
        // An atom detached onto the enclosing clock is the atom itself.
        TemporalExpr::Detach(inner) if clock.is_some() && is_atom(inner) => {
            push_clock(inner, clock)
        }
        TemporalExpr::Detach(inner) => TemporalExpr::Detach(push(inner)),
        TemporalExpr::Exec { te: inner, body } => TemporalExpr::Exec {
            te: push(inner),
            body: body.clone(),
        },
        // Time is not sampled: no sampling event applies to `delay`.
        TemporalExpr::Repeat {
            kind: RepeatKind::Delay,
            ..
        } => te.clone(),
        TemporalExpr::Repeat {
            kind,
            low,
            high,
            te: inner,
        } => TemporalExpr::Repeat {
            kind: *kind,
            low: low.clone(),
            high: high.clone(),
            te: push(inner),
        },
    }
}

/// An atom under an explicit event clock holds over one sampling period
/// of that clock: the slice ends at an occurrence of the clock and holds
/// no earlier one. An event atom succeeds there when the event occurred
/// anywhere in the period (12.2.5); `cycle` is the period itself; a
/// proposition or edge is read where the period ends.
fn holds_clocked(
    atom: &TemporalExpr,
    clock: &[String],
    states: &[State],
    attempt: Attempt,
    callbacks: &EvalCallbacks,
) -> Result<bool, EvalError> {
    let Some((close, earlier)) = states.split_last() else {
        return Ok(false);
    };
    if !close.occurs(clock) || earlier.iter().any(|state| state.occurs(clock)) {
        return Ok(false);
    }
    match atom {
        TemporalExpr::Group(inner) => holds_clocked(inner, clock, states, attempt, callbacks),
        TemporalExpr::EventRef { path } => Ok(states.iter().any(|state| state.occurs(path))),
        // `cycle` never closes on an occurrence that preceded the wait.
        TemporalExpr::Cycle => Ok(!close.is_stale(&clock.join("."))),
        TemporalExpr::True { .. } | TemporalExpr::EdgeSample { .. } => {
            let sample = close.sample_point(clock);
            let key = clock.join(".");
            let clocked = sample.clocked.iter().find(|(context, probe)| {
                Some(*context) == callbacks.context
                    && probe.event.as_deref() == Some(key.as_str())
                    && same_operand(atom, probe)
            });
            match clocked.map(|(_, probe)| &probe.kind) {
                Some(crate::timeline::ProbeKind::Boolean(value)) => Ok(*value == Some(true)),
                Some(crate::timeline::ProbeKind::Edge(routine, value)) => {
                    value.ok_or_else(|| EvalError::EdgeSample(edge_routine_name(*routine)))
                }
                // Caller-built paths record only unclocked samples.
                _ => holds_tight(atom, std::slice::from_ref(sample), attempt, callbacks),
            }
        }
        _ => Ok(false),
    }
}

/// Whether `probe` is the sample of the proposition or edge `atom`.
fn same_operand(atom: &TemporalExpr, probe: &crate::timeline::Probe) -> bool {
    use crate::timeline::ProbeKind;
    match (atom, &probe.kind) {
        (TemporalExpr::True { expr }, ProbeKind::Boolean(_)) => *expr == probe.expr,
        (TemporalExpr::EdgeSample { routine, expr }, ProbeKind::Edge(kind, _)) => {
            routine == kind && *expr == probe.expr
        }
        _ => false,
    }
}

/// Tight satisfaction (12.1.1.2) of `te` over the whole state slice,
/// which begins at `attempt.at` within its attempt.
fn holds_tight(
    te: &TemporalExpr,
    states: &[State],
    attempt: Attempt,
    callbacks: &EvalCallbacks,
) -> Result<bool, EvalError> {
    if states.is_empty() {
        return Ok(false);
    }
    match te {
        // An event atom holds on a single-state path where the event
        // occurs (success is simultaneous with the occurrence,
        // 12.2.5).
        crate::ast::TemporalExpr::EventRef { path } => {
            Ok(states.len() == 1 && states[0].occurs(path))
        }
        // Indexed receivers must be bound to physical events by the interpreter.
        crate::ast::TemporalExpr::IndexedEventRef { .. } => Ok(false),
        // One cycle of the sampling event (12.2.3): one whole cycle, after
        // whatever is left of the cycle the preceding match ended in
        // (TMP-03, see `PathCursor`). With one point per cycle this is a
        // single state.
        // A `wait` starts after its cycle's occurrence, so that cycle does
        // not count.
        crate::ast::TemporalExpr::Cycle => Ok(is_one_cycle(states)
            && (attempt.timed || !states.last().is_some_and(|close| close.starting))),
        // A proposition holds at the state where it is evaluated
        // (12.2.4).
        crate::ast::TemporalExpr::True { expr } => {
            if states.len() != 1 {
                return Ok(false);
            }
            let value = match callbacks.context {
                Some(context) => states[0]
                    .booleans
                    .iter()
                    .find(|(id, key, _)| *id == context && key == expr)
                    .and_then(|(_, _, value)| *value),
                None => (callbacks.boolean)(expr),
            };
            Ok(value == Some(true))
        }
        // The interpreter records the comparison at the sampling point,
        // so matching a suffix still sees its preceding sample's edge.
        crate::ast::TemporalExpr::EdgeSample { routine, expr } => {
            if states.len() != 1 {
                return Ok(false);
            }
            let sampled = callbacks.context.and_then(|context| {
                states[0]
                    .edges
                    .iter()
                    .find(|(id, kind, key, _)| *id == context && *kind == *routine && key == expr)
                    .and_then(|(_, _, _, value)| *value)
            });
            sampled.ok_or_else(|| EvalError::EdgeSample(edge_routine_name(*routine)))
        }
        // A sequence holds when its items hold over consecutive,
        // non-overlapping segments, each item starting in the sampling
        // period following the one where the previous succeeded
        // (12.2.9). A first-match repeat item (12.2.12) tries every
        // repetition count within its bounds.
        crate::ast::TemporalExpr::Sequence { items } => match items.as_slice() {
            // An empty sequence (a zero count, 12.2.10) succeeds at once.
            [] => Ok(true),
            // Braces around a lone repeat are grouping: it behaves as
            // the repeat outside a sequence does.
            [item] if matches!(ungrouped(item), TemporalExpr::Repeat { .. }) => {
                holds_tight(item, states, attempt, callbacks)
            }
            _ => seq_holds(items, states, attempt, callbacks),
        },
        // Both TEs succeed in the same sampling periods (12.2.7). At the
        // close of a cycle that a repeated event split into several
        // points, both read the cycle as a whole, so events of one cycle
        // stay simultaneous.
        crate::ast::TemporalExpr::And(a, b) => {
            let states = match states {
                [close] if !close.more_in_cycle => {
                    close.view.as_deref().map_or(states, std::slice::from_ref)
                }
                _ => states,
            };
            Ok(holds_tight(a, states, attempt, callbacks)?
                && holds_tight(b, states, attempt, callbacks)?)
        }
        // Either TE succeeds (12.2.8).
        crate::ast::TemporalExpr::Or(a, b) => Ok(holds_tight(a, states, attempt, callbacks)?
            || holds_tight(b, states, attempt, callbacks)?),
        // `not te` holds when the sub-expression does not hold tightly
        // on the slice (12.2.17).
        crate::ast::TemporalExpr::Not(inner) => {
            Ok(!unsampled(inner, states) && !holds_tight(inner, states, attempt, callbacks)?)
        }
        // `fail te` holds when every possibility to satisfy `te` is
        // exhausted on the slice (12.2.13).
        crate::ast::TemporalExpr::Fail(inner) => {
            Ok(!unsampled(inner, states) && !succeeds_in(inner, states, attempt, callbacks)?)
        }
        // `eventually te` holds when the sub-expression succeeds at any
        // point of the slice (12.2.15).
        crate::ast::TemporalExpr::Eventually(inner) => {
            succeeds_in(inner, states, attempt, callbacks)
        }
        // The yield (12.2.14): "succeeds without evaluating the second
        // expression if the first expression fails. If the first
        // expression succeeds, then the second expression needs to also
        // succeed in sequence." The lhs's successes within the slice
        // are its tight satisfactions on prefixes; each such success
        // obligates the rhs to succeed on the states after that prefix
        // (12.2.9: the following TE starts in the sampling period after
        // the preceding one succeeded). When the lhs cannot succeed
        // anywhere in the slice, the yield holds vacuously.
        crate::ast::TemporalExpr::Yield { lhs, rhs } => {
            // Every way the lhs holds tightly on a prefix of the slice
            // obligates the rhs to succeed on the states after that
            // prefix (12.2.9: the following TE starts in the sampling
            // period after the preceding one succeeded). A violated
            // obligation fails the yield; with no lhs success anywhere
            // in the slice there is no obligation and the yield holds
            // vacuously (12.2.14).
            for split in 1..=states.len() {
                if holds_tight(lhs, &states[..split], attempt, callbacks)?
                    && !succeeds_in(rhs, &states[split..], attempt.shift(split), callbacks)?
                {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        crate::ast::TemporalExpr::Repeat {
            kind,
            low,
            high,
            te: inner,
        } => match kind {
            // `[n]*te` — exactly n consecutive occurrences (12.2.10):
            // the unrolled sequence holds.
            RepeatKind::Fixed | RepeatKind::Delay => {
                let n = repeat_count(*kind, low.as_ref(), states.first(), attempt, callbacks)?;
                let unrolled = unroll(inner, n);
                holds_tight(&unrolled, states, attempt.within(*kind, n), callbacks)
            }
            // `~[l..h]*te` — a true-match repeat holds when the
            // sub-expression holds over k consecutive states for some
            // k in the bounds (12.2.11); `~[..]` is the unbounded-low
            // form, so the range starts at zero.
            RepeatKind::TrueMatch => {
                let low = match low.as_ref() {
                    Some(expr) => repeat_bound(Some(expr), states.first(), callbacks)?,
                    None => 0,
                };
                let high = match high {
                    Some(expr) => repeat_bound(Some(expr), states.first(), callbacks)?,
                    None => states.len(),
                };
                for k in low..=high.min(states.len()) {
                    let unrolled = unroll(inner, k);
                    if holds_tight(&unrolled, states, attempt, callbacks)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            // First-match repeats are normally sequence items (12.2.12)
            // and are handled by `seq_holds`. Outside a sequence, the
            // same expansion applies with no following item: some
            // prefix must hold between `low` and `high` consecutive
            // copies. A zero lower bound is trivially satisfied.
            RepeatKind::FirstMatch => {
                let low = match low.as_ref() {
                    Some(expr) => repeat_bound(Some(expr), states.first(), callbacks)?,
                    None => 0,
                };
                let high = match high {
                    Some(expr) => repeat_bound(Some(expr), states.first(), callbacks)?,
                    None => states.len(),
                };
                if low > high || low > states.len() {
                    return Ok(false);
                }
                if low == 0 {
                    return Ok(true);
                }
                let expanded = unroll(inner, low);
                succeeded_somewhere_in(&expanded, states, attempt, callbacks)
            }
        },
        crate::ast::TemporalExpr::Sampled { te: inner, event } => match clock_path(event) {
            Some(clock) if is_atom(inner) => {
                holds_clocked(inner, clock, states, attempt, callbacks)
            }
            Some(_) => holds_tight(&push_clocks(te), states, attempt, callbacks),
            None => holds_tight(inner, states, attempt, callbacks),
        },
        crate::ast::TemporalExpr::Group(inner) => holds_tight(inner, states, attempt, callbacks),
        // `detach(te)` behaves like an event atom whose occurrences are
        // the operand's successes: it holds on a single state where the
        // operand succeeds, with the operand's own attempts starting
        // anywhere from the enclosing attempt's start (not only after
        // the preceding sequence item). Each of those is a fresh
        // attempt of the operand, so a nested `detach` starts with it.
        crate::ast::TemporalExpr::Detach(inner) => {
            if states.len() != 1 {
                return Ok(false);
            }
            succeeds(inner, &attempt.states[..=attempt.at], callbacks)
        }
        crate::ast::TemporalExpr::Exec { te, .. } => holds_tight(te, states, attempt, callbacks),
    }
}

/// A `detach` that is the whole expression (or one of its `or`
/// alternatives) starts and succeeds with it, so it is its operand.
fn attached(te: &TemporalExpr) -> TemporalExpr {
    match te {
        TemporalExpr::Detach(inner) | TemporalExpr::Group(inner) => attached(inner),
        TemporalExpr::Or(a, b) => TemporalExpr::Or(Box::new(attached(a)), Box::new(attached(b))),
        TemporalExpr::Exec { te, body } => TemporalExpr::Exec {
            te: Box::new(attached(te)),
            body: body.clone(),
        },
        _ => te.clone(),
    }
}

/// Whether `te` contains a `delay`.
pub fn contains_delay(te: &TemporalExpr) -> bool {
    matches!(
        te,
        TemporalExpr::Repeat {
            kind: RepeatKind::Delay,
            ..
        }
    ) || te.children().into_iter().any(contains_delay)
}

/// The `exec` blocks of `te` whose operand succeeds at the last point of
/// `path`, innermost first, each with its position in `te`. An operand is
/// started where `te` would start it in an attempt that begins in a cycle
/// for which `may_start` holds: a sequence item after the preceding items,
/// the right side of `=>` after the left.
pub fn exec_successes(
    te: &TemporalExpr,
    path: &[State],
    may_start: &dyn Fn(u64) -> bool,
    callbacks: &EvalCallbacks,
) -> Result<Vec<(usize, Vec<crate::ast::Stmt>)>, EvalError> {
    let starts = (0..path.len())
        .filter(|&start| may_start(path[start].point.0))
        .collect();
    let mut walk = ExecWalk {
        path,
        callbacks,
        next: 0,
        found: Vec::new(),
    };
    walk.visit(&push_clocks(te), &starts, true)?;
    Ok(walk.found)
}

struct ExecWalk<'a, 'c> {
    path: &'a [State],
    callbacks: &'a EvalCallbacks<'c>,
    next: usize,
    found: Vec<(usize, Vec<crate::ast::Stmt>)>,
}

impl ExecWalk<'_, '_> {
    /// The positions where something can start after a match of `items`
    /// that began at one of `starts`.
    fn after(
        &self,
        items: &[TemporalExpr],
        starts: &BTreeSet<usize>,
    ) -> Result<BTreeSet<usize>, EvalError> {
        // Something follows the items, so a first-match repeat among them
        // is not cut short as a final one is.
        let items: Vec<_> = items.iter().map(any_count).collect();
        let mut after = BTreeSet::new();
        for &start in starts {
            let attempt = Attempt::fresh(&self.path[start..]);
            for next in start..self.path.len() {
                if seq_holds(&items, &self.path[start..next], attempt, self.callbacks)? {
                    after.insert(next);
                }
            }
        }
        Ok(after)
    }

    /// `head` is set while nothing of the attempt precedes `te`.
    fn visit(
        &mut self,
        te: &TemporalExpr,
        starts: &BTreeSet<usize>,
        head: bool,
    ) -> Result<(), EvalError> {
        if te.exec_bodies().is_empty() {
            return Ok(());
        }
        match te {
            TemporalExpr::Exec { te, body } => {
                let position = self.next;
                self.next += 1;
                self.visit(te, starts, head)?;
                for &start in starts {
                    let states = &self.path[start..];
                    let attempt = Attempt {
                        head,
                        ..Attempt::fresh(states)
                    };
                    if holds_tight(te, states, attempt, self.callbacks)? {
                        self.found.push((position, body.clone()));
                        break;
                    }
                }
            }
            TemporalExpr::Sequence { items } => {
                for (index, item) in items.iter().enumerate() {
                    let here = if index == 0 {
                        starts.clone()
                    } else {
                        self.after(&items[..index], starts)?
                    };
                    self.visit(item, &here, head && index == 0)?;
                }
            }
            TemporalExpr::Yield { lhs, rhs } => {
                self.visit(lhs, starts, head)?;
                let after = self.after(std::slice::from_ref(&**lhs), starts)?;
                let first = after.first().copied().unwrap_or(self.path.len());
                self.visit(rhs, &(first..self.path.len()).collect(), false)?;
            }
            TemporalExpr::Repeat { te, .. } => {
                let mut here = starts.clone();
                loop {
                    let more = self.after(std::slice::from_ref(&**te), &here)?;
                    let size = here.len();
                    here.extend(more);
                    if here.len() == size {
                        break;
                    }
                }
                self.visit(te, &here, head)?;
            }
            _ => {
                for child in te.children() {
                    self.visit(child, starts, head)?;
                }
            }
        }
        Ok(())
    }
}

/// `te` with its first-match repeats allowed every count in their bounds.
fn any_count(te: &TemporalExpr) -> TemporalExpr {
    match te {
        TemporalExpr::Group(inner) | TemporalExpr::Exec { te: inner, .. } => any_count(inner),
        TemporalExpr::Sequence { items } => TemporalExpr::Sequence {
            items: items.iter().map(any_count).collect(),
        },
        TemporalExpr::Repeat {
            kind: RepeatKind::FirstMatch,
            low,
            high,
            te,
        } => TemporalExpr::Repeat {
            kind: RepeatKind::TrueMatch,
            low: low.clone(),
            high: high.clone(),
            te: te.clone(),
        },
        _ => te.clone(),
    }
}

/// Whether `states` is an optional tail of one cycle (no first point)
/// followed by all the points of the next one.
fn is_one_cycle(states: &[State]) -> bool {
    let Some(first) = states.iter().rposition(|state| state.point.1 == 0) else {
        return false;
    };
    let (tail, whole) = states.split_at(first);
    tail.iter().all(|state| state.point.1 > 0)
        && whole.split_last().is_some_and(|(last, rest)| {
            !last.more_in_cycle && rest.iter().all(|state| state.more_in_cycle)
        })
}

/// Whether `te` is a proposition or edge asked at a point that has no
/// expression sample (not the cycle close), so its negation must not hold.
fn unsampled(te: &TemporalExpr, states: &[State]) -> bool {
    match te {
        crate::ast::TemporalExpr::True { .. } | crate::ast::TemporalExpr::EdgeSample { .. } => {
            states.len() == 1 && states[0].more_in_cycle
        }
        crate::ast::TemporalExpr::Sampled { te, event } => match clock_path(event) {
            // Nothing is decided between two occurrences of the clock.
            Some(clock) => states.last().is_some_and(|close| {
                !close.occurs(clock)
                    || (is_cycle(te) && close.is_stale(&clock.join(".")))
                    || (is_sample(te) && close.sample_point(clock).more_in_cycle)
            }),
            None => unsampled(te, states),
        },
        crate::ast::TemporalExpr::Group(te) | crate::ast::TemporalExpr::Exec { te, .. } => {
            unsampled(te, states)
        }
        // Nor is `not cycle` decided on an occurrence that is already past.
        crate::ast::TemporalExpr::Cycle => states.last().is_some_and(|close| close.starting),
        _ => states.last().is_some_and(|close| off_clock(te, close)),
    }
}

/// Whether every atom of the composite `te` has an explicit or default
/// clock and none of those clocks occurs at `close`, so nothing about
/// `te` is decided there.
fn off_clock(te: &TemporalExpr, close: &State) -> bool {
    match te {
        TemporalExpr::Sampled { event, .. } => {
            clock_path(event).is_some_and(|clock| !close.occurs(clock))
        }
        TemporalExpr::Sequence { items } => {
            !items.is_empty() && items.iter().all(|item| off_clock(item, close))
        }
        TemporalExpr::And(a, b) | TemporalExpr::Or(a, b) => {
            off_clock(a, close) && off_clock(b, close)
        }
        TemporalExpr::Group(te)
        | TemporalExpr::Repeat { te, .. }
        | TemporalExpr::Exec { te, .. } => off_clock(te, close),
        _ => false,
    }
}

fn is_atom(te: &TemporalExpr) -> bool {
    match te {
        TemporalExpr::Group(inner) | TemporalExpr::Exec { te: inner, .. } => is_atom(inner),
        TemporalExpr::EventRef { .. } | TemporalExpr::IndexedEventRef { .. } => true,
        TemporalExpr::Cycle => true,
        _ => is_sample(te),
    }
}

fn is_cycle(te: &TemporalExpr) -> bool {
    match te {
        TemporalExpr::Group(inner) | TemporalExpr::Exec { te: inner, .. } => is_cycle(inner),
        _ => matches!(te, TemporalExpr::Cycle),
    }
}

fn is_sample(te: &TemporalExpr) -> bool {
    match te {
        TemporalExpr::Group(inner) | TemporalExpr::Exec { te: inner, .. } => is_sample(inner),
        TemporalExpr::True { .. } | TemporalExpr::EdgeSample { .. } => true,
        _ => false,
    }
}

/// Sequence matching with strict splits. A sequence holds tightly only
/// when its last item ends at the last state (12.1.1.2), so no state may
/// be left over. Nested sequences and repeats are spliced into the item
/// list, which lets a zero-count repeat take no state at all.
fn seq_holds(
    items: &[TemporalExpr],
    states: &[State],
    attempt: Attempt,
    callbacks: &EvalCallbacks,
) -> Result<bool, EvalError> {
    let Some((first, rest)) = items.split_first() else {
        return Ok(states.is_empty());
    };
    let splice = |head: &[TemporalExpr], copies: usize| {
        let mut spliced = Vec::with_capacity(head.len() * copies + rest.len());
        for _ in 0..copies {
            spliced.extend_from_slice(head);
        }
        spliced.extend_from_slice(rest);
        spliced
    };
    match ungrouped(first) {
        TemporalExpr::Sequence { items } => {
            return seq_holds(&splice(items, 1), states, attempt, callbacks);
        }
        // A repeat item tries every count within its bounds: 12.2.12's
        // equivalence `{[..]*TE1; @ev_a}` is `{@ev_a} or
        // {[1]*TE1; @ev_a} or ...`, so an omitted lower bound starts at
        // zero, and 12.2.10's zero count consumes nothing.
        TemporalExpr::Repeat {
            kind,
            low,
            high,
            te: inner,
        } => {
            // Bounds are sampled where the item starts; an item after the
            // last state reads the path's last sample.
            let sample = states.first().or(attempt.states.last());
            let bound = |expr: Option<&crate::ast::Expr>| repeat_bound(expr, sample, callbacks);
            if matches!(kind, RepeatKind::Fixed | RepeatKind::Delay) {
                let n = repeat_count(*kind, low.as_ref(), sample, attempt, callbacks)?;
                let spliced = splice(std::slice::from_ref(&**inner), n);
                return seq_holds(&spliced, states, attempt.within(*kind, n), callbacks);
            }
            let (low, high) = {
                let low = match low.as_ref() {
                    Some(expr) => bound(Some(expr))?,
                    None => 0,
                };
                let high = match high {
                    Some(expr) => bound(Some(expr))?,
                    None => states.len(),
                };
                // With no item after it, the first match of a
                // first-match repeat is its lowest count.
                if *kind == RepeatKind::FirstMatch && rest.is_empty() {
                    (low, high.min(low))
                } else {
                    (low, high)
                }
            };
            // One copy more than there are states is enough: a longer
            // run needs copies that take no state, and those add nothing.
            let most = states.len() + 1;
            for k in low.min(most)..=high.min(most) {
                let spliced = splice(std::slice::from_ref(&**inner), k);
                if seq_holds(&spliced, states, attempt, callbacks)? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        _ => {}
    }
    // The first item holds on some prefix; the rest must hold on the
    // strictly following states.
    for split in 1..=states.len() {
        if holds_tight(first, &states[..split], attempt, callbacks)?
            && seq_holds(rest, &states[split..], attempt.shift(split), callbacks)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `te` without the grouping (and context-clock) wrappers around a
/// sequence or repeat.
fn ungrouped(te: &TemporalExpr) -> &TemporalExpr {
    match te {
        TemporalExpr::Group(inner) | TemporalExpr::Exec { te: inner, .. } => ungrouped(inner),
        TemporalExpr::Sampled { te: inner, event } if clock_path(event).is_none() => {
            ungrouped(inner)
        }
        _ => te,
    }
}

/// `te` repeated `n` times as a sequence (an empty repetition holds
/// trivially, per 12.2.10's "evaluates to zero — the TE succeeds
/// immediately").
fn unroll(te: &TemporalExpr, n: usize) -> TemporalExpr {
    if n == 0 {
        return crate::ast::TemporalExpr::Sequence { items: Vec::new() };
    }
    crate::ast::TemporalExpr::Sequence {
        items: std::iter::repeat_n(te.clone(), n).collect(),
    }
}

/// The sampling periods of a fixed repeat or a `delay(n)`. A delay at the
/// head of an attempt ends `n` time units after the state it starts in, so
/// it covers that state too.
fn repeat_count(
    kind: RepeatKind,
    expr: Option<&crate::ast::Expr>,
    state: Option<&State>,
    attempt: Attempt,
    callbacks: &EvalCallbacks,
) -> Result<usize, EvalError> {
    let count = repeat_bound(expr, state, callbacks);
    if kind != RepeatKind::Delay {
        return count;
    }
    match count {
        Ok(units) => Ok(units.saturating_add(usize::from(attempt.head && units > 0))),
        Err(_) => Err(EvalError::Unsupported(
            "a delay must be a non-negative number of time units",
        )),
    }
}

/// Evaluate a repeat bound; bounds are ordinary numeric expressions.
fn repeat_bound(
    expr: Option<&crate::ast::Expr>,
    state: Option<&State>,
    callbacks: &EvalCallbacks,
) -> Result<usize, EvalError> {
    match expr {
        Some(expr) => match match callbacks.context {
            Some(context) => state.and_then(|state| {
                state
                    .numerics
                    .iter()
                    .find(|(id, key, _)| *id == context && key == expr)
                    .and_then(|(_, _, value)| *value)
            }),
            None => (callbacks.numeric)(expr),
        } {
            Some(value) if value >= 0 => Ok(value as usize),
            Some(_) => Err(EvalError::Unsupported("repeat bounds must not be negative")),
            None => Err(EvalError::Unsupported(
                "repeat bounds must evaluate to numeric values",
            )),
        },
        None => Err(EvalError::Unsupported(
            "a repeat bound is required for evaluation",
        )),
    }
}

fn edge_routine_name(routine: EdgeRoutine) -> &'static str {
    match routine {
        EdgeRoutine::Change => "change",
        EdgeRoutine::Rise => "rise",
        EdgeRoutine::Fall => "fall",
    }
}

/// Whether `te` succeeded at any point of `states`: some sub-path
/// (12.3.3's legal starts — the path start, or just after any sampling
/// point; the run loop's single timeline samples every cycle) over
/// which the TE holds tightly (12.3.2 at any end point). This is the
/// wait- and rule-side notion of "happened at some time", as opposed
/// to [`succeeds`]'s success at the last point only.
pub fn succeeded_somewhere(
    te: &TemporalExpr,
    states: &[State],
    callbacks: &EvalCallbacks,
) -> Result<bool, EvalError> {
    let te = &push_clocks(te);
    for end in 1..=states.len() {
        for start in 0..end {
            let window = &states[start..end];
            if holds_tight(te, window, Attempt::fresh(window), callbacks)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// [`succeeded_somewhere`] for a sub-expression inside an attempt that
/// started earlier: `states` begins at `attempt.at`.
fn succeeded_somewhere_in(
    te: &TemporalExpr,
    states: &[State],
    attempt: Attempt,
    callbacks: &EvalCallbacks,
) -> Result<bool, EvalError> {
    for end in 1..=states.len() {
        for start in 0..end {
            if holds_tight(te, &states[start..end], attempt.shift(start), callbacks)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether an `expect`/`assume` rule (11.4) failed over a finished run
/// log — 12.3.3: the rule fails where `fail te` succeeds, i.e. where
/// all possibilities to satisfy the TE are exhausted. The per-shape
/// readings, over the whole log:
///
/// - a yield (the common `@a => eventually @b` shape) fails when the
///   lhs succeeded somewhere (12.3.3 legal starts) and the rhs never
///   succeeded after that (12.2.14: "needs to also succeed in
///   sequence");
/// - `eventually te` fails when the sub-expression never succeeded
///   (all possibilities exhausted at quit, 12.2.15);
/// - `not te` / `fail te` fail when the sub-expression did hold —
///   `not @a` as a rule is the invariant "a never occurs";
/// - every other top-level shape is success-required: it fails when it
///   never succeeded anywhere.
///
/// Approximations (documented, per the run loop's model): one global
/// timeline of per-cycle states (the sampling event's occurrences are
/// every cycle boundary). Propositions/bounds use recorded values when
/// a context is selected, or caller-supplied callbacks otherwise.
/// Unsupported or missing edge samples propagate [`EvalError::EdgeSample`].
pub fn rule_failed(
    te: &TemporalExpr,
    log: &[State],
    callbacks: &EvalCallbacks,
) -> Result<bool, EvalError> {
    if log.is_empty() {
        return Ok(false);
    }
    match &attached(&push_clocks(te)) {
        // An obligation pair: violated when some lhs success left no
        // rhs success after it. Enumerate the lhs's tight satisfactions
        // over legal starts and check each one's rhs window.
        crate::ast::TemporalExpr::Yield { lhs, rhs } => {
            for end in 1..=log.len() {
                for start in 0..end {
                    let lhs = &attached(lhs);
                    // The rhs continues the lhs's attempt, so a
                    // `detach` in the rhs starts with the lhs match.
                    let attempt = Attempt::fresh(&log[start..]);
                    if holds_tight(lhs, &log[start..end], attempt, callbacks)?
                        && !succeeded_somewhere_in(
                            rhs,
                            &log[end..],
                            attempt.shift(end - start),
                            callbacks,
                        )?
                    {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        }
        // The expected event never became possible-and-actual: failed
        // at quit.
        crate::ast::TemporalExpr::Eventually(inner) => {
            Ok(!succeeded_somewhere(inner, log, callbacks)?)
        }
        // `not te` / `fail te` rules are invariants: they fail when the
        // inner behavior did happen (12.2.17 vs 12.2.13, read over the
        // whole window).
        crate::ast::TemporalExpr::Not(inner) | crate::ast::TemporalExpr::Fail(inner) => {
            succeeded_somewhere(inner, log, callbacks)
        }
        // Success-required shapes: the rule must have succeeded at
        // least once before quit.
        other => Ok(!succeeded_somewhere(other, log, callbacks)?),
    }
}

/// The streaming monitor of one `expect`/`assume` rule: it consumes the
/// run log incrementally — each [`RuleMonitor::observe`] call matches
/// only what the newly arrived states can start or complete — and
/// carries the rule's per-run bookkeeping. The per-shape verdicts
/// mirror [`rule_failed`] exactly (the equivalence is pinned by a
/// property test), with the state held instead of recomputed:
///
/// - an invariant rule (`not te` / `fail te`) is violated the moment a
///   tight match of the forbidden behavior arrives — this is the live
///   fire the run loop reports at the cycle the failure became certain;
/// - a yield rule tracks one pending obligation per lhs tight match,
///   and closes it when a rhs tight match starts at or after the
///   obligation's window; at the end of the run any still-pending
///   obligation is the failure (12.2.14/12.3.3: the obligation's
///   possibilities are exhausted only when the run ends — the earliest
///   sound closure point);
/// - every other shape succeeds if it succeeded anywhere; the failure
///   is the absence at the end of the run.
pub enum RuleMonitor {
    Invariant {
        te: TemporalExpr,
        violated: bool,
        consumed: usize,
    },
    Yield {
        lhs: Box<TemporalExpr>,
        rhs: Box<TemporalExpr>,
        /// Each still-pending obligation as `(origin, window)`: the
        /// start of its lhs match (the attempt start a `detach` in the
        /// rhs uses) and the window-start index, one past the last
        /// state of the lhs match, matching the engine's `rhs
        /// succeeded somewhere in log[end..]` reading.
        obligations: Vec<(usize, usize)>,
        consumed: usize,
    },
    SucceedRequired {
        te: TemporalExpr,
        succeeded: bool,
        consumed: usize,
    },
}

impl RuleMonitor {
    /// The monitor for one rule's temporal expression, dispatching on
    /// the shape exactly like [`rule_failed`]'s per-shape arms.
    pub fn new(te: &TemporalExpr) -> Self {
        match &attached(&push_clocks(te)) {
            crate::ast::TemporalExpr::Not(inner) | crate::ast::TemporalExpr::Fail(inner) => {
                RuleMonitor::Invariant {
                    te: attached(inner),
                    violated: false,
                    consumed: 0,
                }
            }
            crate::ast::TemporalExpr::Yield { lhs, rhs } => RuleMonitor::Yield {
                lhs: Box::new(attached(lhs)),
                rhs: Box::new((**rhs).clone()),
                obligations: Vec::new(),
                consumed: 0,
            },
            crate::ast::TemporalExpr::Eventually(inner) => RuleMonitor::SucceedRequired {
                te: attached(inner),
                succeeded: false,
                consumed: 0,
            },
            other => RuleMonitor::SucceedRequired {
                te: other.clone(),
                succeeded: false,
                consumed: 0,
            },
        }
    }

    /// Consume every state of `log` the monitor has not seen yet,
    /// matching only suffixes that end at a newly arrived state. Returns
    /// whether the rule's failure has become certain now (an invariant
    /// whose forbidden behavior occurred, or a yield violation detected
    /// mid-run — which cannot happen for unbounded windows, but the
    /// verdict is computed the same way). Propositions and bounds
    /// use the context's recorded samples when available; callback-only
    /// callers supply their own evaluation policy.
    pub fn observe(&mut self, log: &[State], callbacks: &EvalCallbacks) -> Result<bool, EvalError> {
        self.observe_attempts(log, callbacks, &|_| true)
    }

    /// [`RuleMonitor::observe`] for a monitor that does not start new
    /// attempts in every cycle: an attempt (a match of the whole rule, or
    /// of the left side of `=>`) is started only in a cycle for which
    /// `may_start` holds. Attempts already started run to their end, so a
    /// rebound rule keeps the old binding for the old attempts (TMP-04).
    pub fn observe_attempts(
        &mut self,
        log: &[State],
        callbacks: &EvalCallbacks,
        may_start: &dyn Fn(u64) -> bool,
    ) -> Result<bool, EvalError> {
        let from = self.consumed_index();
        let detached_rhs = match self {
            RuleMonitor::Yield { rhs, .. } => contains_detach(rhs),
            _ => false,
        };
        for index in from..log.len() {
            // A tight match ending at `index`: every start position.
            let match_ends_here = |te: &TemporalExpr| -> Result<bool, EvalError> {
                for start in 0..=index {
                    if !may_start(log[start].point().0) {
                        continue;
                    }
                    let window = &log[start..=index];
                    if holds_tight(te, window, Attempt::fresh(window), callbacks)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            };
            match self {
                RuleMonitor::Invariant { te, violated, .. } => {
                    if match_ends_here(te)? {
                        *violated = true;
                    }
                }
                RuleMonitor::Yield {
                    lhs,
                    rhs,
                    obligations,
                    ..
                } => {
                    let mut rhs_starts: Vec<usize> = Vec::new();
                    let mut lhs_starts: Vec<usize> = Vec::new();
                    for start in 0..=index {
                        let window = &log[start..=index];
                        if !detached_rhs
                            && holds_tight(rhs, window, Attempt::following(window), callbacks)?
                        {
                            rhs_starts.push(start);
                        }
                        if may_start(log[start].point().0)
                            && holds_tight(lhs, window, Attempt::fresh(window), callbacks)?
                        {
                            lhs_starts.push(start);
                        }
                    }
                    if detached_rhs {
                        // A `detach` in the rhs depends on where the
                        // obligation's lhs match started, so each
                        // obligation checks its own rhs attempts.
                        let mut pending = Vec::with_capacity(obligations.len());
                        for &(origin, window_start) in obligations.iter() {
                            let attempt = Attempt::fresh(&log[origin..=index]);
                            let mut closed = false;
                            for start in window_start..=index {
                                if holds_tight(
                                    rhs,
                                    &log[start..=index],
                                    attempt.shift(start - origin),
                                    callbacks,
                                )? {
                                    closed = true;
                                    break;
                                }
                            }
                            if !closed {
                                pending.push((origin, window_start));
                            }
                        }
                        *obligations = pending;
                    } else if !rhs_starts.is_empty() {
                        // A rhs match starting at `start` closes every
                        // obligation whose window started at or before
                        // it — the engine's `succeeded somewhere in
                        // log[end..]` reading (the window slice begins
                        // at the lhs match's last state).
                        obligations.retain(|(_, window_start)| {
                            !rhs_starts
                                .iter()
                                .any(|match_start| window_start <= match_start)
                        });
                    }
                    // An lhs match ending here opens one obligation
                    // whose window starts at the next state — the
                    // engine's `log[end..]` slice begins strictly after
                    // the match's last state.
                    for start in lhs_starts {
                        obligations.push((start, index + 1));
                    }
                }
                RuleMonitor::SucceedRequired { te, succeeded, .. } => {
                    if match_ends_here(te)? {
                        *succeeded = true;
                    }
                }
            }
        }
        self.set_consumed(log.len());
        match self {
            RuleMonitor::Invariant { violated, .. } => Ok(*violated),
            RuleMonitor::Yield { .. } => Ok(false),
            RuleMonitor::SucceedRequired { .. } => Ok(false),
        }
    }

    /// For a success-required rule, whether it has succeeded; `None` for
    /// the other shapes.
    pub fn succeeded(&self) -> Option<bool> {
        match self {
            RuleMonitor::SucceedRequired { succeeded, .. } => Some(*succeeded),
            _ => None,
        }
    }

    /// The end-of-run verdict: the obligation shapes' windows exhaust
    /// only now (12.3.3) — a pending unclosed obligation or an expected
    /// success that never happened. Equivalent to [`rule_failed`] over
    /// the same full log (the property test pins it).
    pub fn failed_at_end(&self) -> bool {
        match self {
            RuleMonitor::Invariant { violated, .. } => *violated,
            RuleMonitor::Yield { obligations, .. } => !obligations.is_empty(),
            RuleMonitor::SucceedRequired { succeeded, .. } => !succeeded,
        }
    }

    fn consumed_index(&self) -> usize {
        match self {
            RuleMonitor::Invariant { consumed, .. }
            | RuleMonitor::Yield { consumed, .. }
            | RuleMonitor::SucceedRequired { consumed, .. } => *consumed,
        }
    }

    fn set_consumed(&mut self, value: usize) {
        match self {
            RuleMonitor::Invariant { consumed, .. }
            | RuleMonitor::Yield { consumed, .. }
            | RuleMonitor::SucceedRequired { consumed, .. } => *consumed = value,
        }
    }
}

/// Every event key a temporal expression reads: event atoms and
/// sampling events anywhere in the tree (indexed receivers are bound to
/// physical events before this is called). These are the event
/// timelines a monitor of `te` must read.
pub fn collect_event_keys(te: &TemporalExpr, keys: &mut std::collections::BTreeSet<String>) {
    match te {
        TemporalExpr::EventRef { path } => {
            keys.insert(path.join("."));
        }
        TemporalExpr::Sequence { items } => {
            for item in items {
                collect_event_keys(item, keys);
            }
        }
        TemporalExpr::Yield { lhs, rhs }
        | TemporalExpr::And(lhs, rhs)
        | TemporalExpr::Or(lhs, rhs)
        | TemporalExpr::Sampled {
            te: lhs,
            event: rhs,
        } => {
            collect_event_keys(lhs, keys);
            collect_event_keys(rhs, keys);
        }
        TemporalExpr::Not(inner)
        | TemporalExpr::Fail(inner)
        | TemporalExpr::Eventually(inner)
        | TemporalExpr::Group(inner)
        | TemporalExpr::Detach(inner)
        | TemporalExpr::Repeat { te: inner, .. }
        | TemporalExpr::Exec { te: inner, .. } => collect_event_keys(inner, keys),
        TemporalExpr::IndexedEventRef { .. }
        | TemporalExpr::Cycle
        | TemporalExpr::True { .. }
        | TemporalExpr::EdgeSample { .. } => {}
    }
}

/// Whether `te` contains a `detach` operand anywhere.
fn contains_detach(te: &TemporalExpr) -> bool {
    match te {
        TemporalExpr::Detach(_) => true,
        TemporalExpr::Sequence { items } => items.iter().any(contains_detach),
        TemporalExpr::Yield { lhs, rhs }
        | TemporalExpr::And(lhs, rhs)
        | TemporalExpr::Or(lhs, rhs)
        | TemporalExpr::Sampled {
            te: lhs,
            event: rhs,
        } => contains_detach(lhs) || contains_detach(rhs),
        TemporalExpr::Not(inner)
        | TemporalExpr::Fail(inner)
        | TemporalExpr::Eventually(inner)
        | TemporalExpr::Group(inner)
        | TemporalExpr::Repeat { te: inner, .. }
        | TemporalExpr::Exec { te: inner, .. } => contains_detach(inner),
        TemporalExpr::EventRef { .. }
        | TemporalExpr::IndexedEventRef { .. }
        | TemporalExpr::Cycle
        | TemporalExpr::True { .. }
        | TemporalExpr::EdgeSample { .. } => false,
    }
}

/// The `true(exp)` propositions under an explicit sampling event, with the
/// event's key. `te` is in the pushed form ([`push_clocks`]).
pub fn collect_clocked_propositions<'te>(
    te: &'te TemporalExpr,
    out: &mut Vec<(String, &'te crate::ast::Expr)>,
) {
    match te {
        TemporalExpr::Sampled { te: inner, event } => {
            out.extend(match (&**inner, clock_path(event)) {
                (TemporalExpr::True { expr }, Some(path)) => Some((path.join("."), expr)),
                _ => None,
            });
        }
        _ => {
            for child in te.children() {
                collect_clocked_propositions(child, out);
            }
        }
    }
}

/// Collect the proposition (`true(exp)`) and numeric repeat-bound
/// expressions appearing in `te`, in evaluation order — the caller
/// evaluates them once (the values the callbacks will supply for every
/// state) and builds a callback set over the results.
pub fn collect_exprs<'te>(
    te: &'te TemporalExpr,
    propositions: &mut Vec<&'te crate::ast::Expr>,
    bounds: &mut Vec<&'te crate::ast::Expr>,
) {
    match te {
        crate::ast::TemporalExpr::True { expr } => propositions.push(expr),
        // Read at their sampling event, see `collect_clocked_propositions`.
        crate::ast::TemporalExpr::Sampled { te: inner, event }
            if clock_path(event).is_some()
                && matches!(**inner, crate::ast::TemporalExpr::True { .. }) => {}
        crate::ast::TemporalExpr::Repeat {
            low,
            high,
            te: inner,
            ..
        } => {
            if let Some(expr) = low {
                bounds.push(expr);
            }
            if let Some(expr) = high {
                bounds.push(expr);
            }
            collect_exprs(inner, propositions, bounds);
        }
        crate::ast::TemporalExpr::Sequence { items } => {
            for item in items {
                collect_exprs(item, propositions, bounds);
            }
        }
        crate::ast::TemporalExpr::Yield { lhs, rhs }
        | crate::ast::TemporalExpr::And(lhs, rhs)
        | crate::ast::TemporalExpr::Or(lhs, rhs) => {
            collect_exprs(lhs, propositions, bounds);
            collect_exprs(rhs, propositions, bounds);
        }
        crate::ast::TemporalExpr::Not(inner)
        | crate::ast::TemporalExpr::Fail(inner)
        | crate::ast::TemporalExpr::Eventually(inner)
        | crate::ast::TemporalExpr::Detach(inner)
        | crate::ast::TemporalExpr::Sampled { te: inner, .. }
        | crate::ast::TemporalExpr::Group(inner)
        | crate::ast::TemporalExpr::Exec { te: inner, .. } => {
            collect_exprs(inner, propositions, bounds);
        }
        // Edge expressions have their own sampling clocks and are
        // collected separately by collect_edges.
        crate::ast::TemporalExpr::EventRef { .. }
        | crate::ast::TemporalExpr::IndexedEventRef { .. }
        | crate::ast::TemporalExpr::Cycle
        | crate::ast::TemporalExpr::EdgeSample { .. } => {}
    }
}

/// Visit edge expressions with their inherited sampling event. An
/// explicit inner event overrides the enclosing event (12.1.4/12.2.6).
pub fn collect_edges<'te>(
    te: &'te TemporalExpr,
    sampling: Option<&'te TemporalExpr>,
    out: &mut Vec<(
        EdgeRoutine,
        &'te crate::ast::Expr,
        Option<&'te TemporalExpr>,
    )>,
) {
    match te {
        TemporalExpr::EdgeSample { routine, expr } => out.push((*routine, expr, sampling)),
        TemporalExpr::Sampled { te, event } => collect_edges(te, Some(event), out),
        TemporalExpr::Repeat { te, .. }
        | TemporalExpr::Group(te)
        | TemporalExpr::Not(te)
        | TemporalExpr::Fail(te)
        | TemporalExpr::Eventually(te)
        | TemporalExpr::Detach(te)
        | TemporalExpr::Exec { te, .. } => collect_edges(te, sampling, out),
        TemporalExpr::Sequence { items } => {
            for item in items {
                collect_edges(item, sampling, out);
            }
        }
        TemporalExpr::Yield { lhs, rhs }
        | TemporalExpr::And(lhs, rhs)
        | TemporalExpr::Or(lhs, rhs) => {
            collect_edges(lhs, sampling, out);
            collect_edges(rhs, sampling, out);
        }
        _ => {}
    }
}
