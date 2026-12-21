//! An interpreter for the executable subset of the parsed language.
//!
//! Entry point: [`run`]. It instantiates the built-in `sys` unit and
//! executes every composed `run()` method on it, in composition order. A
//! file without `sys` (or without `run()` on `sys`) executes to completion
//! with no output — declarations-only programs run and print nothing.
//!
//! Supported at run time: `uint`/`int`/`bit`/`byte`/`nibble`/`bool`/`real`/
//! `string` values (integers are unbounded `i128`; declared widths are not
//! truncated), enumerals, `list of` values with the clause 27 pseudo-method
//! subset (27.4.22 `size`, 27.4.12 `is_empty`, 27.4.5 `exists`, 27.4.3
//! `copy`, 27.4.21 `reverse`, 27.4.26/27.4.27 `top`/`top0`, the 27.3
//! modifiers `push`/`push0`/`add`/`add0`/`pop`/`pop0`/`insert`/`delete`/
//! `fast_delete`/`clear`, the 27.4.15-27.4.19 extremes
//! `min`/`max`/`min_index`/`max_index`, the 27.5.1/27.5.2/27.5.4/27.5.5
//! aggregates `and_all`/`or_all`/`product`/`sum`, and 27.4.11
//! `is_a_permutation`), the `{...;...}` list-concat operand (clause 4.6,
//! Table 12), the clause 4.11.4 list identity operators `list_ptr==` /
//! `!list_ptr=` (see "List identity" below), struct instances, method
//! calls (every composed block with the
//! name runs, in composition order; the last returned value wins), local
//! variables, assignments, `if`/`else`, `while` with `break`/`continue`,
//! `return`, `print`, the built-in `out` routine, and `gen`.
//!
//! `gen` is backed by [`crate::solve`]: with the `solver-pumpkin` feature
//! the type's linear `keep` constraints — conjunctive, disjunctive
//! (`||`), and their negation — are solved (seeded, deterministic Pumpkin
//! CP solve; disjunctions expand into bounded branch combinations) and
//! unsupported shapes fall back to the
//! rejection sampler, **not** a general constraint solver: fields are
//! sampled inside their declared bounds and rejected when a required
//! predicate is false. Generation relaxes soft constraints by priority
//! (GEN-05, see `SoftSelection`): later-declared soft constraints win,
//! and a site tries soft subsets in priority order (at most 32, exact up
//! to five soft constraints) before a final hard-only pass.
//! Rejection sampling tries up to 1000 candidates per pass. A `when` subtype view's determinant
//! fields are fixed to the view's values (6.7) and never sampled. The
//! constraints of the instance's active `when` views (nested views
//! included) apply with the nominal type's constraints, both in a
//! whole-object `gen` and in explicit `gen field`, `gen obj.field`, scalar
//! `gen` and `chosen_from` co-constraints inside such an instance (GEN-10).
//! Outside a whole-object `gen`, a view constraint that names a field
//! introduced by a `when` view joins only where that field's per-view
//! slot is the one generated (a view-declared struct field), and a scalar
//! `gen` of a determinant ignores the views it determines. Every
//! run takes an explicit seed and is fully deterministic per backend.
//!
//! The clause 10.5.8 `target chosen_from read_only(list)` keep form is
//! applied when its target — a simple generative struct field path — is
//! generated (`gen <path>;` or the field's turn inside `gen` of the
//! enclosing instance): the list elements are substituted into the target
//! slot one by one, the other constraints on paths through the target
//! (declared in the structs along the path) are evaluated with each
//! candidate bound, and one satisfying element is picked uniformly with
//! the seeded RNG. An empty list, or no satisfying element, is a
//! generation contradiction (`E0417`). Pointer-equality constraints on
//! the target are an unsupported shape (`E0402`); there is no ICFS
//! machinery in this stage for the target to participate in.
//!
//! Range-generated (`~`) fields (clause 6.9.7) are excluded from that
//! sampling like `!` fields: after the other fields are concrete, each
//! receives a reduced set of values (10.3.13) — the intersection of the
//! intervals its supported constraint shapes imply — and the set's
//! minimum as its concrete value (deterministic; implementation-defined
//! per the standard). The set is kept as per-instance metadata that the
//! clause 29.13 routines (`rgf_was_generated`/`rgf_get_range`/
//! `rgf_was_reduced`) and the `rgf=` operator (18.6) read.
//!
//! ## Diagnostic codes
//!
//! - `E0401` unknown identifier, field or method at run time
//! - `E0402` type mismatch or invalid operand
//! - `E0403` division by zero
//! - `E0404` list index out of range
//! - `E0405` call to an unsupported routine or list method
//! - `E0406` recursion too deep
//! - `E0407` no solution found for the constraints (1000 attempts)
//! - `E0408` simulator bridge error from the `hdl_*` routines
//! - `E0409` cycle budget exceeded (runaway TCM)
//! - `E0410` invalid or unsupported string-match pattern (a malformed
//!   `/.../` expression, or a form `crate::string_match` does not
//!   evaluate); for `set_check`, an AWK-style `/.../` match string; for
//!   `set_check_by_name`, any wildcard
//! - `E0411` `list_ptr==` operands must be lists of the same type
//! - `E0412` `in_table` element type mismatch (clause 4.11.8): a tuple
//!   element and a row element of incompatible kinds
//! - `E0413` a subtype-qualified field access (4.17.3) on an instance
//!   that does not currently match the qualifiers' subtype — the field
//!   is not present on it
//! - `E0415` an `rgf=` value (18.6) outside the field's generated
//!   reduced set (10.3.13)
//! - `E0416` an rgf query or assign before the field was generated
//! - `E0417` `chosen_from` contradiction (10.5.8): the read-only list is
//!   empty, or none of its elements satisfies the other constraints on
//!   paths through the target
//! - `E0317` a constraint involving a range-generated field whose shape
//!   the reduced-set pass does not support (10.3.13; raised from `gen`)
//! - `E0419` a call to a recognised 2019 predefined-library name that
//!   is not implemented in this stage (see [`UNIMPLEMENTED_2019`]), and
//!   the recognised but unmodeled `ERROR_AUTOMATIC` check effect
//! - `E0420` a binding or lifecycle routine called outside the phase it
//!   is legal in: `do_bind()`, `do_bind_unit()` or `remap_hdl_path()`
//!   outside the connect_ports() generation sub-phase (9.13.3), and
//!   `rerun()` outside the run phase (28.3.5.1)
//! - `E0421` a blocking clause 33 call (`up()`/`down()`/`lock()`) that
//!   must suspend but runs in a non-suspendable context (an atomic
//!   region or a non-scheduled method)
//! - `E0422` a clause 33 `set_value()`/`set_max_value()` violation: a
//!   negative or over-limit value, a forbidden call after `up()`/`down()`
//!   was called, or a non-zero value on an `rdv_semaphore`
//! - `E0423` `locker.release()` by an entity that does not hold the lock,
//!   or on a locker nothing holds (31.2.5: `lock()` and `release()` are
//!   issued by the same entity)
//! - `E0424` a `keep` form that can neither gate generation nor be
//!   consumed as a recorded binding or attribute (GEN-07, see
//!   "Keep-form classification" below); reported before the setup phase
//!   through the run diagnostics, and the run continues without it
//! - `E0425` a `wait`, `sync` or temporal wait reached inside a
//!   permanently atomic boundary (EX-04): generation (a `gen` action, the
//!   implicit root generation and the `pre_generate()`/`post_generate()`
//!   hooks), coverage observation, or a `check that` / `expect` failure
//!   action, directly or through a called method. These regions have no
//!   continuation and must not advance time; direct waits in failure
//!   actions are already `E0228` from the well-formedness pass. Clause 33
//!   blocking calls there stay `E0421`, naming the boundary
//!
//! ## Keep-form classification (GEN-07)
//!
//! Every parsed `keep` falls in one of three classes; none is dropped
//! without a trace:
//!
//! 1. **Value constraints** — every form not listed below. They gate
//!    `gen` through the solver or the rejection predicate. A predicate
//!    the interpreter cannot evaluate (an unknown port attribute such as
//!    `p.buffer_size()`) fails generation with its own diagnostic. Open
//!    gap: unit instances below `sys` are instantiated, not generated,
//!    so the value constraints of those unit types gate nothing yet.
//! 2. **Recorded bindings and attributes** — consumed outside the value
//!    problem, so generation skips them on purpose: the whole-constraint
//!    `<port>.hdl_path() == "<path>"` on a port of the declaring type
//!    (the port's HDL binding, recorded by elaboration);
//!    `<event port>.edge() == change|rise|fall|any_change` (9.7.3, the
//!    event-port sampler); `<field>.pack_options() == ..` and
//!    `<field>.per_inst_cover() == ..` naming a field of the same
//!    declaration (7.3.4/7.3.5, recorded in `unit_attributes`); and
//!    `keep bind(p, q)` between two ports of the declaring unit or
//!    `keep bind(p, empty)` (9.13, the port binding model).
//! 3. **Unsupported** — any other `keep bind`, and any constraint that
//!    calls `hdl_path()`, `delayed()`, `edge()`, `pack_options()` or
//!    `per_inst_cover()` without being exactly a class-2 form: unit
//!    `hdl_path()`, `delayed()` (no write-delay model exists), an
//!    attribute combined with other operators (`x == 1 or
//!    p.hdl_path() == "a"`), and so on. These report `E0424`.
//!
//! `select` distributions (GEN-06) and `chosen_from` (GEN-08) keep their
//! own paths and are not classified here.
//!
//! ## `select` distributions (GEN-06, 10.3.12.3)
//!
//! A `<field> == select { <weight> : <choice>; .. }` conjunct (either
//! operand order) biases the field within its current legal range: the
//! declared range narrowed by the site's simple domain constraints and,
//! for ranges of at most 4096 values, by the predicates over the field
//! alone. Choices are values, `[a, b .. c]` range lists, `min`, `max`,
//! `edges`, `others` (inside the range and not named by a value arm),
//! `normal(center, stddev)` and `pass` (no bias). Numeric, bool and
//! enumerated fields are supported (`min`/`max`/`edges`/`normal` need a
//! numeric field). Each attempt redraws: arms with no value in the range
//! are ineligible, later selects on a field draw first and earlier ones
//! refine within the chosen arm, and a select with no eligible weight
//! leaves the field unbiased. In the soft order selects rank below every
//! ordinary soft constraint. A select anywhere else in a constraint, a
//! non-constant or negative weight, an unevaluable choice and an
//! unsupported field type report `E0426`. In action position a select is
//! one weighted draw per evaluation over value, range-list and `normal`
//! choices; the range keywords report `E0426` there.
//!
//! ## Execution phases (Table 1, 28.3; generation sub-phases 9.13)
//!
//! A run walks the full phase order: setup (`sys.setup()`, before
//! generation) → generate (the implicit gen, then
//! `pre_generate()` and `post_generate()` depth-first over the field
//! tree, then the binding passes `connect_pointers()` →
//! `connect_ports()` → `check_generation()`, 9.13.2-9.13.4) → run
//! (sys's `run()` blocks as the main coroutine; after the scheduler
//! drains, `run()` on every other live field-tree instance, depth-first
//! in field order) → extract (`extract()`, 28.3.3.6) → check
//! (`check()`, 28.3.3.7, then the 11.4 expect/assume rule pass) →
//! finalize (`quit()` then `finalize()`, 28.3.3.8). The field tree is
//! the instance fields under `sys` (lists flattened, NULLs skipped);
//! structs created outside it (a local `var`'s `gen`/`new`) take no
//! phase calls. All the hooks are initially empty — a type that does
//! not define one contributes nothing. A `stop_run()` skips the
//! remaining phases. Coverage grading needs no move: collection is
//! emit-driven (14.2) and the grade is computed lazily (the report, or
//! `covers.compute_overall_grade()`).
//!
//! E0122 reports an untyped evaluate without a resolved context (4.17.7).
//! Variables, assignments, fields, parameters and returns supply scoped hints;
//! new uses named instance/element contexts too (6.3). Method frames retain
//! parameter/return metadata across suspension. Calls and expression bodies
//! establish independent hint scopes. These contextual hints are separate
//! from the existing arithmetic-precision resolver; full type inference is
//! still unfinished.
//!
//! ## List identity (clause 4.11.4)
//!
//! A list value ([`Value::List`]) holds its items behind a shared
//! `Rc<RefCell<Vec<Value>>>` handle: cloning the value — by `var l3 = l1`
//! assignment, method-argument passing or struct-field copy — **aliases**
//! the same list object, and the modifying pseudo-methods (27.3) mutate
//! that shared storage in place. `list_ptr==` compares exactly this
//! object identity: TRUE iff both operands denote the same handle, so
//! `l1 list_ptr== l1.copy()` is FALSE (a real copy mints a fresh handle)
//! while `l1 list_ptr== l3` after `var l3: list of int = l1;` is TRUE.
//! The regular `==` stays item-by-item. The handle's `RefCell` is
//! borrowed in short scopes only (no borrow is held across a nested
//! evaluation), and the recursive read paths (formatting, item-wise
//! equality) are depth-bounded so a list that was illegally stored inside
//! itself renders or compares unequal instead of overflowing the stack.
//! A list value also carries the declared element type of its creation
//! site when it is known (`list of int` → `"int"`). `list_ptr==` requires
//! both element types to be known and equal; an unknown creation-site
//! type reports E0411 instead of silently comparing identity.
//!
//! ## Clause 27 list pseudo-methods — documented gaps
//!
//! Pseudo-methods are macros, not struct methods (27.1). The ones whose
//! semantics take a per-item expression argument cannot pass through the
//! value-only dispatch. `apply` (27.4.2) maps an item expression to a
//! fresh list. `split` (27.4.25) groups consecutive struct items with equal
//! scalar keys into holders with independent `value` lists.
//! `all_different` checks raw or expression keys
//! for duplicates. `unique` (27.4.28) keeps the first original item
//! for each raw value or expression key.
//! `sort` (27.4.23) and `sort_by_field` (27.4.24) return stable sorted
//! copies for scalar keys.
//! The 27.4.17/27.4.20/27.5.4-27.5.6 aggregates
//! (`max_value`, `min_value`, `product`, `sum`, `average`) DO take a
//! per-item expression — they intercept before the argument evaluation
//! ([`Interp::call_list_aggregate`]). Empty `average` returns `UNDEF`.
//! Empty signed and unsigned integer extrema use their type-family
//! defaults. `min`/`max`/`min_index`/
//! `max_index` (27.4.15–27.4.19) accept an optional key expression
//! evaluated with `it` bound to each item. They select the original
//! item/index, with the latest tie winning; numeric and string keys
//! follow the runtime's relational ordering. Traversal snapshots the
//! receiver. Item expressions can read the snapshot `index`. `has`, `count`,
//! `all` and `all_indices` evaluate one boolean expression per item with
//! a scoped `it` binding (27.4.10/4/29/30). `has` stops at the first
//! match; the others preserve order. Their receiver is snapshotted before
//! evaluation, so mutation during a predicate does not change traversal.
//! `and_all` and `or_all` (27.5.1/2) also accept an item expression
//! and reduce all of its Boolean results.
//! `first`/`last` and their index forms stop at the first matching
//! predicate in the requested direction and report E0402 with no match.
//! `resize(size)` preserves
//! the existing prefix and fills new slots with element defaults
//! (27.3.16). An optional filler supplies new values and an optional
//! keep-old flag selects whether to retain the prefix.
//! `flatten` (27.4.8) copies leaves in list order into a fresh regular
//! list. `crc_8` (27.6.1) computes an 8-bit remainder over a byte
//! window. The 32-bit variants remain open. Declared
//! keyed lists support `key`, `key_exists`, and `key_index` for scalar and
//! non-null struct reference keys over whole items and fields (27.7).
//!
//! `emit` records the firing and immediately executes the event's `on`
//! action blocks (clause 11.2), in composition order, on the instance
//! the event path resolves to. The simulator-side triggers fire through
//! the same machinery: `rise/fall/change(HDL expression) @sim` events
//! (11.1.4.2) and bound event ports (9.5, 9.7.3) are sampled every
//! virtual cycle while an HDL source is available — a live session or
//! the injected per-cycle test seam ([`crate::hdl::SignalSource`]);
//! without one they never fire (HDL signals without a simulator). A TCM
//! declared `@event` commences when that event occurs (17.1.2's implicit
//! entry sync); every-cycle sampling events (`@sys.any`, `@sim`) keep
//! the one-cycle implicit sync of the stand-alone model.

use crate::ast::{
    BinaryOp, DeclarationKind, EventDecl, Expr, Field, KeepConstraint, MethodDecl, OnDecl,
    ScalarBase, Stmt, TypeExpr, UnaryOp, WhenQualifier,
};
use crate::diagnostic::Diagnostic;
use crate::elab::Elaborated;
use crate::lexer::Position;
use crate::lexer::Token;
use crate::lexer::TokenKind;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::rc::Rc;

/// Outcome of one run: the text produced by `out`/`print`, any run-time
/// diagnostics, and the coverage collected by the cover groups
/// (clause 14 — buckets and grades per type).
#[derive(Debug, Clone, PartialEq)]
pub struct RunResult {
    pub output: String,
    pub diagnostics: Vec<Diagnostic>,
    pub coverage: Vec<crate::coverage::TypeCoverage>,
    /// Shadow occurrence/sample timelines. These are diagnostic evidence
    /// for TMP-01 and do not affect execution.
    pub shadow_timelines: crate::timeline::TimelineSet,
    /// Failed DUT checks, independent of fatal interpreter diagnostics.
    pub dut_errors: usize,
    /// Failed DUT checks whose effect was set to WARNING (16.3.6).
    pub dut_warnings: usize,
    /// The run's log is its captured `output`; each
    /// `files.flush_log_file()` call (30.5.16) records the output length
    /// at the call, the prefix committed by that flush.
    pub log_flushes: Vec<usize>,
    /// The `set_config`/`set_config_max` state at the end of the run
    /// (29.9). See `docs/RUNTIME_CONFIG.md` for the accepted surface.
    pub runtime_config: RuntimeConfig,
}

/// The radix the `print` action uses for integer values, selected by
/// `set_config(print, radix, dec|hex|bin)`. Decimal is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrintRadix {
    #[default]
    Dec,
    Hex,
    Bin,
}

/// Accepted runtime configuration (29.9). Configuration values are
/// implementation-defined; this is the implementation's catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeConfig {
    /// The `cover` category. Runtime collection starts disabled.
    pub cover: crate::coverage::CoverageConfig,
    /// The `print` category's `radix` option.
    pub print_radix: PrintRadix,
    /// The `memory` category's `gc_threshold` option. The interpreter
    /// has no garbage collector, so the value is validated and recorded
    /// without further effect. `None` until a call sets it.
    pub memory_gc_threshold: Option<u64>,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            cover: crate::coverage::CoverageConfig {
                mode: false,
                ..Default::default()
            },
            print_radix: PrintRadix::Dec,
            memory_gc_threshold: None,
        }
    }
}

#[derive(Debug, Clone)]
#[allow(clippy::derive_partial_eq_without_eq)] // Real(f64) has no total equality
pub enum Value {
    Int(i128),
    Real(f64),
    Bool(bool),
    Str(String),
    Enum {
        type_name: String,
        name: String,
    },
    List(ListValue),
    /// A set (5.2.12): inclusive intervals in canonical form — sorted,
    /// non-overlapping, non-neighboring.
    Set(Vec<(i128, i128)>),
    Object(usize),
    /// A `simple_port`/`event_port` member reference (clause 9): the
    /// owning instance and the port name. Ports are not fields — a port
    /// member read produces this value, and the 9.13 binding methods
    /// (`get_bound_set()`, `is_connected()`, `disconnect()`, ...) dispatch
    /// on it. The port's *value* is the `name$` access through the HDL
    /// bridge, not this handle.
    Port {
        owner: usize,
        name: String,
    },
    /// A `table` value (32.3, T9.3): the shared storage behind the
    /// procedural `table_manager`/`table` API. Cloning the value aliases
    /// the same table; `copy()` mints a fresh writable one.
    Table(Rc<RefCell<crate::tables::TableValue>>),
    /// A `table_row` value (32.3): the shared row handle plus, when the
    /// row came from a table, that table — the row-index pseudo-column
    /// (column 0) and the read-only rule read through it.
    TableRow {
        table: Option<Rc<RefCell<crate::tables::TableValue>>>,
        row: Rc<RefCell<crate::tables::TableRowValue>>,
    },
    /// A custom numeric type value (5.2.15, 5.8.4): the declaring
    /// `numeric_type`'s name and the implementing-struct instance whose
    /// `numeric_i` methods give the value its behavior (clause 31; the
    /// T7.1 value model). By value, not by reference: binding a custom
    /// value into a slot, passing it as an argument or copying a field
    /// mints a fresh instance and runs the struct's `numeric_assign`
    /// (a per-field deep copy when the struct does not define one) —
    /// values have value semantics even though operations are struct
    /// methods.
    Custom {
        type_name: String,
        instance: usize,
    },
    /// An `instance_iterator` value (32.2, T11.2): the shared state
    /// behind one iteration over the instance field tree. Cloning the
    /// value aliases the same iterator (a `copy()` mints an independent
    /// one positioned identically); `start()`/`start_all()` compute the
    /// full walk once and `next()` moves along it.
    InstanceIterator(Rc<RefCell<InstanceIteratorState>>),
    /// An `instance_path_item` value (32.2): one step of the path an
    /// `instance_iterator` reports. The items are immutable snapshots
    /// handed out by the iterator — `new instance_path_item` is the
    /// construction stub (E0419, clause 32.2).
    InstancePathItem(Rc<InstancePathItem>),
    /// A clause 33 resource-sharing object (`semaphore`,
    /// `rdv_semaphore` or `locker`): the shared state behind the
    /// blocking `up()`/`down()`/`lock()` TCM calls. The value aliases
    /// one object — copying it does not copy the synchronization state.
    Sync(Rc<RefCell<SyncState>>),
    Void,
}

/// Which clause 33 predefined struct a [`Value::Sync`] carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncKind {
    /// `semaphore`: value (available resources) 0 by default, maximum
    /// MAX_INT.
    Semaphore,
    /// `rdv_semaphore`: the rendezvous semaphore — the value stays 0;
    /// `up()` and `down()` block until they coincide, and the paired
    /// `up()` thread always runs first, followed immediately by the
    /// `down()` thread (31.2.1).
    RdvSemaphore,
    /// `locker`: FIFO-ordered mutual exclusion between TCMs (31.2.5).
    Locker,
}

impl SyncKind {
    fn name(self) -> &'static str {
        match self {
            SyncKind::Semaphore => "semaphore",
            SyncKind::RdvSemaphore => "rdv_semaphore",
            SyncKind::Locker => "locker",
        }
    }
}

/// Which blocking call one parked coroutine waits on. One entry of the
/// sync object's FIFO waiter queue — the queue order is the blocked
/// call order, and blocked calls are serviced in that order (31.2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncWaiter {
    /// `up()` blocked at the maximum.
    Up,
    /// `down()` blocked with no resource available.
    Down,
    /// `locker.lock()` blocked while another entity holds the lock.
    Lock,
}

/// The state of one clause 33 sync object. The blocking surface is the
/// scheduler's wake pass: a parked coroutine carries the object and its
/// queue serial, and each scheduler iteration services the oldest
/// waiter whose condition holds, so blocked calls run in their request
/// order (the documented FIFO reading of 31.2.1).
#[derive(Debug)]
pub struct SyncState {
    kind: SyncKind,
    /// Available resources (the value `get_value()` reads). Always 0 on
    /// an `rdv_semaphore`; unused on a `locker`.
    available: i128,
    /// The maximum available resources (`get_max_value()`). 0 on an
    /// `rdv_semaphore`; unused on a `locker`.
    max_value: i128,
    /// 31.2.3/31.2.4: `set_value()`/`set_max_value()` cannot be called
    /// once `up()` or `down()` was called. Any `up`/`down`/`try_up`/
    /// `try_down` call — blocked or not — sets this (the conservative
    /// reading of "was previously called").
    transfer_attempted: bool,
    /// The blocked calls, front = oldest request.
    waiters: std::collections::VecDeque<(u64, SyncWaiter)>,
    /// Serial source for the waiter queue.
    next_serial: u64,
    /// `locker` only: the coroutine id of the entity that acquired the
    /// lock, `None` while free.
    holder: Option<u64>,
}

impl SyncState {
    fn new(kind: SyncKind) -> Self {
        // The default maximum is MAX_INT (31.1: "The maximum value ranges
        // between 1 and MAX_INT"), the e int maximum.
        let (available, max_value) = match kind {
            SyncKind::Semaphore => (0, 2_147_483_647),
            SyncKind::RdvSemaphore => (0, 0),
            SyncKind::Locker => (0, 0),
        };
        Self {
            kind,
            available,
            max_value,
            transfer_attempted: false,
            waiters: std::collections::VecDeque::new(),
            next_serial: 0,
            holder: None,
        }
    }
}

/// One clause 33 blocking call's outcome.
enum SyncOutcome {
    /// The call completed; the turn continues inside the statement.
    Done(Value),
    /// The turn ends at the call — a successful blocking call
    /// yields (31.2.5's non-preemptive model interrupts at TCM
    /// calls and release/lock requests) or a blocked one parks on
    /// the waiter queue until the wake pass services it.
    Yield,
}

impl SyncOutcome {
    /// The call's value (`Done`'s payload; the blocking surface is
    /// VOID, so a defensively-mapped `Yield` is VOID too).
    fn value(self) -> Value {
        match self {
            SyncOutcome::Done(value) => value,
            SyncOutcome::Yield => Value::Void,
        }
    }
}

/// One step of an `instance_iterator`'s path (32.2): the instance the
/// step arrived at, the instance field it came through and — when that
/// field is a list (nested lists recurse) — the index chain of the
/// item. The iteration root's step has no field and no indices; its
/// path string is the root's own spelling (`sys` for the run's root
/// unit).
#[derive(Debug, Clone)]
pub struct InstancePathItem {
    instance: usize,
    field: Option<String>,
    list_indices: Vec<usize>,
}

/// The state of one `instance_iterator` (32.2, T11.2): the full
/// depth-first visit order computed once by `start()`/`start_all()` —
/// each visit carrying its path from the iteration root — the spelling
/// the root renders by, and the cursor the `next()`/`get_current_*`
/// methods move and read. The walk snapshots the tree at start time;
/// fields created or re-bound afterwards are not picked up (a
/// documented approximation).
#[derive(Debug, Clone)]
pub struct InstanceIteratorState {
    visits: Vec<Rc<Vec<InstancePathItem>>>,
    /// How the root step spells (`sys` for the run's root unit).
    root_label: String,
    /// FALSE before the first `start()`/`start_all()` and after
    /// `finish()`.
    started: bool,
    /// The position of the current visit: `Some(0)` right after
    /// `start()` (the root is current without a `next()`), advanced by
    /// `next()`, `None` while never started, after the walk ran past
    /// the last visit, and after `finish()`.
    cursor: Option<usize>,
}

/// The storage of a [`Value::List`] (`list of <t>`, 5.2.11). The items
/// live behind a shared handle: cloning a list value aliases the same
/// list object (which `var l3 = l1`, argument passing and struct-field
/// copy all do), and `list_ptr==` (clause 4.11.4) compares this object
/// identity. `copy()` (27.4.3) mints a fresh handle — a real copy. The
/// 27.3 modifying pseudo-methods mutate the shared storage in place.
///
/// `element` is the declared element type rendered canonically (`"int"`,
/// `"uint"`, ...), recorded when the creation site knows it: defaults,
/// sampling and variables initialized from a typed declaration. It is
/// `None` where nothing at the site can know it (a bare `{...;...}` list
/// concat outside such an initialization). The value model does not
/// infer the element type from the items.
#[derive(Debug, Clone)]
pub struct ListValue {
    pub items: Rc<RefCell<Vec<Value>>>,
    pub element: Option<String>,
}

impl ListValue {
    /// A fresh, empty list with the given (optional) declared element
    /// type. Every call allocates a distinct object.
    fn new(element: Option<String>) -> Self {
        Self {
            items: Rc::new(RefCell::new(Vec::new())),
            element,
        }
    }
}

#[derive(Clone)]
struct ObjectInstance {
    type_name: String,
    /// Declaration order preserved; `gen` and formatting rely on it.
    fields: Vec<(String, Value)>,
    /// Fields scoped to a live when view, keyed by declaration.
    subtype_fields: BTreeMap<(usize, usize), Value>,
    /// `simple_port` members: port name → HDL location for the bridge.
    ports: Vec<(String, String)>,
    /// Range-generated (`~`) field metadata (clause 6.9.7, 10.3.13):
    /// field name → generated state, present once `gen` has produced
    /// the field's reduced set. The clause 29.13 rgf routines and the
    /// `rgf=` operator (18.6) read it.
    rgf: BTreeMap<String, RgfState>,
    subtype_rgf: BTreeMap<(usize, usize), RgfState>,
}

/// The generated state of one range-generated field: the reduced set as
/// canonical intervals, and whether the set is smaller than the
/// declared type's full set (`rgf_was_reduced`, clause 29.13).
#[derive(Debug, Clone)]
struct RgfState {
    ranges: Vec<(i128, i128)>,
    reduced: bool,
}

impl ObjectInstance {
    fn get(&self, name: &str) -> Option<&Value> {
        self.fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value)
    }

    fn set(&mut self, name: &str, value: Value) -> bool {
        for (field, slot) in &mut self.fields {
            if field == name {
                *slot = value;
                return true;
            }
        }
        false
    }

    /// The HDL location bound to a port, if any.
    fn port_path(&self, name: &str) -> Option<&str> {
        self.ports
            .iter()
            .find(|(port, _)| port == name)
            .map(|(_, path)| path.as_str())
    }
}

/// Private execution control is distinct from the public diagnostic contract.
/// Statements consume suspension/stop; diagnostic-only API boundaries convert
/// actual failures and report an internal error if control escapes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ExecError {
    Diagnostic(Diagnostic),
    Suspend,
    Stop,
}

impl ExecError {
    fn new(
        code: &'static str,
        message: impl Into<String>,
        start: crate::lexer::Position,
        end: crate::lexer::Position,
    ) -> Self {
        Self::Diagnostic(Diagnostic::new(code, message, start, end))
    }

    fn into_diagnostic(self) -> Diagnostic {
        match self {
            Self::Diagnostic(diagnostic) => diagnostic,
            Self::Suspend | Self::Stop => Diagnostic::new(
                "E0402",
                "internal: execution control escaped its statement boundary",
                origin_span().0,
                origin_span().1,
            ),
        }
    }

    fn render(&self) -> String {
        match self {
            Self::Diagnostic(diagnostic) => diagnostic.render(),
            other => other.clone().into_diagnostic().render(),
        }
    }
}

impl From<Diagnostic> for ExecError {
    fn from(diagnostic: Diagnostic) -> Self {
        Self::Diagnostic(diagnostic)
    }
}

#[derive(Debug, Default, Clone)]
struct Frame {
    locals: std::collections::HashMap<String, Value>,
    local_types: std::collections::HashMap<String, TypeExpr>,
    /// Kept with the frame across suspension, independently of caller hints.
    return_type: Option<TypeExpr>,
    /// The selected view remains available to a suspended method.
    method_owner: Option<String>,
}

struct InstanceRule {
    // Dynamic rules monitor one contiguous activation interval.
    view: Option<String>,
    end: Option<usize>,
    last_sampled: Option<usize>,
    declaration: crate::ast::ExpectDecl,
    owner: usize,
    te: crate::ast::TemporalExpr,
    monitor: crate::temporal::RuleMonitor,
    start: usize,
    retired: bool,
}

#[derive(Clone, Copy)]
enum TemporalEdgeValue {
    Integer(i128),
    Real(f64),
}

struct TemporalEdgeHistory {
    context: u64,
    routine: crate::ast::EdgeRoutine,
    expr: Expr,
    cycle: u64,
    previous: Option<TemporalEdgeValue>,
    current: TemporalEdgeValue,
}

struct TemporalWaitSampling {
    te: crate::ast::TemporalExpr,
    frame: Frame,
    me: Option<usize>,
    observed: usize,
}

/// Completed evaluation nodes retain their values across a suspended call.
/// Children are addressed by evaluation order within their parent, preserving
/// lazy branches and repeated uses of the same expression in distinct scopes.
#[derive(Debug, Clone, Default)]
struct EvalNode {
    value: Option<Value>,
    children: Vec<usize>,
}

#[derive(Debug, Clone)]
struct StatementEvaluation {
    level: usize,
    nodes: Vec<EvalNode>,
    cursor: Vec<(usize, usize)>,
    waiting: Option<usize>,
    resume: Option<Vec<PathLevel>>,
    repeat_condition: bool,
}

impl StatementEvaluation {
    fn new(level: usize) -> Self {
        Self {
            level,
            nodes: vec![EvalNode::default()],
            cursor: vec![(0, 0)],
            waiting: None,
            resume: None,
            repeat_condition: false,
        }
    }
}

#[derive(Debug, Clone)]
struct StatementCall {
    receiver: usize,
    method_owner: String,
    name: String,
    progress: crate::methods::Progress,
    entry_complete: bool,
    frame: Frame,
    span: crate::ast::Span,
}

enum Flow {
    Normal,
    Break,
    Continue,
    Return(Value),
    /// `stop_run()` — unwind to the top of the run.
    Stop,
    /// A synchronization action inside a scheduled coroutine (13.2.2):
    /// unwind to the scheduler, which queues the coroutine for a later
    /// cycle. Only raised in coroutine turns — `call_method` and
    /// `on` blocks run atomically and never produce it.
    Suspend,
}

/// Which child of a compound statement a turn's continuation lives in.
///
/// The resume-path design (13.2.2): a synchronization action delimits
/// the atomic fragments of a TCM, and resumption "commences executing
/// from the first action following the synchronization action". The
/// suspension therefore records the full descent through the statement
/// tree — one [`PathLevel`] per nesting level, each naming the
/// statement index it entered and the child its continuation descended
/// into — and resumption replays nothing that already ran: the
/// executed statement prefix is skipped, an `if`/`case` branch is
/// re-entered without re-evaluating its condition/scrutinee, and a
/// loop body is re-entered mid-iteration (the condition is re-checked
/// only when the iteration completes, exactly like the `while` model
/// this generalizes). Value-expression calls add a saved evaluation tree
/// and a synthetic call level to the same path. Scoped evaluate/constructor
/// actions, list callbacks, generation/observation, `on` blocks and check
/// failure actions retain the atomic model.
#[derive(Debug, Clone)]
enum Child {
    Evaluation(Box<StatementEvaluation>),
    /// A statement-position call, with its own locals and once-evaluated
    /// receiver/arguments. Further path levels descend into its body.
    Call(Box<StatementCall>),
    /// A `while` body mid-iteration — the condition is re-checked only
    /// when the iteration completes.
    WhileBody,
    /// A `repeat until` body mid-iteration (20.2.3) — likewise, the
    /// condition is evaluated only when the iteration completes.
    RepeatBody,
    /// A numeric `for` body mid-iteration, carrying the in-flight
    /// iteration's counter and the loop's once-evaluated end bound, so
    /// the continuation neither resets the counter nor replays the
    /// bounds (the body's reads go through the frame's bound
    /// temporary).
    ForBody {
        counter: i128,
        end: i128,
    },
    /// A `for each` body mid-iteration, carrying the list snapshot
    /// taken at loop entry (post-reversal) and the in-flight element's
    /// position; the element and index bindings live in the frame.
    ForeachBody {
        position: usize,
        items: Vec<Value>,
    },
    /// The `then` branch of an `if` — the condition was evaluated
    /// before the suspension; resume does not re-evaluate it.
    IfThen,
    /// The `else` branch of an `if`.
    IfElse,
    /// The matched arm of a `case` (`None` = the default arm) — the
    /// scrutinee is not re-matched on resume.
    CaseArm {
        index: Option<usize>,
    },
}

/// One level of a turn's statement walk: the statement index within
/// the enclosing block and, once the walk descends into a compound
/// statement, which child it entered. The turn's stack of levels is
/// its position in the statement tree; captured at a suspension it
/// becomes the resume path.
#[derive(Debug, Clone)]
struct PathLevel {
    index: usize,
    child: Option<Child>,
}

/// A suspension raised by a synchronization action, collected by the
/// scheduler when the turn unwinds.
struct PendingSuspension {
    path: Vec<PathLevel>,
    frame: Frame,
    eligible_at_cycle: u64,
    wake_event: Option<String>,
    temporal: bool,
    span: crate::ast::Span,
    wait_start: Option<usize>,
    /// A clause 33 sync wait riding the suspension (the blocking call
    /// parks until the wake pass services it).
    wake_sync: Option<(Rc<RefCell<SyncState>>, u64)>,
}

/// One concurrently scheduled execution (clause 13.2.2): the main
/// pseudo-coroutine (the composed `run()` execution plan) and every `start`ed
/// TCM. Suspension state is the statement path into the tree (the
/// walk's position when the synchronization action suspended), the
/// captured locals frame, and the cycle gate.
struct Coroutine {
    kind: CoroutineKind,
    /// The scheduler-wide identity of this coroutine — the locker's
    /// holder identity (clause 33: `lock()`/`release()` by the same
    /// entity).
    id: u64,
    path: Vec<PathLevel>,
    frame: Frame,
    me: Option<usize>,
    eligible_at_cycle: u64,
    /// Set while the coroutine is parked for the occurrence of its TCM
    /// sampling event — the implicit entry sync of a `@event` TCM
    /// (17.1.2: "as if the action sync @event was added at the top").
    /// Cleared when the event fires.
    wake_event: Option<String>,
    /// Set while the coroutine is parked on a clause 33 blocking call
    /// (`up()` at the maximum, `down()` with no resource, `lock()` while
    /// held): the object and this call's waiter serial. The wake pass
    /// services the oldest waiter whose condition holds.
    wake_sync: Option<(Rc<RefCell<SyncState>>, u64)>,
    /// Whether the coroutine is suspended at a temporal wait (drives
    /// the per-wait runaway guard).
    suspended_temporal: bool,
    /// Cycles spent suspended at the current temporal wait.
    temporal_waited: u64,
    span: crate::ast::Span,
    wait_start: Option<usize>,
}

enum CoroutineKind {
    /// The composed `run()` plan, executed as one coroutine.
    Main {
        instance: usize,
        progress: crate::methods::Progress,
    },
    /// A started TCM with its method owner selected before entry synchronization.
    Tcm {
        method_owner: String,
        method: String,
        progress: crate::methods::Progress,
    },
}

enum TurnOutcome {
    Complete,
    Suspended,
    Error(ExecError),
}

/// splitmix64: small, seedable, deterministic — no external dependency.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u128) -> u128 {
        if bound == 0 {
            return 0;
        }
        if bound <= 1u128 << 64 {
            return u128::from(self.next_u64()) % bound;
        }
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let draw = (u128::from(self.next_u64()) << 64) | u128::from(self.next_u64());
            if draw >= threshold {
                return draw % bound;
            }
        }
    }

    fn unit_f64(&mut self) -> f64 {
        f64::from((self.next_u64() >> 40) as u32) / f64::from(1u32 << 24)
    }
}

/// One `rise/fall/change(HDL expression) @sim` event trigger (11.1.4.2),
/// collected from the elaborated types for the per-cycle sampling.
#[derive(Clone)]
struct SimTrigger {
    /// The type that declares the event; every instance of it owns the
    /// event (11.1.2).
    type_name: String,
    event_name: String,
    /// `rise` / `fall` / `change` as written.
    routine: String,
    /// The monitored HDL expression inside the edge routine's
    /// parentheses.
    condition: Expr,
    span: crate::ast::Span,
    subtype_local: bool,
}

struct BoundEventPort {
    owner: usize,
    key: String,
    view: String,
    name: String,
    path: String,
    edge: String,
}

type RangeConstraints = BTreeMap<String, Vec<Expr>>;
type SharedIntegerDomain = (BTreeSet<String>, Vec<(i128, i128)>);

struct CoverageAxis {
    binding: String,
    source: String,
    prototype: Value,
    enum_domain: Option<crate::coverage::CoverageEnum>,
    options: crate::coverage::ItemOptions,
    buckets: Vec<(usize, i128, i128)>,
}

impl CoverageAxis {
    fn value_at(&self, ordinal: i128) -> Value {
        if let Some(domain) = &self.enum_domain {
            domain
                .value_at(ordinal)
                .expect("enumeral bucket bounds are validated ordinals")
        } else if matches!(self.prototype, Value::Bool(_)) {
            Value::Bool(ordinal != 0)
        } else if matches!(self.prototype, Value::Real(_)) {
            Value::Real(crate::coverage::real_from_ordinal(ordinal))
        } else {
            Value::Int(ordinal)
        }
    }
}

fn next_coverage_indices(indices: &mut [usize], limits: &[usize]) -> bool {
    for (index, limit) in indices.iter_mut().zip(limits).rev() {
        if *index + 1 < *limit {
            *index += 1;
            return true;
        }
        *index = 0;
    }
    false
}

fn coverage_point_bindings(axes: &[CoverageAxis], ranges: &[(i128, i128)]) -> Vec<(String, Value)> {
    axes.iter()
        .zip(ranges)
        .map(|(axis, (lo, _))| (axis.binding.clone(), axis.value_at(*lo)))
        .collect()
}

fn coverage_midpoint(lo: i128, hi: i128) -> i128 {
    let sign = 1u128 << 127;
    let lo = (lo as u128) ^ sign;
    let hi = (hi as u128) ^ sign;
    ((lo + (hi - lo) / 2) ^ sign) as i128
}

#[derive(Default, Clone)]
struct GenerationDomains {
    integers: IntegerDomains,
    list_lengths: BTreeMap<String, (i128, i128)>,
    integer_alternatives: Vec<Vec<IntegerDomains>>,
    /// The site's `field == select { .. }` distributions, highest
    /// priority (latest declared) first. Each generation attempt draws
    /// them afresh (see [`Interp::draw_selects`]).
    selects: Vec<SelectPlan>,
    /// Values a select draw fixed for bool and enum fields.
    fixed: BTreeMap<String, Value>,
}

/// One `field == select { .. }` distribution resolved against the
/// field's type (GEN-06). Values are coded as integers: the value itself
/// for numeric fields, 0/1 for `FALSE`/`TRUE`, and the declaration index
/// for enumerals.
#[derive(Clone)]
struct SelectPlan {
    field: String,
    kind: SelectFieldKind,
    /// The candidate codes: the declared range narrowed by the site's
    /// simple domain constraints and single-field predicates.
    domain: Vec<(i128, i128)>,
    arms: Vec<(u128, SelectChoice)>,
}

#[derive(Clone)]
enum SelectFieldKind {
    Integer,
    Bool,
    Enum {
        type_name: String,
        enumerals: Vec<String>,
    },
}

/// An evaluated select choice (see [`SelectChoiceSyntax`]).
#[derive(Clone)]
enum SelectChoice {
    Min,
    Max,
    Edges,
    Others,
    Pass,
    Normal { center: i128, stddev: i128 },
    Values(Vec<(i128, i128)>),
}

/// Domains larger than this are not scanned value by value for the
/// single-field predicates that bound a select's legal range.
const SELECT_LEGAL_SCAN_LIMIT: u128 = 4096;

type IntegerDomains = BTreeMap<String, Vec<(i128, i128)>>;

const DEFAULT_GENERATED_LIST_MAX: i128 = 3;
const MAX_GENERATED_LIST_LENGTH: i128 = 65_536;
const MAX_JOINT_INDEX_CHOICES: i128 = 8;
const MAX_JOINT_INDEX_FIELDS: usize = 3;
const MAX_JOINT_GUARDS: usize = 4;

enum GenerationTarget<'a> {
    Integer(&'a str),
    ListLength(&'a str),
}

impl GenerationDomains {
    fn narrow(&mut self, target: GenerationTarget<'_>, range: (i128, i128)) {
        match target {
            GenerationTarget::Integer(name) => {
                self.narrow_integers(name, canonical_set(vec![range]))
            }
            GenerationTarget::ListLength(name) => {
                intersect_domain(&mut self.list_lengths, name, range)
            }
        }
    }

    fn narrow_integers(&mut self, name: &str, allowed: Vec<(i128, i128)>) {
        narrow_integer_domain(&mut self.integers, name, allowed);
    }

    fn add_integer_alternatives(&mut self, alternatives: Vec<IntegerDomains>) {
        let Some(first) = alternatives.first() else {
            return;
        };
        for name in first.keys() {
            let mut ranges = Vec::new();
            if alternatives.iter().all(|alternative| {
                let Some(allowed) = alternative.get(name) else {
                    return false;
                };
                ranges.extend_from_slice(allowed);
                true
            }) {
                self.narrow_integers(name, canonical_set(ranges));
            }
        }
        if alternatives
            .iter()
            .any(|alternative| alternative.len() >= 2)
        {
            self.integer_alternatives.push(alternatives);
        }
    }
}

struct Interp<'a> {
    types: &'a [crate::elab::ElaboratedType],
    subtype_ranges: &'a BTreeMap<String, Option<(i128, i128)>>,
    instances: Vec<ObjectInstance>,
    rng: Rng,
    /// The run's seed, handed to the constraint-solver backend for `gen`.
    seed: u64,
    /// How many per-type solves `try_solve_fields` has issued this run.
    /// Each solve after the first derives a fresh backend seed from it,
    /// so a retried enclosing generation (for example a `when` view whose
    /// predicate rejects a sub-object) gets a different assignment for the
    /// sub-object instead of the same one every attempt (GEN-14).
    solve_calls: std::cell::Cell<u64>,
    solver: &'a dyn crate::solve::SolverBackend,
    output: String,
    depth: usize,
    /// Where signal values come from: a live simulator session (spawned
    /// by `hdl_load`) or the injected per-cycle test seam.
    hdl: Option<crate::hdl::SignalSource>,
    /// Virtual simulation time in cycles, advanced by `wait` statements.
    cycle: u64,
    /// Remaining `wait` statements before a runaway TCM is stopped.
    wait_budget: u64,
    /// Events fired by `emit`, keyed by their path as written.
    emitted: std::collections::BTreeSet<String>,
    /// The `rise/fall/change(HDL expression) @sim` event triggers
    /// (11.1.4.2) collected from the elaborated types.
    sim_triggers: Vec<SimTrigger>,
    /// The last sampled value per monitored trigger, keyed by (instance,
    /// event-or-port path) — the edge detection's baseline. `None` marks
    /// a trigger whose expression has not been sampleable yet.
    sim_prev: BTreeMap<String, i128>,
    sim_trigger_prev: BTreeMap<(usize, String, String), i128>,
    /// The `keep <port>.edge() == <value>` attribute values (9.7.3)
    /// per (type name, port name); the sampling default is `change`.
    port_edges: BTreeMap<(String, String), String>,
    /// The run's temporal log (clause 12): one state per virtual cycle,
    /// recording which events occurred in it. `emit` writes here and
    /// temporal waits and per-instance rules read it. Physical instance
    /// event keys isolate owners; events still share one global cycle log.
    temporal_log: Vec<crate::temporal::State>,
    /// Shadow occurrence/sample timelines (TMP-01 slice 2). The
    /// interpreter still executes from `temporal_log`; this model records
    /// the finer identity information for cross-checking.
    shadow_timelines: crate::timeline::TimelineSet,
    shadow_event_timelines: BTreeMap<String, crate::timeline::TimelineId>,
    shadow_occurrences: u64,
    instance_rules: Vec<InstanceRule>,
    next_rule_instance: usize,
    active_subtype_rules: BTreeMap<(usize, usize, usize), usize>,
    rules_enabled: bool,
    sampling_temporal: bool,
    temporal_wait_contexts: BTreeMap<(Option<u64>, usize, usize, Option<usize>), u64>,
    next_temporal_context: u64,
    temporal_edges: Vec<TemporalEdgeHistory>,
    temporal_wait_sampling: BTreeMap<u64, TemporalWaitSampling>,
    /// The scheduled coroutines (13.2.2): the main `run()` chain first,
    /// then every `start`ed TCM, run round-robin.
    coroutines: Vec<Coroutine>,
    method_layers: &'a BTreeMap<String, Vec<std::ops::Range<usize>>>,
    /// Set while a coroutine turn executes: statement walks record
    /// their descent for the resume path.
    tracing: bool,
    /// Atomic regions (scoped action/list callbacks, static methods, `on`
    /// blocks, and the permanently atomic boundaries of
    /// [`AtomicBoundary`]): no suspension. Waits keep the inline spin
    /// except inside an [`AtomicBoundary`], where they are `E0425`.
    atomic_depth: usize,
    /// The statement-tree descent of the current turn.
    exec_context: Vec<PathLevel>,
    evaluations: Vec<StatementEvaluation>,
    /// The suspension raised by the current turn's synchronization
    /// action, collected when the turn unwinds.
    pending_suspension: Option<PendingSuspension>,
    /// The clause 33 sync wait raised by the current turn, collected
    /// with the suspension: the object and this call's waiter serial.
    pending_wake_sync: Option<(Rc<RefCell<SyncState>>, u64)>,
    /// The id of the coroutine whose turn runs — the locker's holder
    /// identity (`lock()` and `release()` are issued by the same
    /// entity, 31.2.5).
    current_coroutine_id: Option<u64>,
    /// The serial source for coroutine ids.
    next_coroutine_id: u64,
    /// The log start of a resumed temporal wait, restored before the
    /// wait statement re-executes.
    resume_wait_start: Option<usize>,
    /// Coverage data (clause 14), keyed by type; `emit` of a group's
    /// sampling event records item values into the buckets.
    coverage: Vec<crate::coverage::TypeCoverage>,
    coverage_config: crate::coverage::CoverageConfig,
    evaluating_coverage: bool,
    coverage_was_enabled: bool,
    coverage_illegal_pending: Vec<String>,
    /// The non-coverage `set_config` categories (29.9).
    print_radix: PrintRadix,
    memory_gc_threshold: Option<u64>,
    /// The radix `format_value` applies to integers while a `print`
    /// action renders a value; `None` (decimal) everywhere else.
    active_print_radix: Option<PrintRadix>,
    /// Set by `stop_run()`; unwinds the whole run.
    stop_requested: bool,
    /// Failed checks (`check that`, `dut_error`) reported under an
    /// error effect, reported like Specman's DUT-error count.
    dut_errors: usize,
    /// Failed checks reported under the WARNING effect (16.3.6).
    dut_warnings: usize,
    /// The check-effect rules installed by `set_check` and
    /// `set_check_by_name`, in call order; the last matching rule wins.
    check_rules: Vec<CheckRule>,
    /// The failing `check` action whose else body is running: its name
    /// and whether a `dut_error` in the body has reported it yet.
    active_check: Option<ActiveCheck>,
    /// The permanently atomic regions currently executing, innermost
    /// last (EX-04).
    atomic_boundaries: Vec<AtomicBoundary>,
    /// The outstanding TEST_DONE objections (raised minus dropped).
    test_done_objections: usize,
    /// Set when a drop_objection(TEST_DONE) returns the count to zero:
    /// the scheduler stops resuming TCMs, the post-run phases still run.
    objections_ended: bool,
    /// The output length at each `files.flush_log_file()` call.
    log_flushes: Vec<usize>,
    /// `define` constants resolved to values.
    defines: std::collections::BTreeMap<String, Value>,
    /// The `$0`-`$N` captures of the run's last successful `~` / `!~`
    /// match (clause 4.12): index 0 is `$0`. One store for the whole run,
    /// shared by all methods and TCMs (an assumption; no standard text
    /// pinned the scope). Empty before any successful match; a failed
    /// match leaves it unchanged; a `$N` past the end reads as "".
    match_captures: Vec<String>,
    /// Source definitions for constant expressions parsed from select arms.
    define_expressions: &'a BTreeMap<String, Expr>,
    /// The static field store (T2.1): one shared occurrence per
    /// declaring type, keyed by the canonical type name the static
    /// member is declared in, then by field name. Initialized at
    /// program start — a static field exists with zero instances — and
    /// read/written by `Type::field` accesses and by bare static names.
    ///
    /// ## Static-storage design note (T2.1–T2.3)
    ///
    /// Static storage lives HERE, in the interpreter: a per-type map
    /// keyed by the canonical name of the type that declares the
    /// member, created at program start (so a static field exists with
    /// zero instances) and initialised once from the field's init value
    /// or type default. The declaring name comes from the elaboration's
    /// static registries ([`Elaborated::static_fields`] and siblings),
    /// whose key is the type the member was declared in — the base
    /// declaration's name, or the extend target for an `extend T {
    /// static ... }` member, so extension adds to the same store. A
    /// `when` subtype never contributes: static members are rejected
    /// inside `when` blocks at the well-formedness pass (E0304/E0310),
    /// and the synthesized views' field lists may carry the base's
    /// static flags but the view's own name is never a store key — a
    /// bare static reference from a view instance resolves through the
    /// view's base chain to the owning store. `Type::field` resolves
    /// through the same registries: the member must be declared in
    /// exactly `Type` (validated by the well-formedness pass, E0307),
    /// and the access reads/writes `statics[Type][field]`; a path may
    /// start at a static field and continue through instance fields of
    /// its value. Instances never carry static fields —
    /// [`Interp::instantiate`] skips them, so `gen` skips them and
    /// instance formatting (`print`, `to_string`) never includes them.
    statics: BTreeMap<String, BTreeMap<String, Value>>,
    /// The static members by declaring type name (from elaboration):
    /// fields, methods, events, and the static `on` blocks. The
    /// `Type::member` runtime resolution reads these; a static field's
    /// store key is the same name.
    static_fields: &'a BTreeMap<String, Vec<Field>>,
    static_methods: &'a BTreeMap<String, Vec<MethodDecl>>,
    static_events: &'a BTreeMap<String, Vec<EventDecl>>,
    static_ons: &'a BTreeMap<String, Vec<OnDecl>>,
    /// The annotation types (clause 35.2) by name with their
    /// `repeatable` flag: `new` of one is rejected (E0402) and the
    /// clause 35.4 API dispatch resolves against it.
    annotation_types: &'a BTreeMap<String, bool>,
    /// The attached annotations (clause 35.3) by annotation type name —
    /// the clause 35.4 `get_all_annotations()` reads this registry.
    attached_annotations: &'a BTreeMap<String, Vec<crate::elab::AttachedAnnotation>>,
    /// The type whose static method is currently executing (T2.2):
    /// bare static-field references inside a static method resolve
    /// against it (`me` does not exist there). Static calls use Type::name.
    static_context: Option<String>,
    /// The declared type expected of the expression currently being
    /// evaluated, when the evaluation site knows one: the declared type
    /// of a `var`/assignment target or of the call argument's parameter.
    /// An untyped `evaluate { ... }` block (4.17.7) takes its result
    /// type from it; every site sets it immediately before its eval call
    /// and restores it afterwards.
    expected_type: Option<TypeExpr>,
    /// Field init-value evaluation failures (clause 6.9.1/6.9.4) that
    /// surfaced where no diagnostic can propagate — instance creation
    /// returns an index, not a `Result`. Drained into the run's
    /// diagnostics; the affected fields keep their type default.
    pending_diagnostics: Vec<ExecError>,
    /// Type-level port bindings from `keep bind(p, q)` constraints
    /// (9.13): type name → the (port, port) edges among the type's own
    /// ports. Every instance of the type carries the same edges between
    /// its own ports.
    type_port_binds: BTreeMap<String, Vec<(String, String)>>,
    /// Type-level `keep bind(p, empty)` spellings (9.13): ports bound to
    /// nothing on purpose — `is_connected()` is FALSE for them even when
    /// an HDL path exists.
    type_port_unbound: BTreeMap<String, Vec<String>>,
    /// The dynamic disconnect state: ports that lost their bindings to
    /// `disconnect()` / `disconnect_bound_set()` (9.13) since run start,
    /// as (instance, port) pairs.
    disconnected_ports: BTreeSet<(usize, String)>,
    /// Procedural port bindings made by `do_bind_unit()` (9.13.5,
    /// LANG-14): undirected (instance, port) pairs, possibly across
    /// instances. `disconnect()` drops the edges that touch its port.
    unit_port_binds: Vec<((usize, String), (usize, String))>,
    /// Whether the generate phases have completed (`post_generate()`
    /// has run): `covers.sample_cg()` is not permitted before it
    /// (14.8.2.10).
    post_generate_done: bool,
    /// TRUE while the `connect_ports()` sub-phase pass runs (9.13.3):
    /// `do_bind()`, `do_bind_unit()` and `remap_hdl_path()` are legal
    /// only inside it (`E0420` elsewhere).
    in_connect_ports: bool,
    /// TRUE while the run-phase scheduler loop runs: `rerun()`
    /// (28.3.5.1) is legal only then (`E0420` elsewhere).
    in_run_phase: bool,
    /// Instances whose `rerun()` is pending, in call order: at the end
    /// of the current tick their coroutines are removed and `quit()`
    /// runs; at the start of the next cycle `run()` runs again.
    pending_reruns: Vec<usize>,
    /// The last overall coverage grade computed by
    /// `covers.compute_overall_grade()` (14.9.6), read back by
    /// `covers.get_overall_grade()`.
    overall_grade: Option<f64>,
    /// The table read-cache (32.3, T9.3): a table read from a file is
    /// cached and read-only — one shared value per (file, tag), so
    /// modifying it is the copy-first runtime error. Keyed by the
    /// resolved path and the tag.
    table_cache: BTreeMap<(String, String), Rc<RefCell<crate::tables::TableValue>>>,
}

/// How many `wait` statements and scheduler cycles one run may consume
/// (the runaway-TCM guard; every suspension cycle in the clause 13.2.2
/// scheduler draws from the same budget).
const WAIT_BUDGET: u64 = 5_000;

/// How many cycles one temporal `wait` may stay unsatisfied before it
/// reports `E0409` — the temporal twin of the runaway guard, bounded
/// low because the success scan walks the whole log each cycle.
const TEMPORAL_WAIT_CYCLES: u64 = 1_000;

/// The instance-iterator walk's descent cap (32.2, T11.2) — the same
/// shape as the phase-method field tree's cap: hitting it means a
/// cyclic field structure, and that branch stops descending.
const INSTANCE_WALK_MAX_DEPTH: u32 = 64;

/// The nested-list index chain a single iterator path step records at
/// most (`grid[0][2]` chains) — a list stored inside itself cannot
/// extend a chain forever.
const INSTANCE_WALK_MAX_INDICES: usize = 16;

/// The argument-count ceiling a stub entry without a plan-stated
/// signature claims: no signature is asserted for a name whose clause
/// this stage does not model, so any practical argument count reaches
/// the E0419 message instead of an invented arity check.
const MAX_STUB_ARGS: usize = usize::MAX;

/// The enum type name carried by the predefined `TEST_DONE` value.
const OBJECTION_KIND: &str = "objection_kind";

/// The enum type name carried by the predefined check-effect values.
const CHECK_EFFECT: &str = "check_effect";

/// The predefined check-effect names (16.3.6) that evaluate to
/// [`CHECK_EFFECT`] values when no declared enumerand shadows them.
const CHECK_EFFECT_NAMES: &[&str] = &[
    "ERROR",
    "ERROR_CONTINUE",
    "ERROR_BREAK_RUN",
    "ERROR_AUTOMATIC",
    "WARNING",
    "IGNORE",
];

/// The modeled check effects (see `call_set_check`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckEffect {
    Error,
    ErrorContinue,
    ErrorBreakRun,
    Warning,
    Ignore,
}

/// One `set_check` (`by_name == false`, message match) or
/// `set_check_by_name` rule.
#[derive(Debug, Clone)]
struct CheckRule {
    by_name: bool,
    pattern: String,
    effect: CheckEffect,
    root: Option<usize>,
}

/// The failing check whose else body is running.
#[derive(Debug, Clone)]
struct ActiveCheck {
    name: Option<String>,
    reported: bool,
}

/// A permanently atomic region (EX-04): generation, coverage observation
/// and check/rule failure actions take effect within one scheduler state.
/// No continuation exists for them, so a synchronization action reached
/// inside one (directly or through a called method) is `E0425` instead of
/// the inline cycle spin other atomic regions keep. The spin would advance
/// time mid-observation or mid-failure while the caller's turn never
/// yields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AtomicBoundary {
    /// `gen` actions, the implicit root generation and the 9.13
    /// generation sub-phase hooks (constraints, `pre_generate()`,
    /// `post_generate()`).
    Generation,
    /// Cover-group item, filter, `ignore`/`illegal` and derived-item
    /// expressions (clause 14).
    CoverageObservation,
    /// The `else` body of a failing `check that` (16.3.2.1).
    CheckFailure,
    /// The `else` body of a failed `expect`/`assume` rule (11.4).
    RuleFailure,
}

impl AtomicBoundary {
    fn describe(self) -> &'static str {
        match self {
            AtomicBoundary::Generation => "generation (clause 10)",
            AtomicBoundary::CoverageObservation => "coverage observation (clause 14)",
            AtomicBoundary::CheckFailure => "a 'check that' failure action (16.3.2.1)",
            AtomicBoundary::RuleFailure => "an expect/assume failure action (11.4)",
        }
    }
}

/// The `set_check` message match: case-insensitive over the whole
/// string; `...` matches any characters, `*` any run of non-whitespace
/// characters, everything else matches itself.
fn check_message_matches(pattern: &str, text: &str) -> bool {
    #[derive(Clone, Copy)]
    enum Piece {
        Char(char),
        Any,
        Word,
    }
    let lowered = pattern.to_lowercase();
    let mut pieces = Vec::new();
    let mut rest = lowered.as_str();
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("...") {
            pieces.push(Piece::Any);
            rest = after;
        } else {
            pieces.push(if c == '*' {
                Piece::Word
            } else {
                Piece::Char(c)
            });
            rest = &rest[c.len_utf8()..];
        }
    }
    let text: Vec<char> = text.to_lowercase().chars().collect();
    // reachable[j]: the pieces so far can consume exactly text[..j].
    let mut reachable = vec![false; text.len() + 1];
    reachable[0] = true;
    for piece in pieces {
        let mut next = vec![false; text.len() + 1];
        for start in 0..=text.len() {
            if !reachable[start] {
                continue;
            }
            match piece {
                Piece::Char(c) => {
                    if text.get(start) == Some(&c) {
                        next[start + 1] = true;
                    }
                }
                Piece::Any => next[start..].iter_mut().for_each(|slot| *slot = true),
                Piece::Word => {
                    next[start] = true;
                    let mut end = start;
                    while end < text.len() && !text[end].is_whitespace() {
                        end += 1;
                        next[end] = true;
                    }
                }
            }
        }
        reachable = next;
    }
    reachable[text.len()]
}

/// The recognised 2019 predefined-library names this stage does not
/// implement (T8): a call resolves to the table (so the parser accepts
/// it), the arity is checked where the migration plan states a
/// signature, and the call then reports `E0419` "'name()' is recognised
/// (clause X) but not implemented in this stage" at run time. A
/// user-defined method of the same name always wins — the table is
/// consulted only when nothing else resolves.
/// `(name, clause, arity (min, max))`.
const UNIMPLEMENTED_2019: &[(&str, &str, (usize, usize))] = &[
    // `rerun()` (28.3.5.1), `do_bind_unit()`, `connect()` and
    // `remap_hdl_path()` (9.13) left this table in LANG-14: see
    // `Interp::request_rerun`, `Interp::do_bind_unit` and
    // `Interp::call_port_method`.
    // 14.9.15-14.9.17 coverage-configuration calls.
    ("set_per_inst_for_struct", "14.9.15-14.9.17", (2, 2)),
    ("set_unicov_hier", "14.9.15-14.9.17", (2, 2)),
    ("set_cross_instance_collection", "14.9.15-14.9.17", (3, 3)),
    ("get_top_size_items", "14.9.15-14.9.17", (1, 1)),
    // 19.1: `swap` is a predefined pack tool name; the byte-order swap
    // itself is not implemented.
    ("swap", "19.1", (1, 1)),
    // ----------------------------------------------------------------
    // The clause 32.1 reflection catalogue (T11.1): recognised names
    // with no reflection model — the catalogue is
    // docs/REFLECTION_2019.md, the type names live in
    // builtins::RECOGNIZED_REFLECTION_TYPES. Arity is claimed only
    // where the migration plan states an argument shape; the other
    // entries accept any argument count (`(0, MAX_STUB_ARGS)` — no
    // signature is claimed for a name whose clause this stage does not
    // model). A user-defined method of the same name always wins: the
    // table is consulted only when nothing else resolves.
    // ----------------------------------------------------------------
    // 32.1.2.3 rf_object (base of rf_struct and rf_interface).
    ("is_contained_in", "32.1.2.3", (0, MAX_STUB_ARGS)),
    ("is_instance_of_me", "32.1.2.3", (0, MAX_STUB_ARGS)),
    // 32.1.2.5.2 rf_struct_member.
    ("is_static", "32.1.2.5.2", (0, MAX_STUB_ARGS)),
    // 32.1.2.5.4 rf_range_generated_field (the value forms beside the
    // implemented clause 29.13 routines rgf_was_generated /
    // rgf_get_range / rgf_was_reduced).
    ("was_generated", "32.1.2.5.4", (0, MAX_STUB_ARGS)),
    ("was_reduced", "32.1.2.5.4", (0, MAX_STUB_ARGS)),
    ("get_range", "32.1.2.5.4", (0, MAX_STUB_ARGS)),
    ("rgf_assign_value", "32.1.2.5.4", (0, MAX_STUB_ARGS)),
    ("rgf_assign_value_unsafe", "32.1.2.5.4", (0, MAX_STUB_ARGS)),
    // 32.1.2.5.8-32.1.2.5.10 the on-method descriptors.
    (
        "get_triggering_event",
        "32.1.2.5.8-32.1.2.5.10",
        (0, MAX_STUB_ARGS),
    ),
    (
        "get_triggering_event_string",
        "32.1.2.5.8-32.1.2.5.10",
        (0, MAX_STUB_ARGS),
    ),
    // 32.1.2.5.11 rf_event.
    ("on_method", "32.1.2.5.11", (0, MAX_STUB_ARGS)),
    // 32.1.2.5.13 rf_check (get_relevant_check_actions is the 2019
    // rename).
    ("get_check_actions", "32.1.2.5.13", (0, MAX_STUB_ARGS)),
    (
        "get_relevant_check_actions",
        "32.1.2.5.13",
        (0, MAX_STUB_ARGS),
    ),
    // 32.1.2.6-32.1.2.7 rf_interface / rf_interface_member /
    // rf_interface_method.
    ("get_methods", "32.1.2.6-32.1.2.7", (0, MAX_STUB_ARGS)),
    (
        "get_declared_methods",
        "32.1.2.6-32.1.2.7",
        (0, MAX_STUB_ARGS),
    ),
    ("get_method", "32.1.2.6-32.1.2.7", (0, MAX_STUB_ARGS)),
    (
        "get_base_interfaces",
        "32.1.2.6-32.1.2.7",
        (0, MAX_STUB_ARGS),
    ),
    (
        "get_direct_sub_interfaces",
        "32.1.2.6-32.1.2.7",
        (0, MAX_STUB_ARGS),
    ),
    (
        "get_all_sub_interfaces",
        "32.1.2.6-32.1.2.7",
        (0, MAX_STUB_ARGS),
    ),
    ("get_implementors", "32.1.2.6-32.1.2.7", (0, MAX_STUB_ARGS)),
    (
        "get_declaring_interface",
        "32.1.2.6-32.1.2.7",
        (0, MAX_STUB_ARGS),
    ),
    ("get_result_type", "32.1.2.6-32.1.2.7", (0, MAX_STUB_ARGS)),
    ("get_parameters", "32.1.2.6-32.1.2.7", (0, MAX_STUB_ARGS)),
    (
        "get_implementing_methods",
        "32.1.2.6-32.1.2.7",
        (0, MAX_STUB_ARGS),
    ),
    ("invoke", "32.1.2.6-32.1.2.7", (0, MAX_STUB_ARGS)),
    ("invoke_unsafe", "32.1.2.6-32.1.2.7", (0, MAX_STUB_ARGS)),
    // 32.1.2.8.5 rf_like_struct.
    ("get_interfaces", "32.1.2.8.5", (0, MAX_STUB_ARGS)),
    // 32.1.2.10 rf_scalar / rf_numeric / rf_custom_numeric (the
    // set-of-values queries moved from rf_numeric to rf_scalar in
    // 2019; the clause 5.10.5/5.10.6 routines stay implemented).
    ("get_set_of_values", "32.1.2.10", (0, MAX_STUB_ARGS)),
    ("get_full_set_of_values", "32.1.2.10", (0, MAX_STUB_ARGS)),
    ("get_bit_size_modified", "32.1.2.10", (1, 1)),
    ("get_range_string", "32.1.2.10", (0, MAX_STUB_ARGS)),
    ("is_longint", "32.1.2.10", (0, MAX_STUB_ARGS)),
    ("get_implementing_struct", "32.1.2.10", (0, MAX_STUB_ARGS)),
    // 32.1.2.14 the template family's value/parameter queries.
    ("get_type", "32.1.2.14", (0, MAX_STUB_ARGS)),
    ("get_template_parameter", "32.1.2.14", (0, MAX_STUB_ARGS)),
    ("get_value", "32.1.2.14", (0, MAX_STUB_ARGS)),
    // 32.1.2.17 rf_manager queries (the bare-call spellings route
    // through call_builtin; the member-call form lands here too).
    (
        "get_annotation_type_by_name",
        "32.1.2.17",
        (0, MAX_STUB_ARGS),
    ),
    ("get_template_type_by_name", "32.1.2.17", (0, MAX_STUB_ARGS)),
    ("get_template_by_name", "32.1.2.17", (0, MAX_STUB_ARGS)),
    (
        "get_template_interface_by_name",
        "32.1.2.17",
        (0, MAX_STUB_ARGS),
    ),
    ("get_user_template_types", "32.1.2.17", (0, MAX_STUB_ARGS)),
    ("get_user_templates", "32.1.2.17", (0, MAX_STUB_ARGS)),
    // 32.1.3 definition elements, layers, modules.
    ("get_source_lines_count", "32.1.3", (0, MAX_STUB_ARGS)),
    ("get_added_interfaces", "32.1.3", (0, MAX_STUB_ARGS)),
    ("get_exact_subtype", "32.1.3", (0, MAX_STUB_ARGS)),
    ("get_instance_layers", "32.1.3", (0, MAX_STUB_ARGS)),
    ("get_layers", "32.1.3", (0, MAX_STUB_ARGS)),
    ("get_template_layer", "32.1.3", (0, MAX_STUB_ARGS)),
    ("get_actual_importer", "32.1.3", (0, MAX_STUB_ARGS)),
    ("is_top_module", "32.1.3", (0, MAX_STUB_ARGS)),
    ("get_full_file_name", "32.1.3", (0, MAX_STUB_ARGS)),
    ("get_file_age", "32.1.3", (0, MAX_STUB_ARGS)),
    // 32.1.4 value and manager utilities.
    ("value_to_type", "32.1.4", (2, 2)),
    ("eval_exp_string", "32.1.4", (1, 1)),
    ("insert_list_element", "32.1.4", (0, MAX_STUB_ARGS)),
    ("insert_list_element_unsafe", "32.1.4", (0, MAX_STUB_ARGS)),
    ("delete_list_element", "32.1.4", (0, MAX_STUB_ARGS)),
    ("delete_list_element_unsafe", "32.1.4", (0, MAX_STUB_ARGS)),
    ("get_field_of_unit_instance", "32.1.4.6", (1, 1)),
    ("get_list_indices_of_unit_instance", "32.1.4.6", (1, 1)),
    ("get_list_index_of_unit_instance", "32.1.4.6", (1, 1)),
];

/// Instantiate the built-in `sys` unit and execute its `run()` methods.
pub fn run(elaborated: &Elaborated, seed: u64) -> RunResult {
    run_with_solver(elaborated, seed, &crate::solve::Solver::Auto)
}

/// Execute with the selected solver for translated generation constraints.
/// Unsupported problems keep the ordinary runtime sampling fallback.
pub fn run_with_solver(
    elaborated: &Elaborated,
    seed: u64,
    solver: &dyn crate::solve::SolverBackend,
) -> RunResult {
    run_inner(elaborated, seed, solver, None)
}

/// [`run`] with an injected signal history standing in for the external
/// simulator: the `hdl_*` routines and the `@sim`/event-port sampling
/// read `signals` instead of a spawned `xezim` session (the simulator
/// binary is only provided in the container — tests and offline runs use
/// this seam). A `hdl_load` in the source replaces the injected source
/// with a real session.
pub fn run_with_signals(
    elaborated: &Elaborated,
    seed: u64,
    signals: crate::hdl::InjectedSignals,
) -> RunResult {
    run_inner(
        elaborated,
        seed,
        &crate::solve::Solver::Auto,
        Some(crate::hdl::SignalSource::Injected(signals)),
    )
}

fn run_inner(
    elaborated: &Elaborated,
    seed: u64,
    solver: &dyn crate::solve::SolverBackend,
    hdl: Option<crate::hdl::SignalSource>,
) -> RunResult {
    // Resolve literal defines and integer constant expressions.
    let defines: std::collections::BTreeMap<String, Value> = elaborated
        .defines
        .iter()
        .filter_map(|(name, expr)| {
            let value = match expr {
                Expr::StringLiteral { value, .. } => Some(Value::Str(unescape(value))),
                Expr::BoolLiteral { value, .. } => Some(Value::Bool(*value)),
                _ => match crate::elab::eval_const_expr(
                    expr,
                    &BTreeMap::new(),
                    &elaborated.defines,
                    0,
                ) {
                    Some(crate::elab::Const::Int(value)) => Some(Value::Int(value)),
                    _ => None,
                },
            }?;
            Some((name.clone(), value))
        })
        .collect();
    // The simulator-side event triggers: the `rise/fall/change(HDL
    // expression) @sim` shapes (11.1.4.2) that the run loop samples each
    // virtual cycle.
    let sim_triggers: Vec<SimTrigger> = elaborated
        .types
        .iter()
        .flat_map(|ty| {
            let inherited = ty
                .base
                .as_deref()
                .and_then(|name| elaborated.types.iter().find(|parent| parent.name == name))
                .map_or(0, |parent| parent.events.len());
            ty.events
                .iter()
                .enumerate()
                .filter_map(move |(position, event)| {
                    let trigger = event.trigger.as_ref()?;
                    // Only the single-item edge shapes are wired: multi-item
                    // triggers, `cycle`, grouped guards and `true(exp)`
                    // samples would need the temporal engine at the sampling
                    // point (documented v1 limit).
                    if trigger.cycle || trigger.group_op.is_some() || trigger.items.len() != 1 {
                        return None;
                    }
                    let item = &trigger.items[0];
                    // `@sim` is the simulation tick the virtual cycles stand
                    // in for; other sampling events are not wired here.
                    if item.path.as_slice() != ["sim"] {
                        return None;
                    }
                    let routine = item.routine.as_deref()?;
                    if !matches!(routine, "rise" | "fall" | "change") {
                        return None;
                    }
                    Some(SimTrigger {
                        type_name: ty.name.clone(),
                        event_name: event.name.clone(),
                        routine: routine.to_owned(),
                        condition: item.condition.clone()?,
                        span: event.span,
                        subtype_local: !ty.when_of.is_empty() && position >= inherited,
                    })
                })
        })
        .collect();
    let mut interp = Interp {
        types: elaborated.types.as_slice(),
        subtype_ranges: &elaborated.subtype_ranges,
        instances: Vec::new(),
        rng: Rng::new(seed),
        seed,
        solve_calls: std::cell::Cell::new(0),
        solver,
        output: String::new(),
        depth: 0,
        hdl,
        cycle: 0,
        wait_budget: WAIT_BUDGET,
        emitted: std::collections::BTreeSet::new(),
        sim_triggers,
        sim_prev: BTreeMap::new(),
        sim_trigger_prev: BTreeMap::new(),
        port_edges: collect_port_edge_attributes(elaborated),
        temporal_log: Vec::new(),
        shadow_timelines: {
            let mut timelines = crate::timeline::TimelineSet::new();
            timelines.create(crate::timeline::TimelineKind::GlobalCycle);
            timelines
        },
        shadow_event_timelines: BTreeMap::new(),
        shadow_occurrences: 0,
        instance_rules: Vec::new(),
        next_rule_instance: 0,
        active_subtype_rules: BTreeMap::new(),
        rules_enabled: false,
        sampling_temporal: false,
        temporal_wait_contexts: BTreeMap::new(),
        next_temporal_context: 1u64 << 32,
        temporal_edges: Vec::new(),
        temporal_wait_sampling: BTreeMap::new(),
        coroutines: Vec::new(),
        method_layers: &elaborated.method_layers,
        tracing: false,
        atomic_depth: 0,
        exec_context: Vec::new(),
        evaluations: Vec::new(),
        pending_suspension: None,
        pending_wake_sync: None,
        current_coroutine_id: None,
        next_coroutine_id: 0,
        resume_wait_start: None,
        coverage: crate::coverage::build(elaborated),
        coverage_config: crate::coverage::CoverageConfig {
            mode: false,
            ..Default::default()
        },
        evaluating_coverage: false,
        coverage_was_enabled: false,
        coverage_illegal_pending: Vec::new(),
        print_radix: PrintRadix::Dec,
        memory_gc_threshold: None,
        active_print_radix: None,
        stop_requested: false,
        dut_errors: 0,
        dut_warnings: 0,
        check_rules: Vec::new(),
        active_check: None,
        atomic_boundaries: Vec::new(),
        test_done_objections: 0,
        objections_ended: false,
        log_flushes: Vec::new(),
        defines,
        match_captures: Vec::new(),
        define_expressions: &elaborated.defines,
        statics: BTreeMap::new(),
        static_fields: &elaborated.static_fields,
        static_methods: &elaborated.static_methods,
        static_events: &elaborated.static_events,
        static_ons: &elaborated.static_ons,
        annotation_types: &elaborated.annotation_types,
        attached_annotations: &elaborated.attached_annotations,
        static_context: None,
        expected_type: None,
        pending_diagnostics: Vec::new(),
        type_port_binds: collect_type_port_binds(elaborated),
        type_port_unbound: collect_type_port_unbound(elaborated),
        disconnected_ports: BTreeSet::new(),
        unit_port_binds: Vec::new(),
        post_generate_done: false,
        in_connect_ports: false,
        in_run_phase: false,
        pending_reruns: Vec::new(),
        overall_grade: None,
        table_cache: BTreeMap::new(),
    };
    // GEN-07: every parsed `keep` either participates in generation or is
    // consumed as a recorded attribute/binding; the rest report E0424
    // through the run diagnostics before any phase runs.
    let unconsumed = unconsumed_keep_forms(
        elaborated,
        &interp.type_port_binds,
        &interp.type_port_unbound,
        &interp.port_edges,
    );
    interp.pending_diagnostics.extend(unconsumed);
    // The static fields are created at declaration (clause 6.9.3):
    // every store entry exists before any instance does, initialised
    // from the init value or the type default. Init values are constant
    // expressions, so the empty-frame / no-instance context suffices;
    // an expression that cannot evaluate keeps the type default and the
    // failure is reported through the run diagnostics.
    let static_inits: Vec<(String, Field)> = elaborated
        .static_fields
        .iter()
        .flat_map(|(type_name, fields)| {
            fields
                .iter()
                .map(move |field| (type_name.clone(), field.clone()))
        })
        .collect();
    for (type_name, field) in static_inits {
        let value = match &field.init {
            Some(init) => {
                let mut frame = Frame::default();
                match interp.eval_with_hint(Some(field.ty.clone()), init, &mut frame, None) {
                    Ok(value) => value,
                    Err(diagnostic) => {
                        interp.pending_diagnostics.push(diagnostic);
                        interp.default_for(&field.ty)
                    }
                }
            }
            None => interp.default_for(&field.ty),
        };
        interp
            .statics
            .entry(type_name)
            .or_default()
            .insert(field.name, value);
    }
    let types: &[crate::elab::ElaboratedType] = interp.types;
    let Some(_) = types
        .iter()
        .find(|t| t.name == "sys" && t.kind == DeclarationKind::Unit)
    else {
        // No `sys`: a declarations-only program runs to completion with no
        // output.
        return RunResult {
            runtime_config: interp.runtime_config(),
            dut_errors: interp.dut_errors,
            dut_warnings: interp.dut_warnings,
            log_flushes: interp.log_flushes,
            output: interp.output,
            diagnostics: interp
                .pending_diagnostics
                .into_iter()
                .map(ExecError::into_diagnostic)
                .collect(),
            coverage: if interp.coverage_was_enabled {
                crate::coverage::for_report(&interp.coverage)
            } else {
                Vec::new()
            },
            shadow_timelines: interp.shadow_timelines,
        };
    };
    let sys_index = interp.instantiate("sys");
    let mut diagnostics = Vec::new();
    // Table 1's setup phase (28.3): `sys.setup()` runs before any
    // generation — the root unit's own setup blocks.
    interp.call_phase_method(sys_index, "setup", &mut diagnostics);
    // Specman generates the root unit's data fields before run() starts
    // (respecting `keep` constraints and skipping `!` fields); mirror
    // that so corpus testbenches see generated lists/scalars. Both this
    // and the sequence start happen even when no explicit run() exists.
    let generated = interp.within_boundary(AtomicBoundary::Generation, |interp| {
        interp.gen_object(sys_index, &[])
    });
    if let Err(diagnostic) = generated {
        interp
            .output
            .push_str(&format!("implicit gen: {}\n", diagnostic.render()));
    }
    // The generation sub-phases of 9.13: after the tree is generated,
    // `pre_generate()` and `post_generate()` run over the field tree
    // (depth-first, field order), then the three binding passes
    // `connect_pointers()` (9.13.2), `connect_ports()` (9.13.3 — the
    // only sub-phase `do_bind()` may run in) and `check_generation()`
    // (9.13.4).
    interp.within_boundary(AtomicBoundary::Generation, |interp| {
        interp.run_phase_on_tree(sys_index, "pre_generate", &mut diagnostics);
        interp.run_phase_on_tree(sys_index, "post_generate", &mut diagnostics);
    });
    interp.post_generate_done = true;
    interp.run_phase_on_tree(sys_index, "connect_pointers", &mut diagnostics);
    interp.in_connect_ports = true;
    interp.run_phase_on_tree(sys_index, "connect_ports", &mut diagnostics);
    interp.in_connect_ports = false;
    interp.run_phase_on_tree(sys_index, "check_generation", &mut diagnostics);
    // Start each declared sequence's MAIN body inline: Specman's
    // sequencer launches MAIN during test start; the inline subset runs
    // it synchronously with `driver` bound to the driver instance.
    let sequences: Vec<crate::elab::SequenceInfo> = elaborated.sequences.clone();
    for sequence in &sequences {
        let Some(driver_index) = interp
            .instances
            .iter()
            .position(|instance| instance.type_name == sequence.driver)
        else {
            continue;
        };
        let sequence_index = interp.instantiate(&sequence.name);
        interp.instances[sequence_index].set("driver", Value::Object(driver_index));
        let types: &[crate::elab::ElaboratedType] = interp.types;
        if resolve_method_blocks(types, &sequence.name, "body", origin_span()).is_err() {
            continue;
        }
        let program =
            crate::methods::Program::instance(types, interp.method_layers, &sequence.name, "body");
        let mut locals = BTreeMap::new();
        locals.insert("driver".to_owned(), Value::Object(driver_index));
        interp.atomic_depth += 1;
        let outcome = interp.execute_atomic_method(
            &program,
            Vec::new(),
            Some(sequence_index),
            origin_span(),
            Some(&locals),
        );
        interp.atomic_depth -= 1;
        if let Err(diagnostic) = outcome {
            interp.output.push_str(&format!(
                "sequence {}: {}\n",
                sequence.name,
                diagnostic.render()
            ));
        }
    }
    // Clause 13.2.2 scheduler: the run() bodies run as the main
    // coroutine; every `start`ed TCM joins the queue with an implicit
    // sync cycle before it commences (a TCM declared `@event` with a
    // declared sampling event waits for that event's occurrence instead
    // — 17.1.2). Round-robin turns run atomically
    // from one synchronization action to the next; when no coroutine is
    // eligible, one cycle passes.
    interp.push_main_coroutine(sys_index);
    // Cycle 0's sample only establishes the monitored values' baseline —
    // no previous value, so no edge can fire on it.
    interp.sample_sim_events();
    // The clause 11.4 live monitoring: one pass per scheduler cycle
    // boundary, over every not-yet-fired rule.
    interp.rules_enabled = true;
    interp.refresh_instance_rules();
    // The last TEST_DONE objection dropped ends the scheduling: the
    // remaining TCMs are not resumed, the post-run phases still run.
    // A pending `rerun()` keeps the loop alive past an empty queue: the
    // idle branch below ends the tick and reactivates the instance.
    interp.in_run_phase = true;
    while (!interp.coroutines.is_empty() || !interp.pending_reruns.is_empty())
        && !interp.stop_requested
        && !interp.objections_ended
    {
        // The clause 33 wake pass: a blocking call parked a coroutine on
        // a sync object; service the oldest waiter whose condition
        // holds, before the turn pick — a resource produced in one
        // coroutine's turn reaches its blocked consumer in this same
        // scheduling round.
        interp.service_sync_waiters();
        let Some(index) = interp.coroutines.iter().position(|c| {
            c.eligible_at_cycle <= interp.cycle && c.wake_event.is_none() && c.wake_sync.is_none()
        }) else {
            // Nobody eligible: suspended coroutines wait for the next
            // occurrence of their sampling event — one cycle passes.
            if interp.wait_budget == 0 {
                diagnostics.push(interp.error(
                    "E0409",
                    format!("cycle budget exceeded at cycle {}", interp.cycle),
                    origin_span(),
                ));
                break;
            }
            interp.wait_budget -= 1;
            // 28.3.5.1: the tick ends, so every pending `rerun()` target
            // is deactivated (its coroutines removed, `quit()` run).
            let reruns = std::mem::take(&mut interp.pending_reruns);
            for &index in &reruns {
                interp.deactivate_for_rerun(index, &mut diagnostics);
            }
            interp.advance_temporal_cycles(1);
            // The virtual cycle advanced: sample the simulator-side
            // triggers (11.1.4.2). A fire feeds the temporal log, runs
            // the event's `on` blocks and wakes TCMs parked on it.
            interp.sample_sim_events();
            // The next cycle starts: the rerun targets are reactivated:
            // sys's `run()` plan becomes a fresh main coroutine, any
            // other instance's `run()` blocks are called.
            for index in reruns {
                if interp.stop_requested {
                    break;
                }
                if index == sys_index {
                    interp.push_main_coroutine(sys_index);
                    if let Some(main) = interp.coroutines.last_mut() {
                        main.eligible_at_cycle = interp.cycle;
                    }
                } else {
                    interp.call_phase_method(index, "run", &mut diagnostics);
                }
            }
            // The clause 11.4 monitoring: a rule that has become
            // unsatisfiable over the log prefix fires here — the failure
            // is reported (else body runs, DUT error counted) at the
            // cycle it became certain, not deferred to quit.
            check_expect_rules(&mut interp, false);
            let mut expired = Vec::new();
            for (position, co) in interp.coroutines.iter_mut().enumerate() {
                if co.suspended_temporal {
                    co.temporal_waited += 1;
                    if co.temporal_waited > TEMPORAL_WAIT_CYCLES {
                        expired.push(position);
                    }
                }
            }
            for position in expired.into_iter().rev() {
                let co = interp.coroutines.remove(position);
                interp.retire_temporal_waits(co.id);
                diagnostics.push(interp.error(
                    "E0409",
                    format!(
                        "temporal wait unsatisfied after {} cycles at cycle {}",
                        co.temporal_waited, interp.cycle
                    ),
                    co.span,
                ));
            }
            continue;
        };
        let mut co = interp.coroutines.remove(index);
        interp.tracing = true;
        interp.exec_context.clear();
        interp.pending_wake_sync = None;
        interp.current_coroutine_id = Some(co.id);
        let previous_wait = (co.suspended_temporal, co.span, co.wait_start);
        interp.resume_wait_start = co.wait_start.take();
        let name = match &co.kind {
            CoroutineKind::Main { .. } => "run".to_owned(),
            CoroutineKind::Tcm { method, .. } => method.clone(),
        };
        let outcome = interp.run_coroutine_turn(&mut co);
        interp.tracing = false;
        interp.exec_context.clear();
        interp.pending_wake_sync = None;
        interp.current_coroutine_id = None;
        interp.resume_wait_start = None;
        match outcome {
            TurnOutcome::Complete => interp.retire_temporal_waits(co.id),
            TurnOutcome::Suspended => {
                // Rechecking the same wait must not restart its age guard.
                // A later wait gets its own span/start and a fresh budget.
                if !co.suspended_temporal
                    || previous_wait != (co.suspended_temporal, co.span, co.wait_start)
                {
                    co.temporal_waited = 0;
                }
                interp.coroutines.push(co);
            }
            TurnOutcome::Error(diagnostic) => {
                interp.retire_temporal_waits(co.id);
                if matches!(co.kind, CoroutineKind::Main { .. }) {
                    diagnostics.push(diagnostic);
                    break;
                }
                interp
                    .output
                    .push_str(&format!("tcm {name}: {}\n", diagnostic.render()));
            }
        }
    }
    // A rerun still pending when the run ends (stop_run(), the last
    // objection dropped) has no next cycle to reactivate in.
    interp.in_run_phase = false;
    interp.pending_reruns.clear();
    // The Table 1 run phase on the rest of the field tree: sys's own
    // run() blocks ran as the main coroutine above; after the scheduler
    // drains, run() is called on every other live instance, depth-first
    // in field order (28.3). The extract, check and finalize phases
    // follow the same order. A `stop_run()` skips the remaining phases.
    if !interp.stop_requested {
        for index in interp.field_tree(sys_index).into_iter().skip(1) {
            interp.call_phase_method(index, "run", &mut diagnostics);
        }
        // The extract phase (28.3.3.6).
        interp.run_phase_on_tree(sys_index, "extract", &mut diagnostics);
        // The check phase (28.3.3.7): the per-struct check() hooks, then
        // the expect/assume rules re-check at quit for anything the live
        // monitoring did not already fire.
        interp.run_phase_on_tree(sys_index, "check", &mut diagnostics);
    }
    interp.flush_coverage_illegal();
    // 11.4: the quit-time re-check of the rules the live passes did not
    // already fire — the streaming monitors consume any log growth since
    // the last boundary and report their end-of-run verdicts (12.3.3:
    // the obligation windows exhaust when the run ends — the earliest
    // sound closure point).
    interp.sample_rule_values();
    check_expect_rules(&mut interp, true);
    // The finalize phase (28.3.3.8): `quit()` then `finalize()` on every
    // live instance, depth-first, sys first.
    if !interp.stop_requested {
        for index in interp.field_tree(sys_index) {
            interp.call_phase_method(index, "quit", &mut diagnostics);
            interp.call_phase_method(index, "finalize", &mut diagnostics);
        }
    }
    interp.flush_coverage_illegal();
    // Specman closes every run with a DUT-error count; mirror it.
    if interp.dut_warnings > 0 {
        interp.output.push_str(&format!(
            "Checking is complete - {} DUT error(s), {} DUT warning(s).\n",
            interp.dut_errors, interp.dut_warnings
        ));
    } else if interp.dut_errors > 0 {
        interp.output.push_str(&format!(
            "Checking is complete - {} DUT error(s).\n",
            interp.dut_errors
        ));
    }
    interp.prepare_coverage_instances(true);
    interp.refresh_coverage_effects();
    // Field init-value failures collected during instance creation
    // (clause 6.9.1/6.9.4) join the run's diagnostics.
    diagnostics.append(&mut interp.pending_diagnostics);
    RunResult {
        runtime_config: interp.runtime_config(),
        dut_errors: interp.dut_errors,
        dut_warnings: interp.dut_warnings,
        log_flushes: interp.log_flushes,
        output: interp.output,
        diagnostics: diagnostics
            .into_iter()
            .map(ExecError::into_diagnostic)
            .collect(),
        coverage: if interp.coverage_was_enabled {
            crate::coverage::for_report(&interp.coverage)
        } else {
            Vec::new()
        },
        shadow_timelines: interp.shadow_timelines,
    }
}

fn origin() -> Position {
    Position {
        byte: 0,
        line: 1,
        column: 1,
    }
}

/// The clause 11.4 live monitoring pass: for every not-yet-fired
/// expect/assume rule, use its recorded propositions and bounds to
/// check whether the rule has failed over the log so
/// far ("all possibilities to satisfy it are exhausted", 12.3.3). The
/// pass that first sees the failure fires the rule: the `else` body
/// runs (or the failure itself is the check error, 11.4) and the rule
/// retires — it is not re-checked. A rule whose TE cannot be evaluated
/// over the log reports the gap honestly and retires too, so the live
/// pass never spams.
fn check_expect_rules(interp: &mut Interp, at_quit: bool) {
    interp.refresh_instance_rules();
    for context in 0..interp.instance_rules.len() {
        if interp.instance_rules[context].retired || interp.stop_requested {
            continue;
        }
        let callbacks = historical_temporal_callbacks(context as u64);
        let end = if at_quit {
            interp.temporal_log.len()
        } else {
            (interp.cycle as usize).min(interp.temporal_log.len())
        };
        let rule = &mut interp.instance_rules[context];
        let end = rule.end.map_or(end, |closed| end.min(closed));
        let start = rule.start.min(end);
        let verdict = rule
            .monitor
            .observe(&interp.temporal_log[start..end], &callbacks);
        let kind = format!("{:?}", rule.declaration.kind).to_lowercase();
        match verdict {
            Ok(failed) => {
                if failed || (at_quit && rule.end.is_none() && rule.monitor.failed_at_end()) {
                    rule.retired = true;
                    let owner = rule.owner;
                    let declaration = rule.declaration.clone();
                    let view = rule.view.clone();
                    fire_expect_rule(interp, &declaration, &kind, owner, view);
                } else if rule.end == Some(end) {
                    rule.retired = true;
                }
            }
            Err(err) => {
                rule.retired = true;
                interp.output.push_str(&format!(
                    "{kind} rule cannot be evaluated over the run: {err:?}\n"
                ));
            }
        }
    }
}

/// Fire one expect/assume rule's failure: the `else` body runs on the
/// declaring instance (or, without an else body, the failure is the check
/// error, 11.4).
fn fire_expect_rule(
    interp: &mut Interp,
    expect_rule: &crate::ast::ExpectDecl,
    kind: &str,
    owner: usize,
    view: Option<String>,
) {
    if expect_rule.else_body.is_empty() {
        // No `dut_error` clause: the failure itself is the check error
        // (11.4 — the tool prints the rule).
        interp.dut_errors += 1;
        interp.output.push_str(&format!(
            "{kind} rule failed: temporal property not satisfied, no else body\n"
        ));
    } else {
        let mut frame = Frame {
            method_owner: view,
            ..Frame::default()
        };
        // The failure action is permanently atomic (EX-04): it runs at
        // the rule's verdict, outside any coroutine. A `dut_error` in the
        // body reports the failure; tracking it as the active check lets
        // a body that aborts before reporting still count the failure
        // instead of dropping it.
        let outer = interp.active_check.replace(ActiveCheck {
            name: None,
            reported: false,
        });
        let result = interp.within_boundary(AtomicBoundary::RuleFailure, |interp| {
            interp.exec_block(&expect_rule.else_body, &mut frame, Some(owner))
        });
        let reported =
            std::mem::replace(&mut interp.active_check, outer).is_some_and(|check| check.reported);
        if let Err(diagnostic) = result {
            interp
                .output
                .push_str(&format!("{kind} rule else body: {}\n", diagnostic.render()));
            if !reported {
                interp.dut_errors += 1;
                interp.output.push_str(&format!(
                    "{kind} rule failed: temporal property not satisfied, else body aborted before reporting\n"
                ));
            }
        }
    }
}

/// Internal physical event identity. The prefix cannot be an e identifier.
fn instance_event_key(owner: usize, name: &str) -> String {
    format!("#{owner}::{name}")
}

fn origin_span() -> crate::ast::Span {
    (origin(), origin())
}

enum JointFieldKind {
    Integer,
    Boolean,
    ListLength(TypeExpr),
    ListSelection,
    ListElement { position: usize, boolean: bool },
}

impl<'a> Interp<'a> {
    /// The struct/unit instances of the field tree under `root`, in
    /// depth-first field order — the order the Table 1 phase methods
    /// (28.3: `setup`, `run`, `extract`, `check`, `quit`, `finalize`)
    /// and the generation sub-phases (9.13) are called: the root first,
    /// then each instance-typed field's own tree in declaration order,
    /// list items flattened in index order, NULL fields skipped.
    /// Struct instances created outside the field tree (a local `var`
    /// initialized with `gen` or `new`) are not part of it.
    fn field_tree(&self, root: usize) -> Vec<usize> {
        let mut order = Vec::new();
        let mut visited = BTreeSet::new();
        self.collect_field_tree(root, &mut order, &mut visited, 0);
        order
    }

    fn collect_field_tree(
        &self,
        index: usize,
        order: &mut Vec<usize>,
        visited: &mut BTreeSet<usize>,
        depth: u32,
    ) {
        if depth > 64 || !visited.insert(index) {
            return;
        }
        order.push(index);
        // Snapshot the field values: the walk never holds a borrow (a
        // list's shared storage may be mutated inside a deeper visit).
        for (_, value) in self.active_instance_fields(index) {
            match value {
                Value::Object(child) => {
                    self.collect_field_tree(child, order, visited, depth + 1);
                }
                Value::List(list) => {
                    let items = list.items.borrow().clone();
                    for item in items {
                        if let Value::Object(child) = item {
                            self.collect_field_tree(child, order, visited, depth + 1);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Call one Table 1 phase method (28.3) or generation sub-phase
    /// (9.13) on every field-tree instance under `root`, in the same
    /// depth-first field order as `run()`. A type that does not define
    /// the method contributes nothing — all the hooks are initially
    /// empty (any struct may declare or extend them); a run-time error
    /// inside a hook is reported and the phase continues with the next
    /// instance.
    fn run_phase_on_tree(&mut self, root: usize, name: &str, diagnostics: &mut Vec<ExecError>) {
        for index in self.field_tree(root) {
            self.call_phase_method(index, name, diagnostics);
        }
    }

    /// Queue sys's composed `run()` plan as the main coroutine (13.2.2):
    /// once at run start, and again when `sys.rerun()` reactivates it.
    fn push_main_coroutine(&mut self, sys_index: usize) {
        self.coroutines.push(Coroutine {
            kind: CoroutineKind::Main {
                instance: sys_index,
                progress: crate::methods::Progress::new(Vec::new()),
            },
            id: self.next_coroutine_id,
            path: Vec::new(),
            frame: Frame::default(),
            me: Some(sys_index),
            eligible_at_cycle: 0,
            wake_event: None,
            wake_sync: None,
            suspended_temporal: false,
            temporal_waited: 0,
            span: origin_span(),
            wait_start: None,
        });
        self.next_coroutine_id += 1;
    }

    /// The deactivation half of `rerun()` (28.3.5.1), at the end of the
    /// tick: every coroutine running on the instance (sys's main `run()`
    /// plan, the TCMs started on it) is removed with its temporal waits
    /// and its place in a clause 33 wait queue, then the instance's
    /// `quit()` blocks run. A locker held by a removed coroutine stays
    /// held (no holder-to-locker index exists).
    fn deactivate_for_rerun(&mut self, index: usize, diagnostics: &mut Vec<ExecError>) {
        let mut position = 0;
        while position < self.coroutines.len() {
            if self.coroutines[position].me != Some(index) {
                position += 1;
                continue;
            }
            let co = self.coroutines.remove(position);
            if let Some((sync, serial)) = &co.wake_sync {
                sync.borrow_mut()
                    .waiters
                    .retain(|(waiting, _)| waiting != serial);
            }
            self.retire_temporal_waits(co.id);
        }
        self.call_phase_method(index, "quit", diagnostics);
    }

    /// Run every composed block of the phase method `name` on one
    /// instance, if the instance's type defines any.
    fn call_phase_method(&mut self, index: usize, name: &str, diagnostics: &mut Vec<ExecError>) {
        let type_name = self.instances[index].type_name.clone();
        let defined = resolve_method_blocks(self.types, &type_name, name, origin_span()).is_ok();
        if !defined {
            return;
        }
        if let Err(diagnostic) = self.call_method(index, name, Vec::new(), origin_span()) {
            diagnostics.push(diagnostic);
        }
    }
}

/// The type-level `keep bind(p, q)` port-port bindings (9.13): type
/// name → (port, port) edges between the type's own ports, read from
/// the recorded bind constraints (`bind(a, b)` calls where both
/// operands name ports of the same declaration). Every instance of the
/// type carries the same edges between its own ports.
fn collect_type_port_binds(elaborated: &Elaborated) -> BTreeMap<String, Vec<(String, String)>> {
    let mut binds: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for ty in &elaborated.types {
        let port_names: BTreeSet<&str> = ty.ports.iter().map(|p| p.name.as_str()).collect();
        for constraint in &ty.constraints {
            if !constraint.is_bind {
                continue;
            }
            let Expr::Call { callee, args, .. } = &constraint.expr else {
                continue;
            };
            let Expr::Ident { name, .. } = callee.as_ref() else {
                continue;
            };
            if name != "bind" || args.len() != 2 {
                continue;
            }
            let (Expr::Ident { name: first, .. }, Expr::Ident { name: second, .. }) =
                (&args[0], &args[1])
            else {
                continue;
            };
            if first == "empty"
                || second == "empty"
                || !port_names.contains(first.as_str())
                || !port_names.contains(second.as_str())
            {
                continue;
            }
            binds
                .entry(ty.name.clone())
                .or_default()
                .push((first.clone(), second.clone()));
        }
    }
    binds
}

/// The type-level `keep bind(p, empty)` spellings (9.13): ports bound
/// to nothing on purpose, per type.
fn collect_type_port_unbound(elaborated: &Elaborated) -> BTreeMap<String, Vec<String>> {
    let mut unbound: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for ty in &elaborated.types {
        let port_names: BTreeSet<&str> = ty.ports.iter().map(|p| p.name.as_str()).collect();
        for constraint in &ty.constraints {
            if !constraint.is_bind {
                continue;
            }
            let Expr::Call { callee, args, .. } = &constraint.expr else {
                continue;
            };
            let Expr::Ident { name, .. } = callee.as_ref() else {
                continue;
            };
            if name != "bind" || args.len() != 2 {
                continue;
            }
            let (Expr::Ident { name: first, .. }, Expr::Ident { name: second, .. }) =
                (&args[0], &args[1])
            else {
                continue;
            };
            if second == "empty" && port_names.contains(first.as_str()) {
                unbound
                    .entry(ty.name.clone())
                    .or_default()
                    .push(first.clone());
            }
        }
    }
    unbound
}

/// Pre-evaluated temporal propositions and bounds, keyed by expression
/// identity (see [`Interp::evaluate_temporal_exprs`]).
type TemporalValues<'te> = (
    Vec<(&'te crate::ast::Expr, Option<bool>)>,
    Vec<(&'te crate::ast::Expr, Option<i128>)>,
);

/// Resolve a method's `is also` blocks on a type, as written in the
/// elaborated member lists (base types first, then extends).
fn resolve_method_blocks<'a>(
    types: &'a [crate::elab::ElaboratedType],
    type_name: &str,
    name: &str,
    span: crate::ast::Span,
) -> Result<Vec<&'a MethodDecl>, ExecError> {
    let Some(ty) = types.iter().find(|t| t.name == type_name) else {
        return Err(ExecError::new(
            "E0401",
            format!("unknown type '{type_name}'"),
            span.0,
            span.1,
        ));
    };
    let blocks: Vec<&'a MethodDecl> = ty
        .methods
        .iter()
        .filter(|method| method.name == name)
        .collect();
    if blocks.is_empty() {
        if let Some(owner) = types.iter().find(|ty| {
            ty.methods
                .iter()
                .any(|method| method.is_static && method.name == name)
        }) {
            return Err(ExecError::new(
                "E0401",
                format!(
                    "static method '{name}' on '{}' must be called as {}::{name}",
                    owner.name, owner.name
                ),
                span.0,
                span.1,
            ));
        }
        return Err(ExecError::new(
            "E0401",
            format!("method '{name}' not found on '{type_name}'"),
            span.0,
            span.1,
        ));
    }
    Ok(blocks)
}

/// Select the recorded expression values for one rule or wait. Missing
/// historical samples do not fall back to present-day field values.
fn historical_temporal_callbacks(context: u64) -> crate::temporal::EvalCallbacks<'static> {
    crate::temporal::EvalCallbacks {
        context: Some(context),
        boolean: Box::new(|_| None),
        numeric: Box::new(|_| None),
    }
}

impl<'a> Interp<'a> {
    /// Field initializers are constant and bind through the declared type.
    fn initial_field_value(&mut self, field: &crate::ast::Field) -> Result<Value, ExecError> {
        if let Some(init) = &field.init {
            let value =
                self.eval_with_hint(Some(field.ty.clone()), init, &mut Frame::default(), None)?;
            self.bind_slot_value(value, Some(&field.ty), origin_span())
        } else {
            Ok(self.default_for(&field.ty))
        }
    }

    fn instantiate(&mut self, type_name: &str) -> usize {
        let mut fields = Vec::new();
        let mut ports = Vec::new();
        let mut when_of: Vec<(String, String)> = Vec::new();
        let types: &[crate::elab::ElaboratedType] = self.types;
        if let Some(ty) = types.iter().find(|t| t.name == type_name) {
            for field in &ty.fields {
                // A static field does not live in instances (clause
                // 6.9.3): its one shared occurrence is in the per-type
                // static store, so instance creation skips it — which
                // also keeps it out of `gen` and out of instance
                // formatting (`print`, `to_string`).
                if field.is_static {
                    continue;
                }
                // Clause 6.9.1/6.9.4: initialize before init() and retain
                // the type default if an initializer fails.
                let value = match self.initial_field_value(field) {
                    Ok(value) => value,
                    Err(diagnostic) => {
                        self.pending_diagnostics.push(diagnostic);
                        self.default_for(&field.ty)
                    }
                };
                fields.push((field.name.clone(), value));
            }
            for port in &ty.ports {
                if let Some(hdl_path) = &port.hdl_path {
                    ports.push((port.name.clone(), hdl_path.clone()));
                }
            }
            when_of = ty.when_of.clone();
        } else if let Some(base_name) = type_name.rsplit(' ').next()
            && let Some(base) = types.iter().find(|t| t.name == base_name)
        {
            // A when-qualified type spelling (`good packet`) whose exact
            // subtype view was not synthesized (no `when good packet`
            // block): the instance carries the base's fields under the
            // spelling's name (6.7). Its determinants are fixed by the
            // qualifier words at the type position that named it (see
            // [`Interp::default_for`]).
            for field in &base.fields {
                let default = self.default_for(&field.ty);
                fields.push((field.name.clone(), default));
            }
        }
        let index = self.instances.len();
        self.instances.push(ObjectInstance {
            type_name: type_name.to_owned(),
            fields,
            subtype_fields: BTreeMap::new(),
            ports,
            rgf: BTreeMap::new(),
            subtype_rgf: BTreeMap::new(),
        });
        // A subtype view instance carries its determinant values (6.7):
        // the view's (field id, value) pairs hold from instantiation on,
        // and generation never samples them (they are what the view is).
        for (id, value) in when_of {
            if let Some(v) = self.determinant_value(index, &id, &value) {
                self.instances[index].set(&id, v);
            }
        }
        // The composed `init()` blocks run at instance creation (the
        // clause 17.1 implicit call; the static-members runtime test
        // relies on it). e calls `init()` after the instance's
        // generation; this model runs it at creation — the only point
        // shared by every creation site — so a later explicit `gen` of
        // the instance can overwrite generated fields it set (a
        // documented approximation). The blocks run inline (an atomic
        // region: no suspension), with the fresh instance as `me`; a
        // composed call's first error is collected and instance creation still
        // succeeds, like a field init failure.
        if self.depth <= 100
            && resolve_method_blocks(types, type_name, "init", origin_span()).is_ok()
        {
            let saved_hint = self.expected_type.take();
            if let Err(diagnostic) = self.call_method(index, "init", Vec::new(), origin_span()) {
                self.pending_diagnostics.push(diagnostic);
            }
            self.expected_type = saved_hint;
        }
        index
    }

    /// The value a determinant field of an instance takes under a
    /// subtype view's (field id, value) pair: an enumerand of the
    /// field's type, a Boolean, or a numeric literal.
    fn determinant_value(&self, index: usize, id: &str, word: &str) -> Option<Value> {
        let type_name = self.instances[index].type_name.clone();
        let types: &[crate::elab::ElaboratedType] = self.types;
        let ty = types.iter().find(|t| t.name == type_name)?;
        let field = ty.fields.iter().find(|field| field.name == id)?;
        match &field.ty {
            TypeExpr::Scalar {
                base: ScalarBase::Bool,
                ..
            } => Some(Value::Bool(word.eq_ignore_ascii_case("true"))),
            TypeExpr::Scalar { .. } => word.parse::<i128>().ok().map(Value::Int),
            TypeExpr::Named { name, .. } => {
                let declared = types
                    .iter()
                    .find(|t| &t.name == name && t.kind == DeclarationKind::Type)?;
                // The word must be one of the type's enumerands.
                if !declared
                    .enumerals
                    .iter()
                    .any(|enumeral| enumeral.name == word)
                {
                    return None;
                }
                Some(Value::Enum {
                    type_name: name.clone(),
                    name: word.to_owned(),
                })
            }
            TypeExpr::InlineEnum { names, .. } => Some(Value::Enum {
                type_name: inline_enum_key(names),
                name: word.to_owned(),
            }),
            _ => None,
        }
    }

    fn default_for(&mut self, ty: &TypeExpr) -> Value {
        self.default_for_alias_depth(ty, 0)
    }

    fn default_for_alias_depth(&mut self, ty: &TypeExpr, alias_depth: usize) -> Value {
        if alias_depth > 64 {
            let diagnostic = self.error(
                "E0402",
                "type alias defaulting exceeds the 64-alias limit",
                ty.span(),
            );
            self.pending_diagnostics.push(diagnostic);
            return Value::Void;
        }
        match ty {
            TypeExpr::Scalar { base, .. } => match base {
                ScalarBase::Bool => Value::Bool(false),
                ScalarBase::Real => Value::Real(0.0),
                ScalarBase::String => Value::Str(String::new()),
                _ => Value::Int(0),
            },
            TypeExpr::List { element, .. } => Value::List(ListValue::new(Some(element.render()))),
            TypeExpr::Named { name, .. } if name == "set" => {
                // The set type's default is the empty set (5.2.12: `[]`).
                Value::Set(Vec::new())
            }
            TypeExpr::InlineEnum { names, .. } => {
                // The default enumerand is the first one declared.
                match names.first() {
                    Some(first) => Value::Enum {
                        type_name: inline_enum_key(names),
                        name: first.clone(),
                    },
                    None => Value::Void,
                }
            }
            TypeExpr::Named { name, .. } => {
                // The 32.3 table types have no default value: a table
                // var's default is NULL, like an interface pointer.
                if matches!(name.as_str(), "table" | "table_row" | "table_manager") {
                    return Value::Void;
                }
                // The 32.2 instance iterator and the recognised
                // reflection types (T11.1/T11.2) default to NULL too:
                // an unstarted iterator and an unmodeled rf_* value are
                // both the null reference, and a default must never
                // construct (`new` on the reflection stubs reports
                // E0419 instead).
                if name == "instance_iterator"
                    || crate::builtins::is_recognized_reflection_type(name)
                {
                    return Value::Void;
                }
                let types: &[crate::elab::ElaboratedType] = self.types;
                if let Some(t) = types.iter().find(|t| t.name == name.as_str()) {
                    // Clause 5.2.9/5.4.4.4: an interface-typed value is a
                    // pointer to an instance that implements the
                    // interface, or NULL — the default.
                    if t.kind == DeclarationKind::Interface {
                        return Value::Void;
                    }
                    // A custom numeric type defaults to a fresh value
                    // of its implementing struct, initialized by
                    // `set_initial_value()` when the struct defines it
                    // (T7.1's defaulting rule).
                    if t.kind == DeclarationKind::NumericType {
                        return self.new_custom_numeric(name, origin_span());
                    }
                    if t.kind == DeclarationKind::Type
                        && let Some(first) = t.enumerals.first()
                    {
                        return Value::Enum {
                            type_name: name.clone(),
                            name: first.name.clone(),
                        };
                    }
                }
                // Scalar/list/reference aliases default through their
                // declared representation, rather than creating an object
                // whose type happens to be the alias's name (clause 5).
                if let Some(declared) = types.iter().find(|declared| declared.name == *name)
                    && declared.kind == DeclarationKind::Type
                    && let Some(underlying) = &declared.underlying
                {
                    return self.default_for_alias_depth(underlying, alias_depth + 1);
                }
                if self.depth > 100 {
                    return Value::Void;
                }
                self.depth += 1;
                let index = self.instantiate(name);
                self.depth -= 1;
                Value::Object(index)
            }
            TypeExpr::WhenQualified { value, base, .. } => {
                // A when-qualified field carries the synthesized subtype
                // view (6.7): its when members apply for the instance.
                // Chained qualifiers resolve to the combined view name.
                let Some(view_name) = when_view_name(value, base) else {
                    return Value::Void;
                };
                if self.depth > 100 {
                    return Value::Void;
                }
                self.depth += 1;
                let index = self.instantiate(&view_name);
                self.depth -= 1;
                // A spelling whose view was not synthesized (no `when`
                // block for it) still fixes its qualifier words as
                // determinants on the base-carried instance: `good
                // packet` means the instance's `good` determinant is
                // TRUE from instantiation on (6.7).
                if !self.types.iter().any(|t| t.name == view_name) {
                    let words = when_spelling_words(value, base);
                    if let Some(base_name) = when_view_base(base) {
                        for word in words {
                            self.set_spelled_determinant(index, &base_name, &word);
                        }
                    }
                }
                Value::Object(index)
            }
            // A template reference instantiates its monomorphized view
            // (8.3), which elaboration materialized under the canonical
            // name; a formal is bound only inside a template's own
            // declaration and stays void here. A monomorphized
            // `template numeric_type` instance (8.4) defaults as the
            // custom numeric value it is (T7.1), not as its struct.
            TypeExpr::TemplateRef { name, args, .. } => {
                let instance = crate::ast::template_instance_name(name, args);
                let types: &[crate::elab::ElaboratedType] = self.types;
                if types
                    .iter()
                    .any(|t| t.name == instance && t.kind == DeclarationKind::NumericType)
                {
                    return self.new_custom_numeric(&instance, origin_span());
                }
                if self.depth > 100 {
                    return Value::Void;
                }
                self.depth += 1;
                let index = self.instantiate(&instance);
                self.depth -= 1;
                Value::Object(index)
            }
            // `typeof()`/`typeof_item()` placeholders resolve during
            // elaboration (5.9); reaching the interpreter with one means
            // the static type was undetermined — no value. A value
            // actual and a width-qualified formal are template shapes
            // that never reach the interpreter as types.
            TypeExpr::TypeOf { .. } | TypeExpr::TypeOfItem { .. } => Value::Void,
            TypeExpr::Formal { .. } | TypeExpr::FormalWidth { .. } | TypeExpr::Value { .. } => {
                Value::Void
            }
        }
    }

    /// Fix one qualifier word of a when-qualified type spelling as a
    /// determinant value on a freshly instantiated base-carried
    /// instance: a Boolean field's own name means TRUE (`good` for
    /// `TRUE'good`); otherwise the word is an enumerand of some field's
    /// type (`red` of `color`).
    fn set_spelled_determinant(&mut self, index: usize, base_name: &str, word: &str) {
        let types: &[crate::elab::ElaboratedType] = self.types;
        let Some(base) = types.iter().find(|t| t.name == base_name) else {
            return;
        };
        // Boolean field named by the word (the bare `TRUE'good` form).
        if let Some(field) = base.fields.iter().find(|field| field.name == word)
            && matches!(
                &field.ty,
                TypeExpr::Scalar {
                    base: ScalarBase::Bool,
                    ..
                }
            )
        {
            self.instances[index].set(word, Value::Bool(true));
            return;
        }
        // An enumerand of a field's declared or inline enumeral type.
        for field in &base.fields {
            let holds = match &field.ty {
                TypeExpr::Named { name, .. } => types.iter().any(|t| {
                    &t.name == name
                        && t.kind == DeclarationKind::Type
                        && t.enumerals.iter().any(|e| e.name == word)
                }),
                TypeExpr::InlineEnum { names, .. } => names.iter().any(|n| n == word),
                _ => false,
            };
            if holds {
                self.instances[index].set(
                    &field.name,
                    Value::Enum {
                        type_name: match &field.ty {
                            TypeExpr::Named { name, .. } => name.clone(),
                            TypeExpr::InlineEnum { names, .. } => inline_enum_key(names),
                            _ => unreachable!("matched above"),
                        },
                        name: word.to_owned(),
                    },
                );
                return;
            }
        }
    }

    fn exec_block(
        &mut self,
        statements: &[Stmt],
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Flow, ExecError> {
        for (index, statement) in statements.iter().enumerate() {
            self.exec_context.push(PathLevel { index, child: None });
            let flow = self.exec_statement(statement, frame, me);
            self.exec_context.pop();
            match flow? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    /// Execute a statement chain resuming at the position named by
    /// `path` (13.2.2: resumption "commences executing from the first
    /// action following the synchronization action"). The path's first
    /// level names the statement to continue at: an already-executed
    /// prefix is skipped (no replay), a level whose child is set
    /// re-enters that compound mid-flight via
    /// [`Interp::exec_statement_resumable`], and the final childless
    /// level executes its statement (a re-evaluated temporal wait, or
    /// the first action following a consumed sync). Every compound on
    /// the way keeps its context level on the stack across its whole
    /// execution — a re-suspension inside a later iteration or a fresh
    /// statement after the resumed one rebuilds the same path.
    fn exec_block_resumable(
        &mut self,
        statements: &[Stmt],
        frame: &mut Frame,
        me: Option<usize>,
        path: &[PathLevel],
    ) -> Result<Flow, ExecError> {
        if path.is_empty() {
            return self.exec_block(statements, frame, me);
        }
        let head = path[0].index;
        for (index, statement) in statements.iter().enumerate() {
            if index < head {
                // Already executed before the suspension: skipped, not
                // replayed.
                continue;
            }
            if index == head {
                let Some(child) = path[0].child.clone() else {
                    if path.len() > 1 {
                        return Err(self.error(
                            "E0402",
                            "internal: resume path continues past a leaf statement",
                            statement.span(),
                        ));
                    }
                    // The final level: the statement itself. A position
                    // past the block's end (a sync consumed by the
                    // block's last statement) falls out of the loop and
                    // reports the block complete.
                    self.exec_context.push(PathLevel { index, child: None });
                    let flow = self.exec_statement(statement, frame, me);
                    self.exec_context.pop();
                    match flow? {
                        Flow::Normal => continue,
                        other => return Ok(other),
                    }
                };
                // Mid-flight compound: resume its interior, then run
                // the statement to completion.
                self.exec_context.push(PathLevel {
                    index,
                    child: Some(child.clone()),
                });
                let flow = self.exec_statement_resumable(statement, &child, &path[1..], frame, me);
                self.exec_context.pop();
                match flow? {
                    Flow::Normal => continue,
                    other => return Ok(other),
                }
            }
            self.exec_context.push(PathLevel { index, child: None });
            let flow = self.exec_statement(statement, frame, me);
            self.exec_context.pop();
            match flow? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    /// Execute one compound statement whose interior is mid-flight at
    /// a suspension: `child` names the branch the continuation
    /// descended into, `rest` the path within it. The statement's own
    /// header actions (a condition evaluation, a scrutinee match, the
    /// loop-bound evaluation) ran before the suspension and are not
    /// replayed; the resumed body then flows into the statement's
    /// ordinary continuation, which keeps the context level on the
    /// stack so a re-suspension rebuilds the matching path.
    fn exec_statement_resumable_inner(
        &mut self,
        statement: &Stmt,
        child: &Child,
        rest: &[PathLevel],
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Flow, ExecError> {
        if rest.is_empty() {
            // A descent always carries the position it continues at
            // (the leaf level); reaching a compound without one is a
            // malformed path, not a fresh re-entry (which would replay
            // the body).
            return Err(self.error(
                "E0402",
                "internal: resume path descends without a position",
                statement.span(),
            ));
        }
        match (statement, child) {
            (Stmt::Compute { .. } | Stmt::ExprStmt { .. }, Child::Call(call)) => self
                .exec_statement_call(call.as_ref().clone(), frame, Some(rest))
                .map(|flow| match flow {
                    Flow::Return(_) => Flow::Normal,
                    other => other,
                }),
            (Stmt::While { cond, body, .. }, Child::WhileBody) => {
                let first_flow = self.exec_block_resumable(body, frame, me, rest)?;
                self.while_loop(cond, body, frame, me, first_flow)
            }
            (Stmt::RepeatUntil { body, cond, .. }, Child::RepeatBody) => {
                self.repeat_until_loop(body, cond, frame, me, Some(rest))
            }
            (
                Stmt::ForTo {
                    var, down, body, ..
                },
                Child::ForBody { counter, end },
            ) => {
                // The in-flight iteration's counter and the
                // once-evaluated end bound come from the path; the
                // frame already binds the loop's temporary (inserted
                // when the iteration started).
                let first_flow = self.exec_block_resumable(body, frame, me, rest)?;
                self.for_to_loop(
                    var,
                    *down,
                    *end,
                    body,
                    frame,
                    me,
                    *counter,
                    Some(first_flow),
                )
            }
            (
                Stmt::ForEach {
                    var,
                    index_var,
                    body,
                    ..
                },
                Child::ForeachBody { position, items },
            ) => {
                // The in-flight element's binding lives in the frame;
                // the list snapshot from loop entry rides the path.
                let binding = var.clone().unwrap_or_else(|| "it".to_owned());
                self.for_each_loop(
                    &binding,
                    index_var.as_deref(),
                    items,
                    body,
                    frame,
                    me,
                    *position,
                    Some(rest),
                )
            }
            (Stmt::If { then_body, .. }, Child::IfThen) => {
                self.exec_block_resumable(then_body, frame, me, rest)
            }
            (Stmt::If { else_body, .. }, Child::IfElse) => {
                let Some(else_body) = else_body else {
                    return Err(self.error(
                        "E0402",
                        "internal: resume path descends into a missing else body",
                        statement.span(),
                    ));
                };
                self.exec_block_resumable(else_body, frame, me, rest)
            }
            (Stmt::Case { arms, default, .. }, Child::CaseArm { index }) => {
                let body = match index {
                    Some(arm) => arms.get(*arm).map(|(_, body)| body),
                    None => default.as_ref(),
                };
                let Some(body) = body else {
                    return Err(self.error(
                        "E0402",
                        "internal: resume path descends into a missing case arm",
                        statement.span(),
                    ));
                };
                self.exec_block_resumable(body, frame, me, rest)
            }
            _ => Err(self.error(
                "E0402",
                "internal: resume path crossed a statement without a matching child",
                statement.span(),
            )),
        }
    }

    /// The shared `while` loop: `first_flow` is the outcome of an
    /// already-running iteration (a resumed body) or [`Flow::Normal`]
    /// for a fresh entry.
    fn while_loop(
        &mut self,
        cond: &Expr,
        body: &[Stmt],
        frame: &mut Frame,
        me: Option<usize>,
        first_flow: Flow,
    ) -> Result<Flow, ExecError> {
        let mut pending = first_flow;
        loop {
            match pending {
                Flow::Normal => {}
                Flow::Continue => {}
                Flow::Break => return Ok(Flow::Normal),
                other => return Ok(other),
            }
            let Value::Bool(keep) = self.eval(cond, frame, me)? else {
                return Err(self.error("E0402", "while condition must be a boolean", cond.span()));
            };
            if !keep {
                return Ok(Flow::Normal);
            }
            self.reset_evaluation_phase();
            self.set_ctx_child(Child::WhileBody);
            pending = self.exec_block(body, frame, me)?;
        }
    }

    /// The shared `repeat until` loop (20.2.3): the body executes at
    /// least once, then repeatedly until the condition is TRUE.
    /// `in_flight` is the resume path of an already-running iteration
    /// (a suspension inside the body) or `None` for a fresh entry.
    fn repeat_until_loop(
        &mut self,
        body: &[Stmt],
        cond: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
        in_flight: Option<&[PathLevel]>,
    ) -> Result<Flow, ExecError> {
        let resuming_condition = self
            .evaluations
            .last()
            .is_some_and(|state| state.repeat_condition);
        let mut pending = if resuming_condition {
            Flow::Normal
        } else {
            match in_flight {
                Some(rest) => self.exec_block_resumable(body, frame, me, rest)?,
                None => self.exec_block(body, frame, me)?,
            }
        };
        loop {
            match pending {
                Flow::Normal | Flow::Continue => {}
                Flow::Break => return Ok(Flow::Normal),
                other => return Ok(other),
            }
            if let Some(state) = self.evaluations.last_mut() {
                state.repeat_condition = true;
            }
            let Value::Bool(keep_going) = self.eval(cond, frame, me)? else {
                return Err(self.error(
                    "E0402",
                    "repeat-until condition must be a boolean",
                    cond.span(),
                ));
            };
            if keep_going {
                return Ok(Flow::Normal);
            }
            self.reset_evaluation_phase();
            self.set_ctx_child(Child::RepeatBody);
            pending = self.exec_block(body, frame, me)?;
        }
    }

    /// The shared numeric `for` loop: `i` is the next iteration's
    /// counter (the in-flight iteration's when resuming — read back
    /// from the path, never reset to the start), `first_outcome` the
    /// outcome of an already-running iteration (`None` for a fresh
    /// entry). The loop's end bound is carried, not re-evaluated, so
    /// resumption replays none of the header's actions; the temporary
    /// is bound in the frame for the body's reads.
    #[allow(clippy::too_many_arguments)]
    fn for_to_loop(
        &mut self,
        var: &str,
        down: bool,
        end: i128,
        body: &[Stmt],
        frame: &mut Frame,
        me: Option<usize>,
        mut i: i128,
        first_outcome: Option<Flow>,
    ) -> Result<Flow, ExecError> {
        let mut pending = first_outcome;
        loop {
            match pending.take() {
                None => {}
                // A completed iteration advances the counter; a
                // `continue` from the body re-checks the bound without
                // advancing (the fresh arm's shape).
                Some(Flow::Normal) => {
                    if down {
                        i -= 1;
                    } else {
                        i += 1;
                    }
                }
                Some(Flow::Continue) => {}
                Some(Flow::Break) => return Ok(Flow::Normal),
                Some(other) => return Ok(other),
            }
            let in_bounds = if down { i >= end } else { i <= end };
            if !in_bounds {
                return Ok(Flow::Normal);
            }
            // The in-flight iteration's counter and the carried end
            // bound ride the context stack: a suspension inside the
            // body builds a path that resumes this iteration without
            // replaying the bounds or resetting the counter.
            self.set_ctx_child(Child::ForBody { counter: i, end });
            frame.locals.insert(var.to_owned(), Value::Int(i));
            pending = Some(self.exec_block(body, frame, me)?);
        }
    }

    /// The shared `for each` loop: `items` is the list snapshot taken
    /// at loop entry (post-reversal), `position` the next element's
    /// index, and `in_flight` the resume path of the element whose body
    /// was executing when a synchronization action suspended (`None`
    /// for a fresh entry). The element and index bindings live in the
    /// frame; the snapshot rides the path so resumption neither
    /// re-evaluates the list expression nor re-runs completed elements.
    #[allow(clippy::too_many_arguments)]
    fn for_each_loop(
        &mut self,
        binding: &str,
        index_var: Option<&str>,
        items: &[Value],
        body: &[Stmt],
        frame: &mut Frame,
        me: Option<usize>,
        mut position: usize,
        in_flight: Option<&[PathLevel]>,
    ) -> Result<Flow, ExecError> {
        if let Some(rest) = in_flight {
            match self.exec_block_resumable(body, frame, me, rest)? {
                Flow::Normal | Flow::Continue => position += 1,
                Flow::Break => return Ok(Flow::Normal),
                other => return Ok(other),
            }
        }
        while position < items.len() {
            self.set_ctx_child(Child::ForeachBody {
                position,
                items: items.to_vec(),
            });
            frame
                .locals
                .insert(binding.to_owned(), items[position].clone());
            if let Some(index_name) = index_var {
                frame
                    .locals
                    .insert(index_name.to_owned(), Value::Int(position as i128));
            }
            match self.exec_block(body, frame, me)? {
                Flow::Normal | Flow::Continue => position += 1,
                Flow::Break => return Ok(Flow::Normal),
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    fn statement_evaluation(
        &mut self,
        saved: Option<StatementEvaluation>,
        execute: impl FnOnce(&mut Self) -> Result<Flow, ExecError>,
    ) -> Result<Flow, ExecError> {
        if !self.suspend_eligible() || self.sampling_temporal {
            return execute(self);
        }
        let level = self.exec_context.len() - 1;
        let mut state = saved.unwrap_or_else(|| StatementEvaluation::new(level));
        state.level = level;
        state.cursor = vec![(0, 0)];
        self.evaluations.push(state);
        let result = execute(self);
        let mut state = self
            .evaluations
            .pop()
            .expect("statement evaluation was pushed");
        match result {
            Err(ExecError::Suspend) => {
                state.cursor.clear();
                state.resume = None;
                let Some(pending) = self.pending_suspension.as_mut() else {
                    return Err(self.error(
                        "E0402",
                        "internal: evaluation suspension without state",
                        origin_span(),
                    ));
                };
                pending.path[level].child = Some(Child::Evaluation(Box::new(state)));
                Ok(Flow::Suspend)
            }
            Err(ExecError::Stop) => Ok(Flow::Stop),
            other => other,
        }
    }

    fn exec_statement(
        &mut self,
        statement: &Stmt,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Flow, ExecError> {
        self.statement_evaluation(None, |this| this.exec_statement_inner(statement, frame, me))
    }

    fn exec_statement_resumable(
        &mut self,
        statement: &Stmt,
        child: &Child,
        rest: &[PathLevel],
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Flow, ExecError> {
        if let Child::Evaluation(saved) = child {
            let mut state = saved.as_ref().clone();
            state.resume = Some(rest.to_vec());
            self.statement_evaluation(Some(state), |this| {
                this.exec_statement_inner(statement, frame, me)
            })
        } else {
            self.statement_evaluation(None, |this| {
                this.exec_statement_resumable_inner(statement, child, rest, frame, me)
            })
        }
    }

    fn reset_evaluation_phase(&mut self) {
        if let Some(state) = self.evaluations.last_mut()
            && state.level + 1 == self.exec_context.len()
        {
            *state = StatementEvaluation::new(state.level);
        }
    }

    fn exec_statement_inner(
        &mut self,
        statement: &Stmt,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Flow, ExecError> {
        match statement {
            Stmt::VarDecl { name, ty, init, .. } => {
                let mut value = match init {
                    Some(expr) => self.eval_with_hint(ty.clone(), expr, frame, me)?,
                    None => match ty {
                        Some(ty) => self.default_for(ty),
                        None => {
                            return Err(self.error(
                                "E0402",
                                "type-inferring 'var' without an initializer",
                                statement.span(),
                            ));
                        }
                    },
                };
                // A bare list-concat literal does not know its element
                // type at its creation site; the declared type of the
                // variable it initializes names it (5.2.11). A value that
                // arrived from an existing list keeps that list's record.
                if let (Some(ty), Value::List(list)) = (ty, &mut value)
                    && list.element.is_none()
                    && let TypeExpr::List { element, .. } = ty
                {
                    list.element = Some(element.render());
                }
                // The declared type binds the value (T7.1: a
                // custom-numeric slot converts a scalar initializer
                // through `numeric_from_int`/`numeric_from_real`, and a
                // custom value copies — value semantics).
                value = self.bind_slot_value(value, ty.as_ref(), statement.span())?;
                if let Some(ty) = ty {
                    frame.local_types.insert(name.clone(), ty.clone());
                }
                frame.locals.insert(name.clone(), value);
                Ok(Flow::Normal)
            }
            Stmt::RgfAssign {
                target,
                value,
                span,
            } => {
                self.exec_rgf_assign(target, value, frame, me, *span)?;
                Ok(Flow::Normal)
            }
            Stmt::Assign { target, value, .. } => {
                // The target's declared type is the inference context for
                // an untyped `evaluate { ... }` in the assigned value
                // (4.17.7).
                let hint = self.contextual_type_of(target, frame, me);
                let value = self.eval_with_hint(hint, value, frame, me)?;
                match target {
                    // Only a successful `~` / `!~` match sets the
                    // string-match captures (clause 4.12).
                    Expr::Ident { name, span }
                        if crate::string_match::capture_variable(name).is_some() =>
                    {
                        Err(self.error(
                            "E0402",
                            format!("the string-match capture '{name}' cannot be assigned"),
                            *span,
                        ))
                    }
                    Expr::HdlPath { path, span } => {
                        if self.hdl.is_none() {
                            return Err(self.error(
                                "E0408",
                                "no simulator loaded — call hdl_load first",
                                *span,
                            ));
                        }
                        let Some(int_value) = as_i64(&value) else {
                            return Err(self.error(
                                "E0402",
                                "signal assignment expects an integer (or boolean) value",
                                *span,
                            ));
                        };
                        let cycle = self.cycle;
                        match self.hdl.as_mut().unwrap().set(path, int_value, cycle) {
                            Ok(()) => Ok(Flow::Normal),
                            Err(msg) => Err(self.error("E0408", msg, *span)),
                        }
                    }
                    Expr::Index { base, index, span } => {
                        let index_value = self.eval_with_hint(
                            Some(TypeExpr::Scalar {
                                base: ScalarBase::Int,
                                width: None,
                                span: index.span(),
                            }),
                            index,
                            frame,
                            me,
                        )?;
                        let Value::Int(i) = index_value else {
                            return Err(self.error(
                                "E0402",
                                "list index must be an integer",
                                *span,
                            ));
                        };
                        let list = self.read_slot(base, frame, me)?;
                        let Value::List(list) = list else {
                            return Err(self.error("E0402", "indexed value is not a list", *span));
                        };
                        // The slot's list object is shared; the assignment
                        // mutates it in place through the handle.
                        let len = list.items.borrow().len() as i128;
                        if i < 0 || i >= len {
                            return Err(self.error(
                                "E0404",
                                format!("list index {i} out of range (size {len})"),
                                *span,
                            ));
                        }
                        list.items.borrow_mut()[i as usize] = value;
                        Ok(Flow::Normal)
                    }
                    _ => {
                        self.write_slot(target, value, frame, me, statement.span())?;
                        Ok(Flow::Normal)
                    }
                }
            }
            Stmt::ExprStmt { expr, .. } => {
                // A statement-position clause 33 blocking call
                // (`p.up();`, `p.down();`, `l.lock();`, `l.release();`)
                // ends the turn at the call: a successful one yields,
                // a blocked one parks until the wake pass services it
                // (31.2.5's non-preemptive model interrupts at TCM
                // calls and release/lock requests). Any other spelling
                // evaluates through the expression evaluator.
                if let Some(flow) = self.declared_statement_call(expr, frame, me)? {
                    return Ok(flow);
                }
                if let Some(flow) = self.sync_statement_call(expr, frame, me)? {
                    return Ok(flow);
                }
                self.eval(expr, frame, me)?;
                Ok(if self.stop_requested {
                    Flow::Stop
                } else {
                    Flow::Normal
                })
            }
            Stmt::Return { value, .. } => {
                let value = match value {
                    Some(expr) => {
                        self.eval_with_hint(frame.return_type.clone(), expr, frame, me)?
                    }
                    None if frame.return_type.is_some() => {
                        frame.locals.get("result").cloned().unwrap_or(Value::Void)
                    }
                    None => Value::Void,
                };
                Ok(Flow::Return(value))
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                let Value::Bool(cond_value) = self.eval(cond, frame, me)? else {
                    let span = statement.span();
                    return Err(self.error("E0402", "condition is not a boolean", span));
                };
                if cond_value {
                    // The taken branch is recorded on the context stack:
                    // a suspension inside builds a path that re-enters
                    // it without re-evaluating the condition (the
                    // condition's actions ran before the suspension).
                    self.set_ctx_child(Child::IfThen);
                    self.exec_block(then_body, frame, me)
                } else if let Some(else_body) = else_body {
                    self.set_ctx_child(Child::IfElse);
                    self.exec_block(else_body, frame, me)
                } else {
                    Ok(Flow::Normal)
                }
            }
            Stmt::While { cond, body, .. } => {
                // The loop's context level stays on the stack across
                // the whole loop — including its continuation after a
                // resumed iteration — so a re-suspension rebuilds the
                // same path (the condition is re-checked only when an
                // iteration completes).
                self.set_ctx_child(Child::WhileBody);
                self.while_loop(cond, body, frame, me, Flow::Normal)
            }
            // 20.2.3: the body executes at least once, then repeatedly
            // until the condition is TRUE.
            Stmt::RepeatUntil { body, cond, .. } => {
                self.set_ctx_child(Child::RepeatBody);
                self.repeat_until_loop(body, cond, frame, me, None)
            }
            Stmt::Break { .. } => Ok(Flow::Break),
            Stmt::Continue { .. } => Ok(Flow::Continue),
            Stmt::Print { exprs, span, .. } => {
                let mut parts = Vec::new();
                for expr in exprs {
                    let value = self.eval(expr, frame, me)?;
                    // A custom numeric value renders through
                    // numeric_to_string(dec) (T7.3); the absence of the
                    // method is the checked E0418. Other values render
                    // infallibly, with integers in the configured print
                    // radix (29.9).
                    let rendered = if matches!(value, Value::Custom { .. }) {
                        self.format_value_checked(&value, *span)?
                    } else {
                        self.active_print_radix = Some(self.print_radix);
                        let rendered = self.format_value(&value);
                        self.active_print_radix = None;
                        rendered
                    };
                    let text = match expr {
                        Expr::Ident { name, .. } => format!("{name} = {rendered}"),
                        _ => rendered,
                    };
                    parts.push(text);
                }
                self.output.push_str(&parts.join(" "));
                self.output.push('\n');
                Ok(Flow::Normal)
            }
            Stmt::Gen { expr, span } => self.exec_gen(expr, frame, me, *span),
            Stmt::StopRun { .. } => {
                self.stop_requested = true;
                Ok(Flow::Stop)
            }
            Stmt::SeqDo {
                item,
                keeping,
                span,
            } => self.exec_gen_with_keeping(
                &Expr::Ident {
                    name: item.clone(),
                    span: *span,
                },
                keeping,
                frame,
                me,
                *span,
            ),
            Stmt::Check {
                name,
                condition,
                else_body,
                span,
            } => {
                let Value::Bool(holds) = self.eval(condition, frame, me)? else {
                    return Err(self.error(
                        "E0402",
                        "the condition of 'check that' is not a boolean",
                        *span,
                    ));
                };
                if !holds {
                    // The failure is reported once under the check's
                    // effect (16.3.6): by the first `dut_error(...)` of
                    // the else body, or (when the body reports nothing)
                    // silently with an empty message after it.
                    let outer = self.active_check.replace(ActiveCheck {
                        name: name.clone(),
                        reported: false,
                    });
                    // The else body continues the same atomic fragment
                    // (the check is a leaf statement; the resume path
                    // does not descend into it). It is permanently
                    // atomic (EX-04): direct waits are E0228 statically,
                    // and a suspension reached through a call is E0425,
                    // so the body never resumes or replays. A body that
                    // aborts before its `dut_error` still reports the
                    // failure below.
                    let result = self.within_boundary(AtomicBoundary::CheckFailure, |this| {
                        this.exec_block(else_body, frame, me)
                    });
                    let reported = std::mem::replace(&mut self.active_check, outer)
                        .is_some_and(|check| check.reported);
                    if !reported {
                        self.report_check_failure(name.as_deref(), None, "dut_error", me);
                    }
                    result?;
                }
                // An ERROR_BREAK_RUN effect stops the run like stop_run().
                Ok(if self.stop_requested {
                    Flow::Stop
                } else {
                    Flow::Normal
                })
            }
            Stmt::ForEach {
                var,
                type_filter,
                index_var,
                using,
                reversed,
                list,
                body,
                span,
            } => {
                // The element type filter is recorded, not enforced.
                let _ = type_filter;
                let _ = using;
                // 20.2.5: `for each` iterates a list or a set — the
                // items in order. A set literal with enumeral bounds
                // iterates the enumerands (`for each (c) in [red..blue]`
                // runs red, green, blue); any other set iterates its
                // integer elements in order (the value model keeps
                // intervals, so a set that did not come from a literal
                // with enumeral bounds carries indices, not enumerands).
                let binding = var.clone().unwrap_or_else(|| "it".to_owned());
                let mut items: Vec<Value> = match list {
                    Expr::SetLiteral {
                        items: set_items, ..
                    } => self.set_literal_iteration_items(set_items, frame, me, *span)?,
                    _ => match self.eval(list, frame, me)? {
                        Value::List(list) => {
                            // Iterate a snapshot of the items; the loop
                            // body may modify the shared list object.
                            list.items.borrow().clone()
                        }
                        Value::Set(intervals) => intervals
                            .iter()
                            .flat_map(|(lo, hi)| (*lo..=*hi).map(Value::Int))
                            .collect(),
                        other => {
                            return Err(self.error(
                                "E0402",
                                format!(
                                    "for-each expects a list or set, got {}",
                                    self.value_kind(&other)
                                ),
                                *span,
                            ));
                        }
                    },
                };
                if *reversed {
                    items.reverse();
                }
                self.for_each_loop(
                    &binding,
                    index_var.as_deref(),
                    &items,
                    body,
                    frame,
                    me,
                    0,
                    None,
                )
            }
            Stmt::ForTo {
                var,
                from,
                to,
                down,
                body,
                span,
            } => {
                let Value::Int(start_v) = self.eval(from, frame, me)? else {
                    return Err(self.error("E0402", "for lower bound must be an integer", *span));
                };
                let Value::Int(end_v) = self.eval(to, frame, me)? else {
                    return Err(self.error("E0402", "for upper bound must be an integer", *span));
                };
                self.for_to_loop(var, *down, end_v, body, frame, me, start_v, None)
            }
            Stmt::Wait { cycles, span } => {
                let Value::Int(n) = self.eval(cycles, frame, me)? else {
                    return Err(self.error("E0402", "wait count must be an integer", *span));
                };
                if n < 0 {
                    return Err(self.error("E0402", "wait count must be non-negative", *span));
                }
                self.reject_boundary_suspension("'wait'", *span)?;
                // In a coroutine turn the wait suspends for n
                // occurrences of the sampling event (13.2.2) — the
                // scheduler advances time; resumption skips this
                // statement.
                if n > 0 && self.suspend_eligible() {
                    return self.suspend_here(
                        frame,
                        *span,
                        true,
                        self.cycle + n as u64,
                        false,
                        None,
                    );
                }
                if self.wait_budget == 0 {
                    return Err(self.error(
                        "E0409",
                        format!("cycle budget exceeded at cycle {}", self.cycle),
                        *span,
                    ));
                }
                self.wait_budget -= 1;
                self.advance_temporal_cycles(n as u64);
                Ok(Flow::Normal)
            }
            Stmt::WaitTemporal { te, span } => self.temporal_wait(te, *span, frame, me),
            Stmt::Sync { te, span } => match te {
                Some(te) => self.temporal_wait(te, *span, frame, me),
                None => {
                    // 13.2.3: the bare sync suspends for one occurrence
                    // of the default sampling event; in this model the
                    // default event fires every cycle.
                    self.reject_boundary_suspension("'sync'", *span)?;
                    if self.suspend_eligible() {
                        return self.suspend_here(frame, *span, true, self.cycle + 1, false, None);
                    }
                    if self.wait_budget == 0 {
                        return Err(self.error(
                            "E0409",
                            format!("cycle budget exceeded at cycle {}", self.cycle),
                            *span,
                        ));
                    }
                    self.wait_budget -= 1;
                    self.advance_temporal_cycles(1);
                    Ok(Flow::Normal)
                }
            },
            Stmt::Emit { target, span } => {
                let mut target = target;
                while let Expr::Paren { expr, .. } = target {
                    target = expr;
                }
                // 11.1.3.2: emit causes the event to occur; the action
                // itself does not consume time.
                if let Expr::StaticAccess {
                    type_name, member, ..
                } = target
                {
                    // `emit Type::event` (clause 11.2): the static
                    // event of the type itself — one occurrence, no
                    // instance, the static `on` blocks run with no `me`.
                    self.fire_static_event(type_name, member, *span)?;
                } else {
                    let (path, owner) = self.resolve_emitted_event(target, frame, me)?;
                    if let Some(owner) = owner {
                        self.check_subtype_event(owner, &path, *span)?;
                    }
                    self.fire_event(&path, owner, *span, None)?;
                }
                Ok(Flow::Normal)
            }
            Stmt::Start { call, span } => {
                // 13.2.2: a started TCM joins the scheduler's queue with
                // an implicit sync cycle before it commences; it runs
                // concurrently (round-robin turns) with the starter.
                let Expr::Call { callee, args, .. } = call else {
                    return Err(self.error("E0402", "start expects a method call", *span));
                };
                let hints = if args.iter().any(expr_needs_context) {
                    self.call_arg_hints(callee, args.len(), frame, me)
                } else {
                    Vec::new()
                };
                let mut values = Vec::with_capacity(args.len());
                for (index, arg) in args.iter().enumerate() {
                    values.push(self.eval_with_hint(
                        hints.get(index).cloned().flatten(),
                        arg,
                        frame,
                        me,
                    )?);
                }
                let (instance, name) = match callee.as_ref() {
                    Expr::Ident { name, .. } => {
                        let Some(index) = me else {
                            return Err(self.error(
                                "E0402",
                                format!("start of '{name}' without an enclosing instance"),
                                *span,
                            ));
                        };
                        (index, name.clone())
                    }
                    Expr::MemberAccess { object, name, .. } => {
                        let object_value = self.eval(object, frame, me)?;
                        let Value::Object(index) = object_value else {
                            return Err(self.error("E0402", "start requires an object", *span));
                        };
                        (index, name.clone())
                    }
                    // A static method is not a TCM (clause 17.2.2): it
                    // has no instance to schedule and no sampling event.
                    Expr::StaticAccess {
                        type_name, member, ..
                    } => {
                        return Err(self.error(
                            "E0402",
                            format!(
                                "'{type_name}::{member}' is a static method; static methods are not TCMs and cannot be started"
                            ),
                            *span,
                        ));
                    }
                    _ => return Err(self.error("E0402", "start target not supported", *span)),
                };
                let method_owner = self
                    .explicit_method_owner(instance, &name, *span)?
                    .to_owned();
                resolve_method_blocks(self.types, &method_owner, &name, *span)?;
                let program = crate::methods::Program::instance(
                    self.types,
                    self.method_layers,
                    &method_owner,
                    &name,
                );
                if values.len() != program.prototype.params.len() {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "method '{name}' expects {} argument(s), got {}",
                            program.prototype.params.len(),
                            values.len()
                        ),
                        *span,
                    ));
                }
                // 17.1.2: the TCM implicitly synchronizes on its
                // designated sampling event upon entry, as if the action
                // `sync @event` were added at the top of its code. The
                // every-cycle events keep the implicit sync cycle of the
                // stand-alone model (`sys.any` occurs automatically —
                // 11.1.4.1.1; `sim` is the tick the virtual cycles stand
                // in for); any other declared event parks the TCM until
                // its occurrence — unless it already occurred this tick,
                // when the entry sync succeeds immediately and the TCM
                // is scheduled for the current cycle (17.2.1: "begins
                // execution when its sampling event is emitted or
                // immediately if the sampling event has already been
                // emitted for the current tick" — it still runs only
                // after the starter's turn yields, 17.2.2).
                let event = self.entry_event_key(&program, &values, instance)?;
                let (wake_event, eligible_at_cycle) = match event {
                    Some(path) if !is_every_cycle_event(&path) => {
                        if self.event_occurred_this_cycle(&path) {
                            (None, self.cycle)
                        } else {
                            (Some(path), self.cycle + 1)
                        }
                    }
                    _ => (None, self.cycle + 1),
                };
                self.coroutines.push(Coroutine {
                    kind: CoroutineKind::Tcm {
                        method_owner,
                        method: name,
                        progress: crate::methods::Progress::new(values),
                    },
                    id: self.next_coroutine_id,
                    path: Vec::new(),
                    frame: Frame::default(),
                    me: Some(instance),
                    // The implicit "sync cycle" before it commences; a
                    // parked TCM (wake_event set) starts when its event
                    // fires instead.
                    eligible_at_cycle,
                    wake_event,
                    wake_sync: None,
                    suspended_temporal: false,
                    temporal_waited: 0,
                    span: *span,
                    wait_start: None,
                });
                self.next_coroutine_id += 1;
                Ok(Flow::Normal)
            }
            // `compute <call>;` keeps the caller parked while the
            // callee suspends and resumes on the same coroutine.
            Stmt::Compute { call, span } => {
                let Expr::Call { callee, args, .. } = call else {
                    return Err(self.error("E0402", "compute expects a method call", *span));
                };
                let hints = if args.iter().any(expr_needs_context) {
                    self.call_arg_hints(callee, args.len(), frame, me)
                } else {
                    Vec::new()
                };
                let mut values = Vec::with_capacity(args.len());
                for (position, arg) in args.iter().enumerate() {
                    values.push(self.eval_with_hint(
                        hints.get(position).cloned().unwrap_or(None),
                        arg,
                        frame,
                        me,
                    )?);
                }
                match callee.as_ref() {
                    Expr::Ident { name, .. } => {
                        let Some(index) = me else {
                            return Err(self.error(
                                "E0402",
                                format!("compute of '{name}' without an enclosing instance"),
                                *span,
                            ));
                        };
                        if self.suspend_eligible() {
                            return self.begin_statement_call(index, name, values, *span, frame);
                        }
                        self.call_method(index, name, values, *span)?;
                    }
                    Expr::MemberAccess { object, name, .. } => {
                        let object_value = self.eval(object, frame, me)?;
                        let Value::Object(index) = object_value else {
                            return Err(self.error("E0402", "compute requires an object", *span));
                        };
                        if self.suspend_eligible() {
                            return self.begin_statement_call(index, name, values, *span, frame);
                        }
                        self.call_method(index, name, values, *span)?;
                    }
                    // See `start`: a static method is not a TCM.
                    Expr::StaticAccess {
                        type_name, member, ..
                    } => {
                        return Err(self.error(
                            "E0402",
                            format!(
                                "'{type_name}::{member}' is a static method; static methods are not TCMs and cannot be computed"
                            ),
                            *span,
                        ));
                    }
                    _ => return Err(self.error("E0402", "compute target not supported", *span)),
                }
                Ok(Flow::Normal)
            }
            Stmt::Case {
                scrutinee,
                arms,
                default,
                span,
            } => {
                let value = self.eval(scrutinee, frame, me)?;
                let mut matched: Option<(Option<usize>, &Vec<Stmt>)> = None;
                'arms: for (arm_index, (alternatives, body)) in arms.iter().enumerate() {
                    for alternative in alternatives {
                        let alt_value = self.eval(alternative, frame, me)?;
                        if matches!(
                            self.apply_binary(
                                BinaryOp::Eq,
                                value.clone(),
                                alt_value,
                                *span,
                                &Precision::unbounded(),
                            )?,
                            Value::Bool(true)
                        ) {
                            matched = Some((Some(arm_index), body));
                            break 'arms;
                        }
                    }
                }
                let matched = matched.or_else(|| default.as_ref().map(|body| (None, body)));
                match matched {
                    Some((arm, body)) => {
                        // The matched arm is recorded on the context
                        // stack: a suspension inside builds a path that
                        // re-enters it without re-matching the
                        // scrutinee.
                        self.set_ctx_child(Child::CaseArm { index: arm });
                        self.exec_block(body, frame, me)
                    }
                    None => Ok(Flow::Normal),
                }
            }
        }
    }

    fn exec_gen(
        &mut self,
        expr: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Flow, ExecError> {
        self.exec_gen_with_keeping(expr, &[], frame, me, span)
    }

    fn exec_gen_with_keeping(
        &mut self,
        expr: &Expr,
        keeping: &[KeepConstraint],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Flow, ExecError> {
        self.within_boundary(AtomicBoundary::Generation, |this| {
            this.exec_gen_inner(expr, keeping, frame, me, span)
        })
    }

    fn exec_gen_inner(
        &mut self,
        expr: &Expr,
        keeping: &[KeepConstraint],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Flow, ExecError> {
        let Some(me_index) = me else {
            return Err(self.error("E0402", "gen requires an enclosing instance", span));
        };
        // A simple member path (`h.p`) — the clause 10.5.8 chosen_from
        // target spelling among others.
        if let Expr::MemberAccess { .. } = expr {
            self.exec_gen_field_path(expr, frame, me_index, span)?;
            return Ok(Flow::Normal);
        }
        let Expr::Ident { name, .. } = expr else {
            return Err(self.error(
                "E0402",
                "gen target must be a variable or a simple field path",
                span,
            ));
        };
        let slot_is_local = frame.locals.contains_key(name);
        let current = if slot_is_local {
            frame.locals.get(name).cloned()
        } else {
            self.read_instance_field(me_index, frame.method_owner.as_deref(), name)?
        };
        let Some(current) = current else {
            return Err(self.error("E0401", format!("unknown variable '{name}' in gen"), span));
        };
        // A clause 10.5.8 chosen_from whose target is exactly this field
        // governs the generation: the field is assigned a pointer to a
        // list element instead of being sampled. Only a field can be
        // governed — a constraint's identifiers are checked against the
        // type's fields, so a local variable is never a constraint
        // target.
        if !slot_is_local
            && let Some((instance, remaining, list)) =
                self.find_governing_chosen_from(me_index, std::slice::from_ref(name))?
        {
            if !keeping.is_empty() {
                return Err(self.error(
                    "E0402",
                    "keeping on a chosen_from item is unsupported",
                    span,
                ));
            }
            let Value::Object(_) = current else {
                return Err(self.error(
                    "E0402",
                    format!(
                        "chosen_from target '{name}' must be a generative struct field (10.5.8)"
                    ),
                    span,
                ));
            };
            let other =
                self.chosen_from_other_constraints(instance, &remaining, &SoftSelection::default());
            self.gen_chosen_from(instance, &remaining, &list, &other, true, span)?;
            return Ok(Flow::Normal);
        }
        // A struct instance is randomized in place, recursively — under
        // the enclosing instance's constraints that reference it
        // (10.3.6-10.3.7's connected field sets, v1: depth-2 paths).
        if let Value::Object(index) = current {
            // The enclosing instance's active `when` views contribute
            // their constraints too (GEN-10).
            let enclosing = if slot_is_local {
                Vec::new()
            } else {
                self.instance_constraints(me_index, None, |view, names| {
                    self.view_field_holds_object(me_index, view, name, names, index)
                })
            };
            let mut rebased =
                rebase_constraints(enclosing, name, |name| self.is_generation_constant(name));
            rebased.extend_from_slice(keeping);
            self.gen_object(index, &rebased)?;
            return Ok(Flow::Normal);
        }
        if !keeping.is_empty() {
            return Err(self.error("E0402", "keeping requires a struct sequence item", span));
        }
        // Sample the declared type of a scalar, list or enumeral target.
        // Instance fields also participate in their owning type's keeps.
        let Some(declared_ty) = self.declared_type_of(name, slot_is_local, frame, me_index) else {
            return Err(self.error(
                "E0402",
                format!("cannot determine the type of '{name}'"),
                span,
            ));
        };
        let obj_type_name = self.instances[me_index].type_name.clone();
        let types: &[crate::elab::ElaboratedType] = self.types;
        let owner = frame.method_owner.as_deref().unwrap_or(&obj_type_name);
        // A method of the instance's own type or of one of its `when`
        // views sees the active views' constraints as well (GEN-10), except
        // those of views the generated field determines.
        let mut constraints: Vec<&KeepConstraint> = types
            .iter()
            .find(|t| !slot_is_local && t.name == owner)
            .map(|t| t.constraints.iter().collect())
            .unwrap_or_default();
        if !slot_is_local && self.type_is_a(owner, &obj_type_name) {
            // A view-field name resolves in the method's scope only, so
            // only view constraints over the nominal type's fields join.
            for keep in self.instance_constraints(me_index, Some(name), |_, _| false) {
                if !constraints.iter().any(|held| held.span == keep.span) {
                    constraints.push(keep);
                }
            }
        }
        let field_types = [(name.clone(), declared_ty)];
        let declared_ty = &field_types[0].1;
        let mut passes = generation_constraint_passes(&constraints).peekable();
        while let Some((_, constraints)) = passes.next() {
            match self.try_solve_fields(&field_types, &constraints, &obj_type_name, span, false) {
                Ok(Some(assignment)) => {
                    if let [(_, value)] = assignment.as_slice() {
                        self.store(
                            slot_is_local,
                            name,
                            Value::Int(*value),
                            frame,
                            me_index,
                            span,
                        )?;
                        return Ok(Flow::Normal);
                    }
                }
                Ok(None) => {}
                Err(ExecError::Diagnostic(Diagnostic { code: "E0407", .. }))
                    if passes.peek().is_some() =>
                {
                    continue;
                }
                Err(error) => return Err(error),
            }
            let base_domains = self.constraint_domains(&constraints, &field_types)?;
            let predicates = generation_predicates(&constraints);
            for _ in 0..1000 {
                let domains = self.draw_selects(&base_domains);
                let candidate = self.sample_generation_field(name, declared_ty, &domains)?;
                self.store(slot_is_local, name, candidate, frame, me_index, span)?;
                if self.generation_candidate_matches(&predicates, Some(frame), me_index, span)? {
                    return Ok(Flow::Normal);
                }
            }
        }
        Err(self.error(
            "E0407",
            format!(
                "no solution found for the constraints of '{obj_type_name}' after 1000 attempts"
            ),
            span,
        ))
    }

    /// `gen <path>;` — the target is a simple member path: a bare
    /// identifier root (the enclosing instance, one of its fields, or a
    /// local) followed by field names. A clause 10.5.8 chosen_from
    /// governing the path assigns a list element to the target slot;
    /// without one, a struct-typed final field is randomized in place
    /// under the parent type's constraints that reference it (10.3.6 to
    /// 10.3.7's connected field sets, v1: depth-2 paths).
    fn exec_gen_field_path(
        &mut self,
        expr: &Expr,
        frame: &mut Frame,
        me_index: usize,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let Some(segments) = expr_path_segments(expr) else {
            return Err(self.error("E0402", "gen target must be a simple field path", span));
        };
        let [root, rest @ ..] = segments.as_slice() else {
            return Err(self.error("E0402", "gen target must be a simple field path", span));
        };
        enum Root {
            /// `gen me.p` — the path starts at the enclosing instance.
            Me,
            /// `gen h.p` with `h` a local variable holding the instance.
            Local,
            /// `gen h.p` with `h` a field of the enclosing instance — the
            /// path may be referenced by the enclosing type's constraints.
            Field,
        }
        let root_kind = if root == "me" || root == "self" {
            Root::Me
        } else if frame.locals.contains_key(root.as_str()) {
            Root::Local
        } else if self.instances[me_index].get(root).is_some() {
            Root::Field
        } else {
            return Err(self.error("E0401", format!("unknown variable '{root}' in gen"), span));
        };
        let base = match root_kind {
            Root::Me => me_index,
            Root::Local | Root::Field => {
                let root_value = if matches!(root_kind, Root::Local) {
                    frame.locals.get(root.as_str()).cloned()
                } else {
                    self.instances[me_index].get(root).cloned()
                };
                let Some(Value::Object(base)) = root_value else {
                    return Err(self.error(
                        "E0402",
                        format!("gen target root '{root}' is not a struct instance"),
                        span,
                    ));
                };
                base
            }
        };
        // Where the constraint walk starts: a field root extends the
        // written path one level up (the enclosing type may declare the
        // governing chosen_from and constraints on the full path); `me`
        // and a local root start at the root object itself.
        let (walk_instance, walk_remaining) = match root_kind {
            Root::Field => (me_index, segments.clone()),
            Root::Me => (base, rest.to_vec()),
            Root::Local => (base, rest.to_vec()),
        };
        if let Some((instance, remaining, list)) =
            self.find_governing_chosen_from(walk_instance, &walk_remaining)?
        {
            let other = self.chosen_from_other_constraints(
                walk_instance,
                &walk_remaining,
                &SoftSelection::default(),
            );
            self.gen_chosen_from(instance, &remaining, &list, &other, true, span)?;
            return Ok(());
        }
        // Plain generation of the final field: single-segment paths only —
        // the deeper enclosing-constraint scoping needs full CFS support.
        let [field] = rest else {
            return Err(self.error(
                "E0402",
                "gen of a field path deeper than one segment is only supported for a chosen_from target (10.5.8)",
                span,
            ));
        };
        let Some(Value::Object(target_index)) = self.instances[base].get(field).cloned() else {
            return Err(self.error(
                "E0402",
                format!("gen of field '{field}' requires a struct-typed field"),
                span,
            ));
        };
        let enclosing = self.instance_constraints(base, None, |view, names| {
            self.view_field_holds_object(base, view, field, names, target_index)
        });
        let rebased =
            rebase_constraints(enclosing, field, |name| self.is_generation_constant(name));
        self.gen_object(target_index, &rebased)?;
        Ok(())
    }

    /// Walk a gen target path outermost-first, looking for the clause
    /// 10.5.8 chosen_from constraint that governs it: at each instance
    /// along the path the remaining segments name the target relative to
    /// that instance's type, and a non-bind chosen_from whose target path
    /// is exactly those segments governs. The constraint may live in the
    /// target's own struct or in any struct enclosing it along the path.
    /// Returns the slot (instance and remaining segments), where the
    /// element is assigned, and the chosen_from's list expression.
    fn find_governing_chosen_from(
        &self,
        start_instance: usize,
        start_remaining: &[String],
    ) -> Result<Option<(usize, Vec<String>, Expr)>, ExecError> {
        let mut instance = start_instance;
        let mut remaining: Vec<String> = start_remaining.to_vec();
        loop {
            let type_name = self.instances[instance].type_name.clone();
            let Some(ty) = self.types.iter().find(|t| t.name == type_name) else {
                return Ok(None);
            };
            for constraint in &ty.constraints {
                if constraint.is_bind {
                    continue;
                }
                let Expr::ChosenFrom { target, list, .. } = &constraint.expr else {
                    continue;
                };
                // 10.5.8: a chosen_from constraint is not allowed under a
                // `when` subtype; the declaring type of the governing
                // constraint is where that is visible.
                if !ty.when_of.is_empty() {
                    return Err(self.error(
                        "E0402",
                        "chosen_from is not allowed under a when subtype (10.5.8)",
                        constraint.span,
                    ));
                }
                if constraint_path_segments(target).as_deref() == Some(remaining.as_slice()) {
                    return Ok(Some((instance, remaining, list.as_ref().clone())));
                }
            }
            if remaining.len() <= 1 {
                return Ok(None);
            }
            let Some(Value::Object(next)) = self.instances[instance].get(&remaining[0]).cloned()
            else {
                return Ok(None);
            };
            instance = next;
            remaining.remove(0);
        }
    }

    /// The constraints that gate a clause 10.5.8 chosen_from choice: every
    /// non-bind, non-chosen_from constraint declared in the types along
    /// the target path — the declaring struct and the structs it reaches
    /// through — that constrains a path extending the target path,
    /// evaluated in each declaring instance's context. Constraints in
    /// descendants of the target are never collected (10.5.8).
    fn chosen_from_other_constraints(
        &self,
        start_instance: usize,
        start_remaining: &[String],
        soft: &SoftSelection,
    ) -> Vec<(usize, KeepConstraint)> {
        let mut other = Vec::new();
        let mut instance = start_instance;
        let mut remaining: Vec<String> = start_remaining.to_vec();
        loop {
            // The active `when` views' constraints over the nominal
            // fields gate the choice too (GEN-10); they are evaluated in
            // the instance's nominal scope.
            for constraint in self.instance_constraints(instance, None, |_, _| false) {
                if constraint.is_bind
                    || !soft.admits(constraint)
                    || matches!(constraint.expr, Expr::ChosenFrom { .. })
                {
                    continue;
                }
                if expr_extends_path(&constraint.expr, &remaining) {
                    other.push((instance, constraint.clone()));
                }
            }
            if remaining.len() <= 1 {
                return other;
            }
            let Some(Value::Object(next)) = self.instances[instance].get(&remaining[0]).cloned()
            else {
                return other;
            };
            instance = next;
            remaining.remove(0);
        }
    }

    /// Apply one clause 10.5.8 `target chosen_from read_only(list)`
    /// constraint: the list elements are substituted into the target slot
    /// (`slot_instance.slot_remaining`) one by one, the other constraints
    /// on paths through the target are evaluated with the candidate bound
    /// in each declaring instance. Explicit generation can relax soft
    /// co-constraints here. Whole-object generation manages its own retry.
    fn gen_chosen_from(
        &mut self,
        slot_instance: usize,
        slot_remaining: &[String],
        list_expr: &Expr,
        other: &[(usize, KeepConstraint)],
        retry_without_soft: bool,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let target_text = slot_remaining.join(".");
        let target_instance =
            self.check_chosen_from_target(slot_instance, slot_remaining, &target_text, span)?;
        let target_field = slot_remaining.last().expect("validated target path");
        let list_text = expr_text(list_expr);
        let list_value = self.eval(list_expr, &mut Frame::default(), Some(slot_instance))?;
        let Value::List(list) = list_value else {
            return Err(self.error(
                "E0402",
                format!("chosen_from list '{list_text}' does not denote a list"),
                span,
            ));
        };
        let items = list.items.borrow().clone();
        // Pointer-equality (and the other whole-object identity and
        // type-narrowing comparisons) on the target are unsupported
        // 10.5.8 shapes — reported instead of silently ignored.
        for (_, keep) in other {
            if let Some(shape) = constraint_compares_target_whole(&keep.expr, slot_remaining) {
                return Err(self.error(
                    "E0402",
                    format!(
                        "chosen_from: a {shape} constraint on the target '{target_text}' is not supported (10.5.8)"
                    ),
                    span,
                ));
            }
        }
        let original = self.instances[target_instance]
            .get(target_field)
            .cloned()
            .ok_or_else(|| self.error("E0401", format!("unknown field '{target_text}'"), span))?;
        // Explicit generation relaxes the soft co-constraints by the
        // GEN-05 priority policy (see `SoftSelection`); filtering the list
        // has no side effects, so the first subset with a satisfying
        // element is the greatest one by priority.
        let selections = if retry_without_soft {
            let ranked: Vec<_> = other.iter().map(|(_, keep)| keep).collect();
            soft_subsets(&ranked)
        } else {
            vec![SoftSelection::default()]
        };
        let selection = (|| {
            for soft in &selections {
                let mut satisfying = Vec::new();
                'candidate: for candidate in &items {
                    self.instances[target_instance].set(target_field, candidate.clone());
                    for (instance, keep) in other {
                        if !soft.admits(keep) {
                            continue;
                        }
                        match self.eval(&keep.expr, &mut Frame::default(), Some(*instance))? {
                            Value::Bool(true) => {}
                            Value::Bool(false) => continue 'candidate,
                            _ => {
                                return Err(self.error(
                                    "E0402",
                                    "constraint did not evaluate to a boolean",
                                    span,
                                ));
                            }
                        }
                    }
                    satisfying.push(candidate);
                }
                if !satisfying.is_empty() {
                    let pick = self.rng.below(satisfying.len() as u128) as usize;
                    return Ok(satisfying[pick].clone());
                }
            }
            Err(self.error(
                "E0417",
                format!(
                    "chosen_from: no element of '{list_text}' satisfies the constraints on '{target_text}'"
                ),
                span,
            ))
        })();
        self.instances[target_instance].set(
            target_field,
            selection.as_ref().unwrap_or(&original).clone(),
        );
        selection.map(|_| ())
    }

    /// The 10.5.8 target-shape rules checked where the type information
    /// lives: every segment names a field, no `!` field on the path, and
    /// the target itself is a generative struct field (not `!`, `%`,
    /// `const`, `static` or unit-typed — units are instantiated, never
    /// generated).
    fn check_chosen_from_target(
        &self,
        slot_instance: usize,
        slot_remaining: &[String],
        target_text: &str,
        span: crate::ast::Span,
    ) -> Result<usize, ExecError> {
        let mut instance = slot_instance;
        let last = slot_remaining.len() - 1;
        for (position, segment) in slot_remaining.iter().enumerate() {
            let type_name = self.instances[instance].type_name.clone();
            let Some(ty) = self.types.iter().find(|t| t.name == type_name) else {
                return Err(self.error(
                    "E0401",
                    format!("unknown type '{type_name}' in chosen_from target '{target_text}'"),
                    span,
                ));
            };
            let Some(field) = ty.fields.iter().find(|field| &field.name == segment) else {
                return Err(self.error(
                    "E0401",
                    format!("unknown field '{segment}' in chosen_from target '{target_text}'"),
                    span,
                ));
            };
            if position < last {
                if field.no_gen {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "chosen_from target '{target_text}' goes through a '!' field (10.5.8)"
                        ),
                        span,
                    ));
                }
                let Some(Value::Object(next)) = self.instances[instance].get(segment).cloned()
                else {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "chosen_from target '{target_text}' must go through struct instances"
                        ),
                        span,
                    ));
                };
                instance = next;
            } else {
                let not_generative = field.no_gen
                    || field.physical
                    || field.is_const
                    || field.is_static
                    || self.is_unit_typed(&field.ty)
                    || matches!(field.ty, TypeExpr::List { .. });
                if not_generative {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "chosen_from target '{target_text}' must be a generative struct field (10.5.8)"
                        ),
                        span,
                    ));
                }
            }
        }
        Ok(instance)
    }

    fn declared_type_of(
        &self,
        name: &str,
        slot_is_local: bool,
        frame: &Frame,
        me: usize,
    ) -> Option<TypeExpr> {
        if slot_is_local {
            return frame.local_types.get(name).cloned();
        }
        if let Some((_, field)) = self.subtype_field_slot(me, frame.method_owner.as_deref(), name) {
            return Some(field.ty.clone());
        }
        let obj_type = self.instances[me].type_name.clone();
        let types: &[crate::elab::ElaboratedType] = self.types;
        let ty = types.iter().find(|t| t.name == obj_type)?;
        ty.fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| field.ty.clone())
    }

    fn store(
        &mut self,
        slot_is_local: bool,
        name: &str,
        value: Value,
        frame: &mut Frame,
        me: usize,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        // The slot's declared type binds the value (T7.1's value
        // semantics: a custom numeric copies; a scalar into a
        // custom-numeric slot converts). The gen paths store sampled
        // scalars, so the conversion arm never fires from there.
        let declared = self.declared_type_of(name, slot_is_local, frame, me);
        let value = self.bind_slot_value(value, declared.as_ref(), span)?;
        if slot_is_local {
            frame.locals.insert(name.to_owned(), value);
            return Ok(());
        }
        if let Some((slot, _)) = self.subtype_field_slot(me, frame.method_owner.as_deref(), name) {
            self.instances[me].subtype_fields.insert(slot, value);
            Ok(())
        } else if self.instances[me].set(name, value) {
            Ok(())
        } else {
            Err(self.error("E0401", format!("unknown field '{name}'"), span))
        }
    }

    /// Randomize one struct instance in place: every field is sampled and
    /// the type's top-level `keep` constraints must all hold.
    /// Whether the type expression names a unit (instance) type — those
    /// fields are instantiated, never generated.
    /// `field rgf= exp;` (clause 18.6): assign a concrete value to an
    /// already-generated range-generated field. The value must belong to
    /// the field's generated reduced set (10.3.13) — `E0415` otherwise,
    /// and there is no automatic width cast: a value that does not fit
    /// the field's type is simply outside the set. The field must have
    /// been generated (`E0416`); a non-rgf target is `E0130` (the
    /// well-formedness pass reports it too — this is the unchecked-parse
    /// path).
    fn exec_rgf_assign(
        &mut self,
        target: &Expr,
        value: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let (instance, field, scope) = self.rgf_target_instance_field(target, frame, me, span)?;
        let field_decl = self.rgf_field_declaration(instance, scope.as_deref(), &field, span)?;
        if !field_decl.range_gen {
            return Err(self.error("E0130", "rgf= target is not a range-generated field", span));
        }
        let type_name = self.instances[instance].type_name.clone();
        let Some(state) = self.rgf_state(instance, scope.as_deref(), &field).cloned() else {
            return Err(self.error(
                "E0416",
                format!(
                    "rgf query/assign before generation: field '{field}' of '{type_name}' was not generated"
                ),
                span,
            ));
        };
        let hint = self.contextual_type_of(target, frame, me);
        let value = self.eval_with_hint(hint, value, frame, me)?;
        let numeric = match &value {
            Value::Int(v) => *v,
            Value::Bool(b) => *b as i128,
            Value::Enum { type_name, name } => {
                self.enumeral_index(type_name, name).ok_or_else(|| {
                    self.error(
                        "E0402",
                        format!("'{name}' is not an enumerand of '{type_name}'"),
                        span,
                    )
                })?
            }
            other => {
                return Err(self.error(
                    "E0402",
                    format!(
                        "rgf= expects a scalar value, got {}",
                        self.value_kind(other)
                    ),
                    span,
                ));
            }
        };
        if !state
            .ranges
            .iter()
            .any(|(low, high)| *low <= numeric && numeric <= *high)
        {
            return Err(self.error(
                "E0415",
                format!(
                    "value {numeric} is outside the generated range {} of '{field}'",
                    render_set(&state.ranges)
                ),
                span,
            ));
        }
        let concrete = self.rgf_concrete_value(&field_decl.ty, numeric, span)?;
        self.set_generated_field(
            instance,
            scope.as_deref().unwrap_or(&type_name),
            &field,
            concrete,
        );
        Ok(())
    }

    /// The clause 29.13 rgf routines, intercepted before the generic
    /// call path so the field argument arrives as a path (its instance
    /// and field name), not as an evaluated value.
    /// `Ok(None)` — not an rgf routine; the caller dispatches normally.
    fn call_rgf_routine(
        &mut self,
        name: &str,
        args: &[Expr],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Option<Value>, ExecError> {
        if !matches!(
            name,
            "rgf_was_generated" | "rgf_get_range" | "rgf_was_reduced"
        ) {
            return Ok(None);
        }
        let [arg] = args else {
            return Err(self.error(
                "E0402",
                format!("'{name}' expects one field argument, got {}", args.len()),
                span,
            ));
        };
        let (instance, field, scope) = self.rgf_target_instance_field(arg, frame, me, span)?;
        let field_decl = self.rgf_field_declaration(instance, scope.as_deref(), &field, span)?;
        if !field_decl.range_gen {
            return Err(self.error(
                "E0130",
                format!("'{name}' target is not a range-generated field"),
                span,
            ));
        }
        let type_name = self.instances[instance].type_name.clone();
        let state = self.rgf_state(instance, scope.as_deref(), &field).cloned();
        if name == "rgf_was_generated" {
            // TRUE iff the solver generated the field; a query on a
            // generated-yet field is FALSE, not an error (clause 29.13).
            return Ok(Some(Value::Bool(state.is_some())));
        }
        let Some(state) = state else {
            return Err(self.error(
                "E0416",
                format!(
                    "rgf query/assign before generation: field '{field}' of '{type_name}' was not generated"
                ),
                span,
            ));
        };
        match name {
            "rgf_get_range" => Ok(Some(Value::Set(state.ranges))),
            "rgf_was_reduced" => Ok(Some(Value::Bool(state.reduced))),
            _ => unreachable!("routine name matched above"),
        }
    }

    fn rgf_state(&self, instance: usize, scope: Option<&str>, field: &str) -> Option<&RgfState> {
        if let Some((slot, _)) = self.subtype_field_slot(instance, scope, field) {
            self.instances[instance].subtype_rgf.get(&slot)
        } else {
            self.instances[instance].rgf.get(field)
        }
    }

    /// The declared field one rgf target names: the (instance, field)
    /// path resolved, the field looked up in its instance's type.
    fn rgf_field_declaration(
        &self,
        instance: usize,
        scope: Option<&str>,
        field: &str,
        span: crate::ast::Span,
    ) -> Result<crate::ast::Field, ExecError> {
        let type_name = scope.unwrap_or(&self.instances[instance].type_name);
        let types: &[crate::elab::ElaboratedType] = self.types;
        let Some(ty) = types.iter().find(|t| t.name == type_name) else {
            return Err(self.error("E0401", format!("unknown type '{type_name}'"), span));
        };
        ty.fields
            .iter()
            .find(|f| f.name == field)
            .cloned()
            .ok_or_else(|| self.error("E0401", format!("unknown field '{field}'"), span))
    }

    /// The (instance, field) an rgf target names: a member path whose
    /// prefix evaluates to an instance and whose last segment is the
    /// field; a bare name is a field of the enclosing instance (`me`).
    fn rgf_target_instance_field(
        &mut self,
        target: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<(usize, String, Option<String>), ExecError> {
        match target {
            Expr::MemberAccess { object, name, .. } => {
                let base = self.eval(object, frame, me)?;
                match base {
                    Value::Object(index) => Ok((
                        index,
                        name.clone(),
                        frame.method_owner.clone().filter(|_| me == Some(index)),
                    )),
                    other => Err(self.error(
                        "E0402",
                        format!(
                            "rgf target is not an instance field, got {}",
                            self.value_kind(&other)
                        ),
                        span,
                    )),
                }
            }
            Expr::Ident { name, .. } => {
                if frame.locals.contains_key(name) {
                    return Err(self.error(
                        "E0402",
                        format!("'{name}' is not a field of the enclosing instance"),
                        span,
                    ));
                }
                match me {
                    Some(index) => Ok((index, name.clone(), frame.method_owner.clone())),
                    None => {
                        Err(self.error("E0402", "rgf target requires an enclosing instance", span))
                    }
                }
            }
            Expr::QualifiedField {
                base,
                qualifiers,
                field,
                ..
            } => {
                let Value::Object(index) = self.eval(base, frame, me)? else {
                    return Err(self.error(
                        "E0402",
                        "rgf target requires an object receiver",
                        span,
                    ));
                };
                let Some(view) = self.find_qualified_field_view(index, qualifiers, field) else {
                    return Err(self.error("E0401", format!("unknown field '{field}'"), span));
                };
                if !self.instance_matches_view(index, view, true) {
                    return Err(self.error(
                        "E0413",
                        format!("field '{field}' is not present on the active subtype"),
                        span,
                    ));
                }
                Ok((index, field.clone(), Some(view.name.clone())))
            }
            Expr::Paren { expr, .. } => self.rgf_target_instance_field(expr, frame, me, span),
            _ => Err(self.error("E0402", "rgf target must be a field path", span)),
        }
    }

    fn is_unit_typed(&self, ty: &TypeExpr) -> bool {
        match ty {
            TypeExpr::Named { name, .. } => self
                .types
                .iter()
                .any(|t| &t.name == name && t.kind == DeclarationKind::Unit),
            // A when-qualified unit type is unit-typed as well; its
            // view carries the base's kind.
            TypeExpr::WhenQualified { base, .. } => self.is_unit_typed(base),
            _ => false,
        }
    }

    /// A predeclared value type gen cannot construct (`event`, `file`,
    /// the clause 33 sync structs, ...): the field keeps its NULL
    /// default until the program assigns it. A declared type of the
    /// same name shadows the builtin and generates normally.
    fn is_non_generatable_builtin(&self, ty: &TypeExpr) -> bool {
        let TypeExpr::Named { name, .. } = ty else {
            return false;
        };
        crate::builtins::is_builtin_type(name) && !self.types.iter().any(|t| &t.name == name)
    }

    fn gen_object(&mut self, index: usize, enclosing: &[KeepConstraint]) -> Result<(), ExecError> {
        let type_name = self.instances[index].type_name.clone();
        let types: &[crate::elab::ElaboratedType] = self.types;
        let Some(ty) = types.iter().find(|t| t.name == type_name) else {
            return Err(self.error(
                "E0401",
                format!("unknown type '{type_name}'"),
                origin_span(),
            ));
        };
        let constraints: Vec<_> = ty.constraints.iter().chain(enclosing).collect();
        let checkpoint =
            (!ty.whens.is_empty()).then(|| (self.instances.len(), self.instances[index].clone()));
        let mut passes = generation_constraint_passes(&constraints).peekable();
        while let Some((soft, constraints)) = passes.next() {
            let retry_determinants = ty.fields.iter().any(|field| {
                !field.is_const
                    && !field.no_gen
                    && !ty.when_of.iter().any(|(name, _)| *name == field.name)
                    && types.iter().any(|view| {
                        view.base.as_deref() == Some(&ty.name)
                            && view.when_of.iter().any(|(name, _)| *name == field.name)
                    })
            });
            let mut attempts = if retry_determinants { 32 } else { 1 };
            let outcome = loop {
                let base = self.gen_object_with_constraints(
                    index,
                    ty,
                    enclosing,
                    &constraints,
                    &soft,
                    &[],
                );
                let base_succeeded = base.is_ok();
                let outcome =
                    base.and_then(|()| self.gen_active_subtypes(index, ty, enclosing, &soft, &[]));
                if outcome.is_err()
                    && let Some(checkpoint) = &checkpoint
                {
                    self.restore_generation_candidate(index, checkpoint);
                }
                attempts -= 1;
                if !base_succeeded
                    || attempts == 0
                    || !matches!(
                        outcome,
                        Err(ExecError::Diagnostic(Diagnostic { code: "E0407", .. }))
                    )
                {
                    break outcome;
                }
            };
            match outcome {
                Err(ExecError::Diagnostic(Diagnostic {
                    code: "E0407" | "E0417",
                    ..
                })) if passes.peek().is_some() => continue,
                outcome => return outcome,
            }
        }
        unreachable!("generation always attempts its declared constraints")
    }

    fn gen_active_subtypes(
        &mut self,
        index: usize,
        parent: &'a crate::elab::ElaboratedType,
        enclosing: &[KeepConstraint],
        soft: &SoftSelection,
        fixed: &[crate::ast::Field],
    ) -> Result<(), ExecError> {
        if parent.whens.is_empty() {
            return Ok(());
        }
        let active: Vec<_> = self
            .types
            .iter()
            .filter(|view| {
                !view.when_of.is_empty()
                    && view.base.as_deref() == Some(parent.name.as_str())
                    && self.instance_matches_view(index, view, false)
            })
            .collect();
        let parent_fields = parent
            .fields
            .iter()
            .map(|field| field.name.clone())
            .collect();
        let solved = if active.len() > 1 {
            self.solve_active_siblings(index, parent, &active, enclosing, soft, fixed)?
        } else {
            None
        };
        if active.len() > 1 && solved.is_none() {
            let shared = active
                .iter()
                .flat_map(|view| {
                    view.constraints[parent.constraints.len()..]
                        .iter()
                        .filter(|keep| !keep.is_bind)
                        .flat_map(|keep| {
                            generation_predicates(std::slice::from_ref(&keep.expr))
                                .into_iter()
                                .filter(|expr| shared_generation_predicate(expr, &parent_fields))
                                .map(|expr| KeepConstraint {
                                    expr: expr.clone(),
                                    ..keep.clone()
                                })
                        })
                })
                .collect::<Vec<_>>();
            if !shared.is_empty() {
                let constraints = parent
                    .constraints
                    .iter()
                    .chain(enclosing)
                    .chain(&shared)
                    .filter(|keep| soft.admits(keep))
                    .collect::<Vec<_>>();
                let mut held = fixed.to_vec();
                // Every child selector is fixed by the branch selection already made.
                held.extend(
                    parent
                        .fields
                        .iter()
                        .filter(|field| {
                            self.types.iter().any(|view| {
                                view.base.as_deref() == Some(parent.name.as_str())
                                    && view.when_of.iter().any(|(name, _)| name == &field.name)
                            })
                        })
                        .cloned(),
                );
                self.gen_selected_view(index, parent, enclosing, &constraints, &held)?;
            }
        }
        let descendant_fixed = if active.len() > 1 {
            &parent.fields[..]
        } else {
            fixed
        };
        for (branch, view) in active.iter().enumerate() {
            let fields = &view.fields[parent.fields.len()..];
            let constraints = &view.constraints[parent.constraints.len()..];
            let couples_parent = constraints.iter().any(|keep| {
                !keep.is_bind
                    && !generation_metadata(&keep.expr)
                    && !rgf_field_refs(&keep.expr, &parent_fields).is_empty()
            });
            if active.len() == 1 && couples_parent {
                for field in fields.iter().filter(|field| field.no_gen || field.is_const) {
                    self.read_instance_field(index, Some(&view.name), &field.name)?;
                }
                let constraints = view
                    .constraints
                    .iter()
                    .chain(enclosing)
                    .filter(|keep| soft.admits(keep))
                    .collect::<Vec<_>>();
                self.gen_selected_view(index, view, enclosing, &constraints, fixed)?;
            } else if !fields.is_empty() || !constraints.is_empty() {
                let held = solved.as_ref().map(|scopes| &scopes[branch + 1]);
                self.gen_subtype_fields(index, view, fields, constraints, true, held)?;
            }
            self.gen_active_subtypes(index, view, enclosing, soft, descendant_fixed)?;
        }
        Ok(())
    }

    /// Build one scalar constraint problem for independently active siblings.
    /// The parent contributes one binding per shared field, while each
    /// sibling gets its own bindings even when two declarations share a name.
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn apply_joint_candidate(
        &mut self,
        index: usize,
        problem: &crate::solve::Problem,
        fields: &BTreeMap<String, (usize, &crate::ast::Field, JointFieldKind)>,
        views: &[&crate::elab::ElaboratedType],
        validation: &[(Vec<Expr>, BTreeMap<String, Vec<Expr>>)],
        range_fields: &[Vec<(String, TypeExpr)>],
        parent: &crate::elab::ElaboratedType,
        values: &[i128],
    ) -> Result<Option<Vec<BTreeSet<String>>>, ExecError> {
        let mut held = vec![BTreeSet::new(); views.len()];
        for (variable, value) in problem.vars.iter().zip(values.iter().copied()) {
            let (scope, field, kind) = &fields[&variable.name];
            // Range variables are existential witnesses. The range
            // pass computes their complete sets and concrete values.
            if field.range_gen {
                continue;
            }
            let value = match kind {
                JointFieldKind::Integer => Value::Int(value),
                JointFieldKind::Boolean => Value::Bool(value == 1),
                JointFieldKind::ListLength(element) => self.sample_list(element, value as usize)?,
                JointFieldKind::ListElement { .. } | JointFieldKind::ListSelection => continue,
            };
            self.set_generated_field(index, &views[*scope].name, &field.name, value);
            held[*scope].insert(field.name.clone());
        }
        for (variable, value) in problem.vars.iter().zip(values.iter().copied()) {
            let (scope, field, kind) = &fields[&variable.name];
            let JointFieldKind::ListElement { position, boolean } = kind else {
                continue;
            };
            let Some(Value::List(list)) =
                self.read_instance_field(index, Some(&views[*scope].name), &field.name)?
            else {
                return Ok(None);
            };
            let mut items = list.items.borrow_mut();
            let Some(item) = items.get_mut(*position) else {
                // Slots that belong only to an unselected index are
                // witnesses, and need not be present in the list.
                continue;
            };
            *item = if *boolean {
                Value::Bool(value == 1)
            } else {
                Value::Int(value)
            };
        }
        // Validate in the original scopes and reduce ranges from the
        // committed candidate rather than the solver's witnesses.
        for (scope, (view, (plain, ranges))) in views.iter().zip(validation).enumerate() {
            let mut frame = Frame {
                method_owner: Some(view.name.clone()),
                ..Frame::default()
            };
            let predicates = plain.iter().collect::<Vec<_>>();
            if !self.generation_candidate_matches(
                &predicates,
                Some(&mut frame),
                index,
                view.span,
            )? {
                return Ok(None);
            }
            if scope != 0 {
                self.generate_rgf_fields(index, &range_fields[scope], ranges, view)?;
                held[scope].extend(range_fields[scope].iter().map(|(name, _)| name.clone()));
            }
        }
        for (name, field_ty) in &range_fields[0] {
            let scoped_constraints =
                views
                    .iter()
                    .zip(validation)
                    .flat_map(|(view, (_, ranges))| {
                        ranges
                            .get(name)
                            .into_iter()
                            .flatten()
                            .map(|expr| (*view, expr))
                    });
            self.generate_scoped_rgf_field(index, parent, name, field_ty, scoped_constraints)?;
        }
        for scope in &mut held {
            scope.extend(range_fields[0].iter().map(|(name, _)| name.clone()));
        }
        Ok(Some(held))
    }

    fn solve_active_siblings(
        &mut self,
        index: usize,
        parent: &'a crate::elab::ElaboratedType,
        siblings: &[&'a crate::elab::ElaboratedType],
        enclosing: &[KeepConstraint],
        soft: &SoftSelection,
        fixed: &[crate::ast::Field],
    ) -> Result<Option<Vec<BTreeSet<String>>>, ExecError> {
        let views: Vec<_> = std::iter::once(parent)
            .chain(siblings.iter().copied())
            .collect();
        let range_fields: Vec<Vec<_>> = views
            .iter()
            .enumerate()
            .map(|(scope, view)| {
                let start = if scope == 0 { 0 } else { parent.fields.len() };
                view.fields[start..]
                    .iter()
                    .filter(|field| {
                        field.range_gen
                            && !field.is_static
                            && (scope != 0 || !fixed.iter().any(|held| held.name == field.name))
                    })
                    .map(|field| (field.name.clone(), field.ty.clone()))
                    .collect()
            })
            .collect();
        let selectors: BTreeSet<_> = self
            .types
            .iter()
            .filter(|view| {
                view.base.as_deref() == Some(parent.name.as_str()) && !view.when_of.is_empty()
            })
            .flat_map(|view| view.when_of.iter().map(|(name, _)| name.as_str()))
            .chain(parent.when_of.iter().map(|(name, _)| name.as_str()))
            .collect();
        let constraint_sets: Vec<Vec<&KeepConstraint>> = views
            .iter()
            .enumerate()
            .map(|(scope, view)| {
                if scope == 0 {
                    parent.constraints.iter().chain(enclosing).collect()
                } else {
                    view.constraints[parent.constraints.len()..]
                        .iter()
                        .collect()
                }
            })
            .collect();
        // The soft subsets of the joint problem in GEN-05 priority order
        // (see `SoftSelection`), each narrowing the caller's selection. The
        // last subset drops every soft constraint of the joint problem.
        let admitted: Vec<&KeepConstraint> = constraint_sets
            .iter()
            .flatten()
            .copied()
            .filter(|keep| soft.admits(keep))
            .collect();
        let mut selections = soft_subsets(&admitted)
            .into_iter()
            .map(|inner| soft.narrowed(&inner));
        // Split only when a guard blocks the ordinary translation.
        // Prove every supported choice before relaxing soft constraints.
        let mut joint_soft = selections.next().expect("at least one soft subset");
        let mut pending = vec![BTreeMap::new()];
        let mut declined = false;
        'attempt: loop {
            let Some(guards) = pending.pop() else {
                if declined {
                    return Ok(None);
                }
                if let Some(next) = selections.next() {
                    joint_soft = next;
                    pending.push(BTreeMap::new());
                    continue;
                }
                return Err(self.error(
                    "E0407",
                    format!(
                        "the constraints of active when subtypes of '{}' are unsatisfiable",
                        parent.name
                    ),
                    parent.span,
                ));
            };
            let mut next_guard = None;
            let mut bounds = BTreeMap::new();
            let mut explicit_lengths = BTreeSet::new();
            let mut dynamic_lengths = BTreeMap::new();
            let mut indexed_choices = BTreeMap::new();
            let mut fields = BTreeMap::new();
            let mut expressions = Vec::new();
            let mut validation = Vec::new();
            for (scope, (view, keeps)) in views.iter().zip(&constraint_sets).enumerate() {
                let constraints = keeps
                    .iter()
                    .filter(|keep| !keep.is_bind && joint_soft.admits(keep))
                    .map(|keep| keep.expr.clone())
                    .collect::<Vec<_>>();
                let visible_ranges = if scope == 0 {
                    range_fields[0].clone()
                } else {
                    range_fields[0]
                        .iter()
                        .chain(&range_fields[scope])
                        .cloned()
                        .collect()
                };
                let split = self.split_rgf_constraints(&constraints, &visible_ranges, view.span)?;
                validation.push(split);
                let field_is_fixed = |position: usize, field: &crate::ast::Field| {
                    field.no_gen
                        || field.is_const
                        || selectors.contains(field.name.as_str())
                        || (position < parent.fields.len()
                            && fixed.iter().any(|held| held.name == field.name))
                };
                for mut expr in constraints {
                    let mut bind = |operand: JointOperand<'_>,
                                    required: bool,
                                    span: crate::ast::Span| {
                        let (target, item) = match operand {
                            JointOperand::Field(target, item) => (target, item),
                            JointOperand::Guard(guard) => {
                                if let Some((name, negated)) = named_generation_guard(guard)
                                    && !self.defines.contains_key(name)
                                    && let Some((position, field)) = view
                                        .fields
                                        .iter()
                                        .enumerate()
                                        .find(|(_, field)| field.name == name)
                                    && !field.is_static
                                    && !field.range_gen
                                    && !field_is_fixed(position, field)
                                    && matches!(
                                        self.resolved_hint_type(&field.ty, 0),
                                        Some(TypeExpr::Scalar {
                                            base: ScalarBase::Bool,
                                            ..
                                        })
                                    )
                                {
                                    let owner = if position < parent.fields.len() {
                                        0
                                    } else {
                                        scope
                                    };
                                    let key = (owner, name.to_owned());
                                    if let Some(&value) = guards.get(&key) {
                                        let binding = format!("{owner}:{name}");
                                        let assigned = i64::from(value);
                                        bounds.insert(binding.clone(), (assigned, assigned));
                                        fields.insert(
                                            binding,
                                            (owner, field, JointFieldKind::Boolean),
                                        );
                                        return Some((
                                            Expr::BoolLiteral {
                                                value: value != negated,
                                                span,
                                            },
                                            true,
                                        ));
                                    }
                                    next_guard.get_or_insert(key);
                                    return None;
                                }
                                let fixed_scalar = |name: &str| {
                                    if let Some((position, field)) = view
                                        .fields
                                        .iter()
                                        .enumerate()
                                        .find(|(_, field)| field.name == name)
                                    {
                                        !field.is_static
                                            && field_is_fixed(position, field)
                                            && matches!(
                                                self.resolved_hint_type(&field.ty, 0),
                                                Some(TypeExpr::Scalar { .. })
                                            )
                                    } else {
                                        matches!(
                                            self.defines.get(name),
                                            Some(
                                                Value::Bool(_)
                                                    | Value::Int(_)
                                                    | Value::Real(_)
                                                    | Value::Str(_)
                                            )
                                        ) || predefined_constant(name).is_some()
                                    }
                                };
                                if !fixed_generation_guard(guard, &fixed_scalar) {
                                    return None;
                                }
                                let mut frame = Frame {
                                    method_owner: Some(view.name.clone()),
                                    ..Frame::default()
                                };
                                let Ok(Value::Bool(value)) =
                                    self.eval(guard, &mut frame, Some(index))
                                else {
                                    return None;
                                };
                                return Some((Expr::BoolLiteral { value, span }, true));
                            }
                        };
                        let (name, length) = match target {
                            GenerationTarget::Integer(name) => (name, false),
                            GenerationTarget::ListLength(name) => (name, true),
                        };
                        let Some(position) =
                            view.fields.iter().position(|field| field.name == name)
                        else {
                            if length {
                                return None;
                            }
                            return match self.defines.get(name) {
                                Some(Value::Int(value)) => Some(*value),
                                Some(_) => None,
                                None => predefined_constant(name),
                            }
                            .map(|value| {
                                (
                                    Expr::IntLiteral {
                                        text: value.to_string(),
                                        span,
                                    },
                                    false,
                                )
                            });
                        };
                        let field = &view.fields[position];
                        let item = if let Some(item) = item {
                            let is_fixed_name = |name: &str| match view
                                .fields
                                .iter()
                                .enumerate()
                                .find(|(_, field)| field.name == name)
                            {
                                Some((position, field)) => {
                                    !field.is_static && field_is_fixed(position, field)
                                }
                                None => {
                                    matches!(self.defines.get(name), Some(Value::Int(_)))
                                        || predefined_constant(name).is_some()
                                }
                            };
                            let mut frame = Frame {
                                method_owner: Some(view.name.clone()),
                                ..Frame::default()
                            };
                            if !fixed_generation_index(item, &is_fixed_name) {
                                if !required || field.is_static || field.range_gen {
                                    return None;
                                }
                                let index_expr = generated_index(item, &is_fixed_name)?;
                                // Bound each side before combining them. A small
                                // net offset alone does not rule out intermediate
                                // wraparound in the original typed expression.
                                let nonnegative_terms = index_expr.fixed_offsets.len() > 1
                                    || !index_expr.nested_differences.is_empty();
                                let mut offsets = [0, 0];
                                let mut fixed_terms = Vec::new();
                                for (expr, sign) in index_expr.fixed_offsets {
                                    let Ok(Value::Int(value)) =
                                        self.eval(expr, &mut frame, Some(index))
                                    else {
                                        return None;
                                    };
                                    if !(0..MAX_GENERATED_LIST_LENGTH).contains(&value) {
                                        return None;
                                    }
                                    fixed_terms.push(value * i128::from(sign));
                                    let side = &mut offsets[usize::from(sign < 0)];
                                    *side += value;
                                    if *side >= MAX_GENERATED_LIST_LENGTH {
                                        return None;
                                    }
                                }
                                let offset = offsets[0] - offsets[1];
                                let Some(TypeExpr::List { element, .. }) =
                                    self.resolved_hint_type(&field.ty, 0)
                                else {
                                    return None;
                                };
                                let boolean = matches!(
                                    self.resolved_hint_type(&element, 0),
                                    Some(TypeExpr::Scalar {
                                        base: ScalarBase::Bool,
                                        ..
                                    })
                                );
                                let direct_index = scoped_field_name(item).is_some();
                                let signed_index = index_expr.fields.len() == 1
                                    && index_expr.fields[0].stride.is_none();
                                let mut first_slot = offset;
                                let mut last_slot = offset;
                                let mut index_terms = BTreeMap::new();
                                let mut field_bounds = Vec::new();
                                for term in index_expr.fields {
                                    let index_name = term.name;
                                    let index_position = view
                                        .fields
                                        .iter()
                                        .position(|field| field.name == index_name)?;
                                    let index_field = &view.fields[index_position];
                                    if index_field.is_static
                                        || index_field.range_gen
                                        || field_is_fixed(index_position, index_field)
                                    {
                                        return None;
                                    }
                                    let (low, high) = self
                                        .generation_int_range(&index_field.ty)
                                        .ok()
                                        .flatten()?;
                                    if high >= MAX_GENERATED_LIST_LENGTH
                                        || (low < 0
                                            && (!signed_index
                                                || nonnegative_terms
                                                || low < -MAX_GENERATED_LIST_LENGTH))
                                    {
                                        return None;
                                    }
                                    // A mandatory direct index can only select a nonnegative
                                    // slot. Keep wholly negative domains for the empty choice.
                                    let low = if direct_index && high >= 0 {
                                        low.max(0)
                                    } else {
                                        low
                                    };
                                    let stride = if let Some(expr) = term.stride {
                                        let Ok(Value::Int(stride)) =
                                            self.eval(expr, &mut frame, Some(index))
                                        else {
                                            return None;
                                        };
                                        if !(1..=MAX_JOINT_INDEX_CHOICES).contains(&stride) {
                                            return None;
                                        }
                                        stride as i64
                                    } else {
                                        1
                                    };
                                    let coefficient = term.sign * stride;
                                    let a = low * i128::from(coefficient);
                                    let b = high * i128::from(coefficient);
                                    field_bounds.push((a.min(b), a.max(b)));
                                    first_slot = first_slot.checked_add(a.min(b))?;
                                    last_slot = last_slot.checked_add(a.max(b))?;
                                    let index_scope = if index_position < parent.fields.len() {
                                        0
                                    } else {
                                        scope
                                    };
                                    let binding = format!("{index_scope}:{index_name}");
                                    bounds
                                        .entry(binding.clone())
                                        .and_modify(|(lower, _): &mut (i64, i64)| {
                                            *lower = (*lower).max(low as i64)
                                        })
                                        .or_insert((low as i64, high as i64));
                                    fields.entry(binding.clone()).or_insert((
                                        index_scope,
                                        index_field,
                                        JointFieldKind::Integer,
                                    ));
                                    *index_terms.entry(binding).or_insert(0) += coefficient;
                                }
                                // A nested unsigned subtraction can wrap before
                                // a wider or untyped outer operator sees it.
                                // Use affine lowering only when every interior
                                // difference stays nonnegative over the domains.
                                for difference in index_expr.nested_differences {
                                    let fixed: i128 =
                                        fixed_terms[difference.fixed_terms].iter().sum();
                                    let fields = &field_bounds[difference.fields];
                                    let lower = if difference.sign > 0 {
                                        fixed + fields.iter().map(|(low, _)| low).sum::<i128>()
                                    } else {
                                        -fixed - fields.iter().map(|(_, high)| high).sum::<i128>()
                                    };
                                    if lower < 0 {
                                        return None;
                                    }
                                }
                                // Small negative differences are either negative at
                                // runtime or wrap above the maximum list length.
                                let first_slot = first_slot.max(0);
                                if last_slot >= MAX_GENERATED_LIST_LENGTH
                                    || last_slot - first_slot >= MAX_JOINT_INDEX_CHOICES
                                {
                                    return None;
                                }
                                let list_scope = if position < parent.fields.len() {
                                    0
                                } else {
                                    scope
                                };
                                let list_binding = format!("{list_scope}:{name}");
                                index_terms.retain(|_, coefficient| *coefficient != 0);
                                let index_key = index_terms
                                    .iter()
                                    .map(|(binding, coefficient)| match coefficient {
                                        1 => binding.clone(),
                                        _ => format!("{coefficient}*{binding}"),
                                    })
                                    .collect::<Vec<_>>()
                                    .join("+");
                                let selected = format!("{list_binding}[{index_key}+{offset}]");
                                use crate::solve::{BoolNode, Cmp, Linear};
                                let index_terms: Vec<_> = index_terms.into_iter().collect();
                                let slot_matches = |slot| {
                                    BoolNode::Atom(Linear {
                                        terms: index_terms.clone(),
                                        rhs: slot - offset as i64,
                                        cmp: Cmp::Eq,
                                    })
                                };
                                let element_bounds = if field_is_fixed(position, field) {
                                    let Some(Value::List(list)) = self
                                        .read_instance_field(index, Some(&view.name), name)
                                        .ok()?
                                    else {
                                        return None;
                                    };
                                    let items = list.items.borrow();
                                    let slots: Vec<_> = items
                                        .iter()
                                        .enumerate()
                                        .take((last_slot + 1).max(0) as usize)
                                        .skip(first_slot as usize)
                                        .map(|(slot, value)| {
                                            let value = match (boolean, value) {
                                                (true, Value::Bool(value)) => i64::from(*value),
                                                (false, Value::Int(value)) => {
                                                    i64::try_from(*value).ok()?
                                                }
                                                _ => return None,
                                            };
                                            Some((slot as i64, value))
                                        })
                                        .collect::<Option<_>>()?;
                                    let min =
                                        slots.iter().map(|(_, value)| *value).min().unwrap_or(0);
                                    let max =
                                        slots.iter().map(|(_, value)| *value).max().unwrap_or(0);
                                    indexed_choices.entry(selected.clone()).or_insert_with(|| {
                                        BoolNode::Any(
                                            slots
                                                .into_iter()
                                                .map(|(slot, value)| {
                                                    BoolNode::All(vec![
                                                        slot_matches(slot),
                                                        BoolNode::Atom(Linear {
                                                            terms: vec![(selected.clone(), 1)],
                                                            rhs: value,
                                                            cmp: Cmp::Eq,
                                                        }),
                                                    ])
                                                })
                                                .collect(),
                                        )
                                    });
                                    (min, max)
                                } else {
                                    let (element_low, element_high) = if boolean {
                                        (0, 1)
                                    } else {
                                        self.generation_int_range(&element).ok().flatten()?
                                    };
                                    let element_bounds = (
                                        i64::try_from(element_low).ok()?,
                                        i64::try_from(element_high).ok()?,
                                    );
                                    bounds
                                        .entry(list_binding.clone())
                                        .or_insert((0, MAX_GENERATED_LIST_LENGTH as i64));
                                    fields.entry(list_binding.clone()).or_insert((
                                        list_scope,
                                        field,
                                        JointFieldKind::ListLength(*element),
                                    ));
                                    let length_limit = (last_slot + 1).max(0) as i64;
                                    dynamic_lengths
                                        .entry(list_binding.clone())
                                        .and_modify(|limit: &mut i64| {
                                            *limit = (*limit).max(length_limit)
                                        })
                                        .or_insert(length_limit);
                                    indexed_choices.entry(selected.clone()).or_insert_with(|| {
                                        BoolNode::Any(
                                            (first_slot as i64..=last_slot as i64)
                                                .map(|slot| {
                                                    let binding = format!("{list_binding}[{slot}]");
                                                    bounds
                                                        .entry(binding.clone())
                                                        .or_insert(element_bounds);
                                                    fields.entry(binding.clone()).or_insert((
                                                        list_scope,
                                                        field,
                                                        JointFieldKind::ListElement {
                                                            position: slot as usize,
                                                            boolean,
                                                        },
                                                    ));
                                                    BoolNode::All(vec![
                                                        slot_matches(slot),
                                                        BoolNode::Atom(Linear {
                                                            terms: vec![
                                                                (selected.clone(), 1),
                                                                (binding, -1),
                                                            ],
                                                            rhs: 0,
                                                            cmp: Cmp::Eq,
                                                        }),
                                                        BoolNode::Atom(Linear {
                                                            terms: vec![(list_binding.clone(), 1)],
                                                            rhs: slot + 1,
                                                            cmp: Cmp::Ge,
                                                        }),
                                                    ])
                                                })
                                                .collect(),
                                        )
                                    });
                                    element_bounds
                                };
                                bounds.entry(selected.clone()).or_insert(element_bounds);
                                fields.entry(selected.clone()).or_insert((
                                    list_scope,
                                    field,
                                    JointFieldKind::ListSelection,
                                ));
                                return Some((
                                    Expr::Ident {
                                        name: selected,
                                        span,
                                    },
                                    boolean,
                                ));
                            }
                            let Ok(Value::Int(value)) = self.eval(item, &mut frame, Some(index))
                            else {
                                return None;
                            };
                            Some(usize::try_from(value).ok()?)
                        } else {
                            None
                        };
                        let kind = match (length, self.resolved_hint_type(&field.ty, 0)) {
                            (true, Some(TypeExpr::List { element, .. })) => {
                                if let Some(position) = item {
                                    let boolean = matches!(
                                        self.resolved_hint_type(&element, 0),
                                        Some(TypeExpr::Scalar {
                                            base: ScalarBase::Bool,
                                            ..
                                        })
                                    );
                                    JointFieldKind::ListElement { position, boolean }
                                } else {
                                    JointFieldKind::ListLength(*element)
                                }
                            }
                            (true, _) => return None,
                            (
                                false,
                                Some(TypeExpr::Scalar {
                                    base: ScalarBase::Bool,
                                    ..
                                }),
                            ) => JointFieldKind::Boolean,
                            _ => JointFieldKind::Integer,
                        };
                        let boolean = matches!(
                            kind,
                            JointFieldKind::Boolean
                                | JointFieldKind::ListElement { boolean: true, .. }
                        );
                        let owner = if position < parent.fields.len() {
                            0
                        } else {
                            scope
                        };
                        if field.is_static
                            || (field.range_gen
                                && !range_fields[owner]
                                    .iter()
                                    .any(|(name, _)| name == &field.name))
                        {
                            return None;
                        }
                        if field_is_fixed(position, field) {
                            let instance = &self.instances[index];
                            let value = self
                                .subtype_field_slot(index, Some(&view.name), name)
                                .and_then(|(slot, _)| instance.subtype_fields.get(&slot))
                                .or_else(|| instance.get(name));
                            let constant = match (&kind, value) {
                                (JointFieldKind::ListLength(_), Some(Value::List(list))) => {
                                    list.items.borrow().len().to_string()
                                }
                                (
                                    JointFieldKind::ListElement { position, boolean },
                                    Some(Value::List(list)),
                                ) => match (boolean, list.items.borrow().get(*position)?) {
                                    (false, Value::Int(value)) => value.to_string(),
                                    (true, Value::Bool(value)) => u8::from(*value).to_string(),
                                    _ => return None,
                                },
                                (JointFieldKind::Integer, Some(Value::Int(value))) => {
                                    value.to_string()
                                }
                                (JointFieldKind::Boolean, Some(Value::Bool(value))) => {
                                    u8::from(*value).to_string()
                                }
                                _ => return None,
                            };
                            return Some((
                                Expr::IntLiteral {
                                    text: constant,
                                    span,
                                },
                                boolean,
                            ));
                        }
                        let scope = owner;
                        let field_binding = format!("{scope}:{name}");
                        let (binding, low, high) = match &kind {
                            JointFieldKind::Integer => {
                                let (low, high) =
                                    self.generation_int_range(&field.ty).ok().flatten()?;
                                (field_binding, low, high)
                            }
                            JointFieldKind::Boolean => (field_binding, 0, 1),
                            JointFieldKind::ListSelection => {
                                unreachable!("selection bindings are lowered separately")
                            }
                            JointFieldKind::ListLength(_) => {
                                explicit_lengths.insert(field_binding.clone());
                                (field_binding, 0, MAX_GENERATED_LIST_LENGTH)
                            }
                            JointFieldKind::ListElement { position, boolean } => {
                                let Some(TypeExpr::List { element, .. }) =
                                    self.resolved_hint_type(&field.ty, 0)
                                else {
                                    return None;
                                };
                                let (low, high) = if *boolean {
                                    (0, 1)
                                } else {
                                    self.generation_int_range(&element).ok().flatten()?
                                };
                                let required_length =
                                    i64::try_from(*position).ok()?.checked_add(1)?;
                                if i128::from(required_length) > MAX_GENERATED_LIST_LENGTH {
                                    return None;
                                }
                                bounds
                                    .entry(field_binding.clone())
                                    .and_modify(|(min, _): &mut (i64, i64)| {
                                        *min = (*min).max(required_length);
                                    })
                                    .or_insert((required_length, MAX_GENERATED_LIST_LENGTH as i64));
                                let binding = format!("{field_binding}[{position}]");
                                fields.entry(field_binding).or_insert((
                                    scope,
                                    field,
                                    JointFieldKind::ListLength(*element),
                                ));
                                (binding, low, high)
                            }
                        };
                        let interval = (i64::try_from(low).ok()?, i64::try_from(high).ok()?);
                        bounds.entry(binding.clone()).or_insert(interval);
                        fields.insert(binding.clone(), (scope, field, kind));
                        Some((
                            Expr::Ident {
                                name: binding,
                                span,
                            },
                            boolean,
                        ))
                    };
                    if !scope_generation_expr(&mut expr, true, true, &mut bind) {
                        match next_guard.take() {
                            Some(key) if guards.len() < MAX_JOINT_GUARDS => {
                                let mut alternate = guards.clone();
                                let preferred = (self.seed >> guards.len()) & 1 != 0;
                                alternate.insert(key.clone(), !preferred);
                                pending.push(alternate);
                                let mut first = guards;
                                first.insert(key, preferred);
                                pending.push(first);
                            }
                            _ => declined = true,
                        }
                        continue 'attempt;
                    }
                    next_guard = None;
                    expressions.push(expr);
                }
            }
            let inherited_used = validation.iter().skip(1).any(|(_, ranges)| {
                range_fields[0]
                    .iter()
                    .any(|(name, _)| ranges.contains_key(name))
            });
            if !inherited_used && fields.values().all(|(scope, _, _)| *scope == 0) {
                declined = true;
                continue 'attempt;
            }
            // Index-only lists need no elements beyond the largest
            // referenced slot. Fixed indexes already impose that length.
            for (binding, (_, _, kind)) in &fields {
                if matches!(kind, JointFieldKind::ListLength(_))
                    && !explicit_lengths.contains(binding)
                {
                    let bounds = bounds
                        .get_mut(binding)
                        .expect("every joint field has bounds");
                    bounds.1 = dynamic_lengths
                        .get(binding)
                        .copied()
                        .unwrap_or(bounds.0)
                        .max(bounds.0);
                }
            }
            let Ok(mut problem) = crate::solve::translate(&expressions, &bounds) else {
                declined = true;
                continue 'attempt;
            };
            problem.constraints.extend(indexed_choices.into_values());
            let assignment = match self.solver.solve(&problem, self.seed) {
                crate::solve::SolveOutcome::Unsupported => {
                    crate::solve::solve_with_linear_bounds(&problem, self.seed)
                }
                outcome => outcome,
            };
            let solver_values = match assignment {
                crate::solve::SolveOutcome::Solved(values)
                    if values.len() == problem.vars.len()
                        && problem.vars.iter().zip(&values).all(|(var, value)| {
                            (i128::from(var.lower)..=i128::from(var.upper)).contains(value)
                        }) =>
                {
                    Some(values)
                }
                crate::solve::SolveOutcome::Unsat if !crate::solve::precision_safe(&problem) => {
                    None
                }
                crate::solve::SolveOutcome::Unsat => continue 'attempt,
                _ => {
                    declined = true;
                    continue 'attempt;
                }
            };
            let checkpoint = (self.instances.len(), self.instances[index].clone());
            if let Some(values) = solver_values {
                match self.apply_joint_candidate(
                    index,
                    &problem,
                    &fields,
                    &views,
                    &validation,
                    &range_fields,
                    parent,
                    &values,
                ) {
                    Ok(Some(held)) => return Ok(Some(held)),
                    Ok(None) | Err(ExecError::Diagnostic(_)) => {
                        self.restore_generation_candidate(index, &checkpoint);
                    }
                    Err(error) => {
                        self.restore_generation_candidate(index, &checkpoint);
                        return Err(error);
                    }
                }
            }

            // The mathematical solver can report Unsat for a problem whose
            // wrapped 32-bit semantics still has a solution. Search bounded
            // domains with the interpreter's own candidate validation so
            // the fallback preserves the actual generation semantics.
            let mut ranges = Vec::with_capacity(problem.vars.len());
            let mut combinations: u128 = 1;
            let mut searchable = !problem.vars.is_empty();
            for var in &problem.vars {
                let width = (i128::from(var.upper) - i128::from(var.lower) + 1).max(0) as u128;
                combinations = combinations.saturating_mul(width.max(1));
                if width == 0 || combinations > 262_144 {
                    searchable = false;
                    break;
                }
                ranges.push((var.lower, var.upper));
            }
            if searchable {
                let mut candidate: Vec<i128> =
                    ranges.iter().map(|(lower, _)| i128::from(*lower)).collect();
                loop {
                    match self.apply_joint_candidate(
                        index,
                        &problem,
                        &fields,
                        &views,
                        &validation,
                        &range_fields,
                        parent,
                        &candidate,
                    ) {
                        Ok(Some(held)) => return Ok(Some(held)),
                        Ok(None) | Err(ExecError::Diagnostic(_)) => {
                            self.restore_generation_candidate(index, &checkpoint);
                        }
                        Err(error) => {
                            self.restore_generation_candidate(index, &checkpoint);
                            return Err(error);
                        }
                    }
                    if !next_assignment(&mut candidate, &ranges) {
                        break;
                    }
                }
                // Exhaustive search over the bounded domain proved there
                // is no assignment under the interpreter's own semantics.
                continue 'attempt;
            }
            self.restore_generation_candidate(index, &checkpoint);
            continue 'attempt;
        }
    }

    fn gen_selected_view(
        &mut self,
        index: usize,
        view: &crate::elab::ElaboratedType,
        enclosing: &[KeepConstraint],
        constraints: &[&KeepConstraint],
        fixed: &[crate::ast::Field],
    ) -> Result<(), ExecError> {
        let checkpoint = (self.instances.len(), self.instances[index].clone());
        let mut passes = generation_constraint_passes(constraints).peekable();
        while let Some((soft, expressions)) = passes.next() {
            match self.gen_object_with_constraints(
                index,
                view,
                enclosing,
                &expressions,
                &soft,
                fixed,
            ) {
                Err(ExecError::Diagnostic(Diagnostic {
                    code: "E0407" | "E0417",
                    ..
                })) if passes.peek().is_some() => {
                    self.restore_generation_candidate(index, &checkpoint)
                }
                result => return result,
            }
        }
        unreachable!("generation always attempts its declared constraints")
    }

    fn restore_generation_candidate(&mut self, index: usize, checkpoint: &(usize, ObjectInstance)) {
        self.instances.truncate(checkpoint.0);
        self.instances[index] = checkpoint.1.clone();
    }

    fn set_generated_field(&mut self, index: usize, view: &str, name: &str, value: Value) {
        if let Some((slot, _)) = self.subtype_field_slot(index, Some(view), name) {
            self.instances[index].subtype_fields.insert(slot, value);
        } else {
            self.instances[index].set(name, value);
        }
    }

    fn gen_subtype_fields(
        &mut self,
        index: usize,
        view: &'a crate::elab::ElaboratedType,
        added: &[crate::ast::Field],
        constraints: &[KeepConstraint],
        regenerate: bool,
        held: Option<&BTreeSet<String>>,
    ) -> Result<(), ExecError> {
        let mut fields = Vec::new();
        let mut rgf_fields: Vec<_> = view.fields[..view.fields.len() - added.len()]
            .iter()
            .filter(|field| field.range_gen && held.is_some_and(|held| held.contains(&field.name)))
            .map(|field| (field.name.clone(), field.ty.clone()))
            .collect();
        for field in added {
            let Some((slot, _)) = self.subtype_field_slot(index, Some(&view.name), &field.name)
            else {
                continue;
            };
            let present = self.instances[index].subtype_fields.contains_key(&slot);
            let generative = !field.no_gen && !field.is_const;
            if !present {
                let value = if generative {
                    Value::Void
                } else {
                    self.initial_field_value(field)?
                };
                self.instances[index].subtype_fields.insert(slot, value);
            }
            let regenerate_field =
                regenerate && held.is_none_or(|held| !held.contains(&field.name));
            if generative
                && (regenerate_field
                    || !present
                    || (field.range_gen && held.is_some_and(|held| held.contains(&field.name))))
            {
                let layout = (field.name.clone(), field.ty.clone());
                if field.range_gen {
                    rgf_fields.push(layout);
                } else {
                    fields.push((slot, layout));
                }
            }
        }
        let ranges_to_generate: Vec<_> = rgf_fields
            .iter()
            .filter(|(name, _)| held.is_none_or(|held| !held.contains(name)))
            .cloned()
            .collect();
        let field_types: Vec<_> = fields.iter().map(|(_, field)| field.clone()).collect();
        let constraints: Vec<_> = constraints.iter().collect();
        let mut frame = Frame {
            method_owner: Some(view.name.clone()),
            ..Frame::default()
        };
        for (_, constraints) in generation_constraint_passes(&constraints) {
            let (plain, per_field) =
                self.split_rgf_constraints(&constraints, &rgf_fields, view.span)?;
            let mut sampling = plain.clone();
            for expr in &mut sampling {
                fold_generation_integers(expr, &|name| {
                    if added.iter().any(|field| field.name == name)
                        && held.is_none_or(|held| !held.contains(name))
                    {
                        return None;
                    }
                    let instance = &self.instances[index];
                    let value = self
                        .subtype_field_slot(index, Some(&view.name), name)
                        .and_then(|(slot, _)| instance.subtype_fields.get(&slot))
                        .or_else(|| instance.get(name));
                    match value {
                        Some(Value::Int(value)) => Some(*value),
                        _ => None,
                    }
                });
            }
            let base_domains = self.constraint_domains(&sampling, &field_types)?;
            let predicates = generation_predicates(&plain);
            let attempts = if fields.is_empty() { 1 } else { 1000 };
            for _ in 0..attempts {
                let domains = self.draw_selects(&base_domains);
                let len = self.instances.len();
                let saved = self.instances[index].subtype_fields.clone();
                let saved_rgf = self.instances[index].subtype_rgf.clone();
                let outcome = (|| {
                    let alternative_domains =
                        self.sample_integer_alternatives(&domains.integer_alternatives);
                    for (slot, (name, ty)) in &fields {
                        let value = match alternative_domains.get(name) {
                            Some(allowed) => self.sample_int_in(ty, allowed)?,
                            None => self.sample_generation_field(name, ty, &domains)?,
                        };
                        self.instances[index].subtype_fields.insert(*slot, value);
                    }
                    self.generation_candidate_matches(
                        &predicates,
                        Some(&mut frame),
                        index,
                        view.span,
                    )
                })();
                if matches!(outcome, Ok(true)) {
                    match self.generate_rgf_fields(index, &ranges_to_generate, &per_field, view) {
                        Ok(()) => return Ok(()),
                        Err(ExecError::Diagnostic(Diagnostic { code: "E0407", .. })) => {}
                        Err(error) => return Err(error),
                    }
                }
                self.instances[index].subtype_fields = saved;
                self.instances[index].subtype_rgf = saved_rgf;
                self.instances.truncate(len);
                outcome?;
            }
        }
        Err(self.error(
            "E0407",
            format!(
                "no solution found for the constraints of when subtype '{}'",
                view.name
            ),
            view.span,
        ))
    }

    fn gen_object_with_constraints(
        &mut self,
        index: usize,
        ty: &crate::elab::ElaboratedType,
        enclosing: &[KeepConstraint],
        constraints: &[Expr],
        soft: &SoftSelection,
        fixed: &[crate::ast::Field],
    ) -> Result<(), ExecError> {
        let type_name = &ty.name;
        let type_span = ty.span;
        let dynamic = self.instances[index].type_name != ty.name;
        let joint = dynamic || !fixed.is_empty();
        let is_fixed = |name: &str| fixed.iter().any(|field| field.name == name);
        let mut frame = Frame {
            method_owner: dynamic.then(|| ty.name.clone()),
            ..Frame::default()
        };
        // Keep the sampled selector values stable while solving the selected view.
        let nominal = &self.instances[index].type_name;
        let selectors: BTreeSet<_> = if dynamic {
            self.types
                .iter()
                .filter(|view| !view.when_of.is_empty() && view.base.as_deref() == Some(nominal))
                .flat_map(|view| view.when_of.iter().map(|(name, _)| name.as_str()))
                .collect()
        } else {
            BTreeSet::new()
        };
        let referenced = if joint {
            let names = ty.fields.iter().map(|field| field.name.clone()).collect();
            constraints
                .iter()
                .flat_map(|expr| rgf_field_refs(expr, &names))
                .collect::<BTreeSet<_>>()
        } else {
            BTreeSet::new()
        };
        // The range-generated (`~`) fields (clause 6.9.7), declaration
        // order. They are excluded from sampling below exactly like `!`
        // fields: their values come from the reduced-set pass after the
        // other fields are concrete (10.3.13).
        let rgf_fields: Vec<(String, TypeExpr)> = ty
            .fields
            .iter()
            .filter(|field| field.range_gen && !field.is_static && !is_fixed(&field.name))
            .map(|field| (field.name.clone(), field.ty.clone()))
            .collect();
        // `!` fields keep their value; instance (unit-typed) fields are
        // not generated — they are instantiated structurally. A `const`
        // field keeps its value too: it is initialised once (by its init
        // value, in `init()`, or by `do_unpack()` — clause 6.9.4), so
        // generation must not overwrite it. A static field is not an
        // instance member at all (clause 6.9.3) and is never generated.
        // A subtype view's determinant fields are fixed by the view
        // (6.7) and are not sampled. A `~` field is not sampled either —
        // see the reduced-set pass below.
        let field_types: Vec<(String, TypeExpr)> = ty
            .fields
            .iter()
            .filter(|field| {
                !field.no_gen
                    && !field.range_gen
                    && !field.is_const
                    && !field.is_static
                    && !self.is_unit_typed(&field.ty)
                    && !self.is_non_generatable_builtin(&field.ty)
                    && !ty.when_of.iter().any(|(id, _)| id == &field.name)
                    && !selectors.contains(field.name.as_str())
                    && !is_fixed(&field.name)
                    && (!joint
                        || referenced.contains(&field.name)
                        || self
                            .subtype_field_slot(index, Some(type_name), &field.name)
                            .is_some())
            })
            .map(|field| (field.name.clone(), field.ty.clone()))
            .collect();
        // The clause 10.5.8 chosen_from constraints of this type: each
        // must target one of the type's own generative fields (a deeper
        // target path is applied by generating the field path explicitly,
        // `gen h.p`; there is no ICFS machinery in this stage for the
        // target to participate in). A chosen_from declared under a
        // `when` subtype, or with a target that is not a simple field
        // path of this type, is an unsupported shape.
        let mut chosen_specs: Vec<(String, Expr)> = Vec::new();
        for constraint in constraints {
            // The bind constraints are filtered out at the collection
            // site; every entry here is a plain constraint expression.
            let Expr::ChosenFrom { target, list, .. } = constraint else {
                continue;
            };
            if !dynamic && !ty.when_of.is_empty() {
                return Err(self.error(
                    "E0402",
                    "chosen_from is not allowed under a when subtype (10.5.8)",
                    constraint.span(),
                ));
            }
            let Some(segments) = constraint_path_segments(target) else {
                return Err(self.error(
                    "E0402",
                    "chosen_from target must be a simple field path (10.5.8)",
                    constraint.span(),
                ));
            };
            let [field] = segments.as_slice() else {
                return Err(self.error(
                    "E0402",
                    format!(
                        "chosen_from target '{}' must be a field of '{type_name}' (10.5.8); deeper target paths are applied by generating the field path",
                        segments.join(".")
                    ),
                    constraint.span(),
                ));
            };
            if !is_fixed(field) {
                chosen_specs.push((field.clone(), list.as_ref().clone()));
            }
        }
        let chosen_names: std::collections::BTreeSet<String> = chosen_specs
            .iter()
            .map(|(field, _)| field.clone())
            .collect();
        let (plain_constraints, per_field) =
            self.split_rgf_constraints(constraints, &rgf_fields, type_span)?;
        // Simple range/equality constraints narrow the per-field sampling
        // domains; everything else is enforced by the rejection predicate.
        let base_domains = self.constraint_domains(&plain_constraints, &field_types)?;
        let predicates = generation_predicates(&plain_constraints);
        let checkpoint = joint.then(|| (self.instances.len(), self.instances[index].clone()));
        // Solver-backed path: linear problems go to the backend
        // conjunction solver (pumpkin with the cargo feature; without it
        // the outcome is Unsupported), non-linear problems to the
        // bounded enumeration solver in every build.
        if let Some(assignment) = self.try_solve_fields(
            &field_types,
            &plain_constraints,
            type_name,
            type_span,
            joint,
        )? {
            let domains = self.draw_selects(&base_domains);
            for (name, field_ty) in &field_types {
                match assignment.iter().find(|(assigned, _)| assigned == name) {
                    Some((_, value)) => {
                        self.set_generated_field(index, type_name, name, Value::Int(*value));
                    }
                    None => {
                        // A chosen_from target is assigned a list element
                        // below, not sampled.
                        if chosen_names.contains(name) {
                            continue;
                        }
                        let value = self.sample_generation_field(name, field_ty, &domains)?;
                        self.set_generated_field(index, type_name, name, value);
                    }
                }
            }
            for (field, list_expr) in &chosen_specs {
                let other =
                    self.chosen_from_other_constraints(index, std::slice::from_ref(field), soft);
                let mut other = other;
                other.extend(
                    enclosing
                        .iter()
                        .filter(|keep| soft.admits(keep))
                        .filter(|keep| expr_extends_path(&keep.expr, std::slice::from_ref(field)))
                        .map(|keep| (index, keep.clone())),
                );
                self.gen_chosen_from(
                    index,
                    std::slice::from_ref(field),
                    list_expr,
                    &other,
                    false,
                    type_span,
                )?;
            }
            match self.generate_rgf_fields(index, &rgf_fields, &per_field, ty) {
                Err(ExecError::Diagnostic(Diagnostic { code: "E0407", .. }))
                    if let Some(checkpoint) = &checkpoint =>
                {
                    self.restore_generation_candidate(index, checkpoint)
                }
                result => return result,
            }
        }
        let equalities = if joint {
            self.joint_field_equalities(&field_types, &predicates)?
        } else {
            Vec::new()
        };
        for _ in 0..1000 {
            let domains = self.draw_selects(&base_domains);
            let mut alternative_domains =
                self.sample_integer_alternatives(&domains.integer_alternatives);
            for (names, natural) in &equalities {
                let allowed = names.iter().fold(natural.clone(), |allowed, name| {
                    let bounds = alternative_domains
                        .get(name)
                        .or_else(|| domains.integers.get(name));
                    if let Some(bounds) = bounds {
                        intersect_interval_sets(&allowed, bounds)
                    } else {
                        allowed
                    }
                });
                if let Some(value) = self.draw_integer_domain(&allowed) {
                    for name in names {
                        alternative_domains.insert(name.clone(), vec![(value, value)]);
                    }
                }
            }
            for (name, field_ty) in &field_types {
                // A chosen_from target is assigned a list element after
                // the other fields are sampled (so co-constraints see
                // their values), not sampled here.
                if chosen_names.contains(name) {
                    continue;
                }
                let value = match alternative_domains.get(name) {
                    Some(allowed) => self.sample_int_in(field_ty, allowed)?,
                    None => self.sample_generation_field(name, field_ty, &domains)?,
                };
                self.set_generated_field(index, type_name, name, value);
            }
            // Clause 10.5.8: assign each chosen_from target now — the
            // other fields carry their sampled values, so the constraints
            // co-constraining paths through the target and another field
            // evaluate meaningfully.
            for (field, list_expr) in &chosen_specs {
                let other =
                    self.chosen_from_other_constraints(index, std::slice::from_ref(field), soft);
                let mut other = other;
                other.extend(
                    enclosing
                        .iter()
                        .filter(|keep| soft.admits(keep))
                        .filter(|keep| expr_extends_path(&keep.expr, std::slice::from_ref(field)))
                        .map(|keep| (index, keep.clone())),
                );
                self.gen_chosen_from(
                    index,
                    std::slice::from_ref(field),
                    list_expr,
                    &other,
                    false,
                    type_span,
                )?;
            }
            if self.generation_candidate_matches(&predicates, Some(&mut frame), index, type_span)? {
                match self.generate_rgf_fields(index, &rgf_fields, &per_field, ty) {
                    Err(ExecError::Diagnostic(Diagnostic { code: "E0407", .. })) if joint => {}
                    result => return result,
                }
            }
            if let Some(checkpoint) = &checkpoint {
                self.restore_generation_candidate(index, checkpoint);
            }
        }
        Err(self.error(
            "E0407",
            format!("no solution found for the constraints of '{type_name}' after 1000 attempts"),
            type_span,
        ))
    }

    /// Sample fields tied by bare integer equalities from one shared domain
    /// when the backend cannot handle the wider problem.
    fn joint_field_equalities(
        &self,
        field_types: &[(String, TypeExpr)],
        predicates: &[&Expr],
    ) -> Result<Vec<SharedIntegerDomain>, ExecError> {
        let mut integer_bounds = BTreeMap::new();
        for (name, ty) in field_types {
            if let Some(bounds) = self.generation_int_range(ty)? {
                integer_bounds.insert(name, bounds);
            }
        }
        let mut groups: Vec<BTreeSet<String>> = Vec::new();
        for predicate in predicates {
            let Expr::Binary {
                op: BinaryOp::Eq,
                lhs,
                rhs,
                ..
            } = predicate
            else {
                continue;
            };
            let (Expr::Ident { name: first, .. }, Expr::Ident { name: second, .. }) =
                (lhs.as_ref(), rhs.as_ref())
            else {
                continue;
            };
            if first == second
                || !integer_bounds.contains_key(first)
                || !integer_bounds.contains_key(second)
            {
                continue;
            }
            let mut merged = BTreeSet::from([first.clone(), second.clone()]);
            groups.retain(|group| {
                if group.contains(first) || group.contains(second) {
                    merged.extend(group.iter().cloned());
                    false
                } else {
                    true
                }
            });
            groups.push(merged);
        }
        Ok(groups
            .into_iter()
            .map(|names| {
                let bounds = names
                    .iter()
                    .fold(vec![(i128::MIN, i128::MAX)], |bounds, name| {
                        intersect_interval_sets(&bounds, &[integer_bounds[name]])
                    });
                (names, bounds)
            })
            .collect())
    }

    fn split_rgf_constraints(
        &self,
        constraints: &[Expr],
        rgf_fields: &[(String, TypeExpr)],
        type_span: crate::ast::Span,
    ) -> Result<(Vec<Expr>, RangeConstraints), ExecError> {
        let rgf_names = rgf_fields.iter().map(|(name, _)| name.clone()).collect();
        // The constraint split (10.3.13): constraints referencing an rgf
        // field drive that field's reduced set; the rest gate the
        // sampling of the non-rgf fields as before.
        let mut rgf_constraints: Vec<Expr> = Vec::new();
        let mut plain_constraints: Vec<Expr> = Vec::new();
        for constraint in constraints {
            if rgf_field_refs(constraint, &rgf_names).is_empty() {
                plain_constraints.push(constraint.clone());
            } else {
                rgf_constraints.push(constraint.clone());
            }
        }
        // Every rgf-involving constraint must match a supported reduced-
        // set shape (10.3.13), checked before anything is generated so an
        // unsupported shape is a deterministic E0317.
        let rgf_order: Vec<String> = rgf_fields.iter().map(|(name, _)| name.clone()).collect();
        for constraint in &rgf_constraints {
            if let Err(field) = rgf_constraint_shape(constraint, &rgf_names, &rgf_order) {
                return Err(self.error(
                    "E0317",
                    format!("unsupported constraint shape for range-generated field '{field}'"),
                    type_span,
                ));
            }
        }
        // The per-field constraint bookkeeping: each rgf-involving
        // constraint carries exactly one rgf atom (the shape check); the
        // map groups them by the field that atom constrains.
        let mut per_field: BTreeMap<String, Vec<Expr>> = BTreeMap::new();
        for constraint in &rgf_constraints {
            if let Ok(Some(field)) = rgf_constraint_atom_field(constraint, &rgf_names, &rgf_order) {
                per_field.entry(field).or_default().push(constraint.clone());
            }
        }
        Ok((plain_constraints, per_field))
    }

    fn generation_candidate_matches(
        &mut self,
        predicates: &[&Expr],
        mut frame: Option<&mut Frame>,
        index: usize,
        span: crate::ast::Span,
    ) -> Result<bool, ExecError> {
        for predicate in predicates {
            let mut empty_frame = Frame::default();
            let frame = frame.as_deref_mut().unwrap_or(&mut empty_frame);
            match self.eval(predicate, frame, Some(index))? {
                Value::Bool(true) => {}
                Value::Bool(false) => return Ok(false),
                _ => {
                    return Err(self.error(
                        "E0402",
                        "constraint did not evaluate to a boolean",
                        span,
                    ));
                }
            }
        }
        Ok(true)
    }

    /// The reduced-set pass (10.3.13) over one generated instance's `~`
    /// fields, after every non-rgf field holds its concrete value.
    ///
    /// Algorithm v1 (per the 2019 migration plan, T5.2): for each rgf
    /// field, the generated set is the intersection over the field's
    /// applicable constraints of the value sets those constraints imply.
    /// A constraint's implication is computed on the constraint's shape
    /// tree — `lhs && rhs` intersects the sides' contributions, `lhs ||
    /// rhs` unions them, `bool-exp => atom` contributes the atom's set
    /// when the guard evaluates TRUE and the field type's full set when
    /// it evaluates FALSE — and an atom `f relop exp` (or `f in set`,
    /// `f not in set`) with the rgf side a bare field reference and the
    /// other side rgf-free contributes the interval(s) that `rel-op`
    /// implies with `exp` evaluated to a constant against the already
    /// generated field values. The concrete value is the set's minimum
    /// (the first interval's lower bound) — deterministic, and per the
    /// standard implementation-defined. Because a supported shape has
    /// at most one rgf atom (two atoms naming different fields are
    /// E0317), no constraint couples two rgf fields and the per-field
    /// passes are independent.
    fn generate_rgf_fields(
        &mut self,
        index: usize,
        rgf_fields: &[(String, TypeExpr)],
        per_field: &RangeConstraints,
        view: &crate::elab::ElaboratedType,
    ) -> Result<(), ExecError> {
        for (name, field_ty) in rgf_fields {
            let constraints = per_field
                .get(name)
                .into_iter()
                .flatten()
                .map(|expr| (view, expr));
            self.generate_scoped_rgf_field(index, view, name, field_ty, constraints)?;
        }
        Ok(())
    }

    /// Intersect each contribution in its own declaration scope and
    /// publish exactly one reduced set in the field's declaring view.
    fn generate_scoped_rgf_field<'view>(
        &mut self,
        index: usize,
        owner: &crate::elab::ElaboratedType,
        name: &str,
        field_ty: &TypeExpr,
        constraints: impl Iterator<Item = (&'view crate::elab::ElaboratedType, &'view Expr)>,
    ) -> Result<(), ExecError> {
        let Some(full_range) = self.type_value_range_at(field_ty, false, 0) else {
            return Err(self.error(
                "E0402",
                format!("range-generated field '{name}' has no representable value range"),
                owner.span,
            ));
        };
        let full_set = vec![full_range];
        let mut set = full_set.clone();
        for (view, constraint) in constraints {
            let mut frame = Frame {
                method_owner: Some(view.name.clone()),
                ..Frame::default()
            };
            let contribution =
                self.rgf_contribution(constraint, name, index, &full_set, view.span, &mut frame)?;
            set = intersect_interval_sets(&set, &contribution);
        }
        if set.is_empty() {
            return Err(self.error(
                "E0407",
                format!(
                    "the constraints of '{}' leave no value for range-generated field '{name}'",
                    owner.name
                ),
                owner.span,
            ));
        }
        let concrete = self.rgf_concrete_value(field_ty, set[0].0, owner.span)?;
        self.set_generated_field(index, &owner.name, name, concrete);
        let state = RgfState {
            reduced: set != full_set,
            ranges: set,
        };
        if let Some((slot, _)) = self.subtype_field_slot(index, Some(&owner.name), name) {
            self.instances[index].subtype_rgf.insert(slot, state);
        } else {
            self.instances[index].rgf.insert(name.to_owned(), state);
        }
        Ok(())
    }

    /// The value set one supported constraint shape contributes to rgf
    /// field `field`, with the instance's other fields concrete. The
    /// shape was validated by [`rgf_constraint_shape`]; every node that
    /// does not involve the field is rgf-free and evaluates as a Boolean
    /// constant here.
    fn rgf_contribution(
        &mut self,
        expr: &Expr,
        field: &str,
        index: usize,
        full_set: &[(i128, i128)],
        span: crate::ast::Span,
        frame: &mut Frame,
    ) -> Result<Vec<(i128, i128)>, ExecError> {
        match expr {
            Expr::Paren { expr, .. } => {
                self.rgf_contribution(expr, field, index, full_set, span, frame)
            }
            Expr::Binary {
                op: BinaryOp::LogicalAnd,
                lhs,
                rhs,
                ..
            } => {
                let left = self.rgf_contribution(lhs, field, index, full_set, span, frame)?;
                let right = self.rgf_contribution(rhs, field, index, full_set, span, frame)?;
                Ok(intersect_interval_sets(&left, &right))
            }
            Expr::Binary {
                op: BinaryOp::LogicalOr,
                lhs,
                rhs,
                ..
            } => {
                let left = self.rgf_contribution(lhs, field, index, full_set, span, frame)?;
                let right = self.rgf_contribution(rhs, field, index, full_set, span, frame)?;
                Ok(union_interval_sets(&left, &right))
            }
            // An implication whose antecedent is FALSE contributes the
            // full type range (the constraint is vacuously satisfied).
            Expr::Binary {
                op: BinaryOp::Imply,
                lhs,
                rhs,
                ..
            } => match self.eval(lhs, frame, Some(index))? {
                Value::Bool(true) => {
                    self.rgf_contribution(rhs, field, index, full_set, span, frame)
                }
                Value::Bool(false) => Ok(full_set.to_vec()),
                other => Err(self.error(
                    "E0402",
                    format!(
                        "constraint guard did not evaluate to a boolean, got {}",
                        self.value_kind(&other)
                    ),
                    span,
                )),
            },
            Expr::Unary {
                op: UnaryOp::Not,
                expr: inner,
                ..
            } => {
                // The `not in` spelling (the parser wraps the membership
                // in a unary `not`; parentheses unwrap); any other `not`
                // over rgf-free operands is a Boolean constant.
                if let Some((element, set)) = rgf_inset_parts(inner)
                    && rgf_bare_ref(element, field)
                {
                    let contained = self.rgf_set_contribution(set, index, span, frame)?;
                    return Ok(complement_interval_set(&contained, full_set[0]));
                }
                match self.eval(expr, frame, Some(index))? {
                    Value::Bool(true) => Ok(full_set.to_vec()),
                    Value::Bool(false) => Ok(Vec::new()),
                    other => Err(self.error(
                        "E0402",
                        format!(
                            "constraint did not evaluate to a boolean, got {}",
                            self.value_kind(&other)
                        ),
                        span,
                    )),
                }
            }
            Expr::Binary { op, lhs, rhs, .. }
                if matches!(
                    op,
                    BinaryOp::Eq
                        | BinaryOp::NotEq
                        | BinaryOp::Lt
                        | BinaryOp::Le
                        | BinaryOp::Gt
                        | BinaryOp::Ge
                ) && (rgf_bare_ref(lhs, field) || rgf_bare_ref(rhs, field)) =>
            {
                // One side is the bare rgf reference (shape-checked); the
                // other evaluates to a constant scalar.
                let (value, rgf_is_lhs) = if rgf_bare_ref(lhs, field) {
                    (self.rgf_scalar_operand(rhs, index, span, frame)?, true)
                } else {
                    (self.rgf_scalar_operand(lhs, index, span, frame)?, false)
                };
                let interval = match (op, rgf_is_lhs) {
                    (BinaryOp::Eq, _) => (value, value),
                    (BinaryOp::NotEq, _) => {
                        return Ok(complement_interval_set(&[(value, value)], full_set[0]));
                    }
                    (BinaryOp::Lt, true) | (BinaryOp::Gt, false) => {
                        (i128::MIN, value.saturating_sub(1))
                    }
                    (BinaryOp::Le, true) | (BinaryOp::Ge, false) => (i128::MIN, value),
                    (BinaryOp::Gt, true) | (BinaryOp::Lt, false) => {
                        (value.saturating_add(1), i128::MAX)
                    }
                    (BinaryOp::Ge, true) | (BinaryOp::Le, false) => (value, i128::MAX),
                    _ => unreachable!("relation op matched above"),
                };
                Ok(vec![interval])
            }
            Expr::InSet { element, set, .. } if rgf_bare_ref(element, field) => {
                let contained = self.rgf_set_contribution(set, index, span, frame)?;
                Ok(contained)
            }
            // Any node that does not involve the field is rgf-free (the
            // shape check guarantees at most one rgf atom per
            // constraint): it evaluates to a Boolean constant — TRUE
            // contributes the full range, FALSE the empty set.
            _ => match self.eval(expr, frame, Some(index))? {
                Value::Bool(true) => Ok(full_set.to_vec()),
                Value::Bool(false) => Ok(Vec::new()),
                other => Err(self.error(
                    "E0402",
                    format!(
                        "constraint did not evaluate to a boolean, got {}",
                        self.value_kind(&other)
                    ),
                    span,
                )),
            },
        }
    }

    /// The value set an `in` right side contributes: a bracket literal
    /// (items or range) with constant bounds, or a general set
    /// expression evaluated to a set value.
    fn rgf_set_contribution(
        &mut self,
        set: &crate::ast::InSetExpr,
        index: usize,
        span: crate::ast::Span,
        frame: &mut Frame,
    ) -> Result<Vec<(i128, i128)>, ExecError> {
        match set {
            crate::ast::InSetExpr::Range(low, high) => {
                let low = self.rgf_scalar_operand(low, index, span, frame)?;
                let high = self.rgf_scalar_operand(high, index, span, frame)?;
                Ok(vec![(low, high)])
            }
            crate::ast::InSetExpr::Items(items) => {
                let mut intervals = Vec::with_capacity(items.len());
                for item in items {
                    let value = self.rgf_scalar_operand(item, index, span, frame)?;
                    intervals.push((value, value));
                }
                Ok(canonical_set(intervals))
            }
            crate::ast::InSetExpr::Expr(expr) => {
                let value = self.eval(expr, frame, Some(index))?;
                let Value::Set(intervals) = value else {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "constraint set expression does not evaluate to a set, got {}",
                            self.value_kind(&value)
                        ),
                        span,
                    ));
                };
                Ok(intervals)
            }
        }
    }

    /// The scalar constant one non-rgf constraint operand evaluates to
    /// against the generated field values: an integer, a boolean (0/1)
    /// or an enumerand (its index).
    fn rgf_scalar_operand(
        &mut self,
        expr: &Expr,
        index: usize,
        span: crate::ast::Span,
        frame: &mut Frame,
    ) -> Result<i128, ExecError> {
        let value = self.eval(expr, frame, Some(index))?;
        match &value {
            Value::Int(v) => Ok(*v),
            Value::Bool(b) => Ok(*b as i128),
            Value::Enum { type_name, name } => {
                self.enumeral_index(type_name, name).ok_or_else(|| {
                    self.error(
                        "E0402",
                        format!("'{name}' is not an enumerand of '{type_name}'"),
                        span,
                    )
                })
            }
            other => Err(self.error(
                "E0402",
                format!(
                    "constraint operand is not a scalar value, got {}",
                    self.value_kind(other)
                ),
                span,
            )),
        }
    }

    /// The concrete value an rgf field takes: the set's minimum (the
    /// first canonical interval's lower bound), mapped to the field's
    /// type — an integer, a boolean, or the enumerand at that index.
    fn rgf_concrete_value(
        &mut self,
        ty: &TypeExpr,
        minimum: i128,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        match ty {
            TypeExpr::Scalar {
                base: ScalarBase::Bool,
                ..
            } => Ok(Value::Bool(minimum != 0)),
            TypeExpr::Scalar { .. } => Ok(Value::Int(minimum)),
            TypeExpr::Named { name, .. } => {
                let values = self.enumeral_values(name);
                if values.is_empty() {
                    return Ok(Value::Int(minimum));
                }
                let Some(pick) = values
                    .get(minimum.unsigned_abs() as usize)
                    .filter(|_| minimum >= 0)
                else {
                    return Err(self.error(
                        "E0402",
                        format!("index {minimum} is not an enumerand of '{name}'"),
                        span,
                    ));
                };
                Ok(Value::Enum {
                    type_name: name.clone(),
                    name: pick.clone(),
                })
            }
            TypeExpr::InlineEnum { names, .. } => {
                let Some(pick) = names
                    .get(minimum.unsigned_abs() as usize)
                    .filter(|_| minimum >= 0)
                else {
                    return Err(self.error(
                        "E0402",
                        format!("index {minimum} is not an enumerand of the inline enumeral list"),
                        span,
                    ));
                };
                Ok(Value::Enum {
                    type_name: inline_enum_key(names),
                    name: pick.clone(),
                })
            }
            TypeExpr::WhenQualified { base, .. } => self.rgf_concrete_value(base, minimum, span),
            _ => Ok(Value::Int(minimum)),
        }
    }

    /// Translate the type's `keep` constraints over its integer scalar
    /// fields and pass them to the selected solver.
    /// `Ok(None)` means the caller must use the rejection sampler:
    /// translation unsupported, backend unavailable, or search unknown.
    fn try_solve_fields(
        &self,
        field_types: &[(String, TypeExpr)],
        constraints: &[Expr],
        type_name: &str,
        span: crate::ast::Span,
        enumerate_linear: bool,
    ) -> Result<Option<Vec<(String, i128)>>, ExecError> {
        let mut bounds = BTreeMap::new();
        for (name, ty) in field_types {
            if self.is_generation_constant(name) {
                continue;
            }
            let integer_bounds = if matches!(ty, TypeExpr::Named { .. }) {
                self.generation_int_range(ty)?
                    .and_then(|(low, high)| Some((low.try_into().ok()?, high.try_into().ok()?)))
            } else {
                crate::solve::int_bounds(ty)
            };
            if let Some(range) = integer_bounds {
                bounds.insert(name.clone(), range);
            }
        }
        if bounds.is_empty() {
            return Ok(None);
        }
        // A chosen_from constraint assigns its own target when that is
        // generated; it is not a linear predicate, and its presence must
        // not push the type's other fields off the solver.
        let mut solver_constraints: Vec<Expr> = constraints
            .iter()
            .filter(|constraint| !matches!(**constraint, Expr::ChosenFrom { .. }))
            .cloned()
            .collect();
        for constraint in &mut solver_constraints {
            self.fold_solver_integer_constants(constraint);
        }
        let problem = match crate::solve::translate(&solver_constraints, &bounds) {
            Ok(problem) => problem,
            Err(_) => return Ok(None),
        };
        if !enumerate_linear && !crate::solve::precision_safe(&problem) {
            // The assignment would be checked by the mathematical solver
            // but the interpreter wraps this expression's arithmetic.
            // Let seeded rejection sampling enforce the real semantics.
            return Ok(None);
        }
        let seed = self.next_solve_seed();
        let outcome = match self.solver.solve(&problem, seed) {
            crate::solve::SolveOutcome::Unsupported if enumerate_linear => {
                crate::solve::solve_by_enumeration(&problem, seed)
            }
            outcome => outcome,
        };
        match outcome {
            crate::solve::SolveOutcome::Solved(assignment)
                if assignment.len() == problem.vars.len()
                    && problem.vars.iter().zip(&assignment).all(|(var, value)| {
                        (i128::from(var.lower)..=i128::from(var.upper)).contains(value)
                    }) =>
            {
                Ok(Some(
                    problem
                        .vars
                        .iter()
                        .map(|var| var.name.clone())
                        .zip(assignment)
                        .collect(),
                ))
            }
            crate::solve::SolveOutcome::Unsat => Err(self.error(
                "E0407",
                format!("the constraints of '{type_name}' are unsatisfiable"),
                span,
            )),
            crate::solve::SolveOutcome::Unsupported | crate::solve::SolveOutcome::Solved(_) => {
                Ok(None)
            }
        }
    }

    /// The backend seed for the next `try_solve_fields` solve: the run
    /// seed for the first solve, then a deterministic splitmix64 mix of
    /// the run seed and the solve count, so each attempt differs while the
    /// run stays reproducible per seed.
    fn next_solve_seed(&self) -> u64 {
        let calls = self.solve_calls.get();
        self.solve_calls.set(calls.wrapping_add(1));
        if calls == 0 {
            return self.seed;
        }
        Rng::new(self.seed ^ calls.wrapping_mul(0xD1B5_4A32_D192_ED03)).next_u64()
    }

    fn is_generation_constant(&self, name: &str) -> bool {
        self.defines.contains_key(name) || predefined_constant(name).is_some()
    }

    fn fold_solver_integer_constants(&self, expr: &mut Expr) {
        fold_generation_integers(expr, &|name| match self.defines.get(name) {
            Some(Value::Int(value)) => Some(*value),
            Some(_) => None,
            None => predefined_constant(name),
        });
    }

    /// Per-field sampling domains implied by the constraint list's simple
    /// shapes: `f in [lo..hi]`, `f == c`, and a constant comparison
    /// `f < c` / `f <= c` / `f > c` / `f >= c` (either orientation), where
    /// the bounds evaluate to integer constants without an instance
    /// context. List size calls can appear in the same positions as scalar
    /// fields. Conjuncts contribute independently; everything else —
    /// soft shapes included, which the rejection predicate enforces
    /// as written — leaves the field's domain untouched. An empty
    /// intersection is left as-is: sampling then uses the declared
    /// bounds and the predicate fails the attempt (E0407), which is the
    /// honest outcome for contradictory constraints. A comparison against
    /// a constant narrows only the sampling domain; the rejection
    /// predicate still enforces the constraint as written.
    fn constraint_domains(
        &mut self,
        constraints: &[Expr],
        field_types: &[(String, TypeExpr)],
    ) -> Result<GenerationDomains, ExecError> {
        let mut domains = GenerationDomains::default();
        for constraint in constraints {
            self.collect_domain_leaves(constraint, &mut domains);
        }
        // 10.3.12.3: a `select` distribution biases the choice within
        // the current range of legal values. The plans are resolved here
        // and drawn per attempt by `draw_selects`; the rejection
        // predicate skips select-shaped conjuncts, so this bias is their
        // whole effect. Later-declared selects take priority, matching
        // the GEN-05 soft order.
        let predicates = generation_predicates(constraints);
        for constraint in constraints.iter().rev() {
            let leaves = select_leaves(constraint).map_err(|span| {
                self.error(
                    "E0426",
                    "a select distribution must be one operand of '==' with a generated field path (10.3.12.3)",
                    span,
                )
            })?;
            for leaf in leaves.iter().rev() {
                let [field] = leaf.path.as_slice() else {
                    // A deeper path is rebased when its own struct is
                    // generated (`p.v == select` gating `gen p`).
                    continue;
                };
                if self.is_generation_constant(field) {
                    continue;
                }
                let Some((_, ty)) = field_types.iter().find(|(name, _)| name == field) else {
                    // Not generated at this site.
                    continue;
                };
                let plan = self.select_plan(field, ty, leaf, &domains, &predicates)?;
                domains.selects.push(plan);
            }
        }
        if !domains.integer_alternatives.is_empty() {
            let mut declared = BTreeMap::new();
            for (name, ty) in field_types {
                if let Some(range) = self.generation_int_range(ty)? {
                    declared.insert(name.as_str(), range);
                }
            }
            for alternatives in &mut domains.integer_alternatives {
                for alternative in alternatives.iter_mut() {
                    alternative.retain(|name, allowed| {
                        let Some(range) = declared.get(name.as_str()) else {
                            return false;
                        };
                        *allowed = intersect_interval_sets(allowed, &[*range]);
                        if let Some(bounds) = domains.integers.get(name) {
                            *allowed = intersect_interval_sets(allowed, bounds);
                        }
                        true
                    });
                }
                alternatives
                    .retain(|alternative| alternative.values().all(|allowed| !allowed.is_empty()));
            }
            domains.integer_alternatives.retain(|alternatives| {
                alternatives
                    .iter()
                    .any(|alternative| alternative.len() >= 2)
            });
        }
        Ok(domains)
    }

    fn collect_domain_leaves(&mut self, mut expr: &Expr, domains: &mut GenerationDomains) {
        let mut negated = false;
        loop {
            match expr {
                Expr::Paren { expr: inner, .. } => expr = inner,
                Expr::Unary {
                    op: UnaryOp::Not,
                    expr: inner,
                    ..
                } => {
                    negated = !negated;
                    expr = inner;
                }
                _ => break,
            }
        }
        match expr {
            Expr::InSet { element, set, .. } => {
                self.narrow_membership_domain(element, set, negated, domains);
            }
            // A negated compound expression can allow values from either
            // branch. Its individual leaves cannot narrow the domain.
            _ if negated => {}
            Expr::Binary {
                op: BinaryOp::LogicalAnd,
                lhs,
                rhs,
                ..
            } => {
                self.collect_domain_leaves(lhs, domains);
                self.collect_domain_leaves(rhs, domains);
            }
            Expr::Binary {
                op: BinaryOp::LogicalOr,
                ..
            } if !generation_metadata(expr) => {
                let mut pending = vec![expr];
                let mut alternatives = Vec::new();
                while let Some(branch) = pending.pop() {
                    match branch {
                        Expr::Binary {
                            op: BinaryOp::LogicalOr,
                            lhs,
                            rhs,
                            ..
                        } => {
                            pending.push(rhs);
                            pending.push(lhs);
                        }
                        Expr::Paren { expr, .. } => pending.push(expr),
                        _ => {
                            let mut projected = GenerationDomains::default();
                            self.collect_domain_leaves(branch, &mut projected);
                            alternatives.push(projected.integers);
                        }
                    }
                }
                domains.add_integer_alternatives(alternatives);
            }
            Expr::Binary {
                op: BinaryOp::Eq,
                lhs,
                rhs,
                ..
            } => {
                for (side, other) in [(lhs, rhs), (rhs, lhs)] {
                    if let Some(target) = self.generation_target(side)
                        && let Some(value) = self.const_int_eval(other)
                    {
                        domains.narrow(target, (value, value));
                    }
                }
            }
            // A constant comparison narrows the side that names a field:
            // `a < 10` and its mirror `10 > a` narrow identically. Bounds
            // saturate so extreme constants stay representable; sampling
            // clamps the domain to the field's natural range anyway.
            Expr::Binary { op, lhs, rhs, .. }
                if matches!(
                    op,
                    BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
                ) =>
            {
                for (side, other, direct) in [(lhs, rhs, true), (rhs, lhs, false)] {
                    let Some(target) = self.generation_target(side) else {
                        continue;
                    };
                    let Some(value) = self.const_int_eval(other) else {
                        continue;
                    };
                    // `a < 10` / `a <= 10` bound the field above; the
                    // mirrored `10 > a` / `10 >= a` bound it below.
                    let upper = if direct {
                        matches!(op, BinaryOp::Lt | BinaryOp::Le)
                    } else {
                        matches!(op, BinaryOp::Gt | BinaryOp::Ge)
                    };
                    let strict = matches!(op, BinaryOp::Lt | BinaryOp::Gt);
                    let (lower, high) = if upper {
                        let bound = if strict {
                            value.saturating_sub(1)
                        } else {
                            value
                        };
                        (i128::MIN, bound)
                    } else {
                        let bound = if strict {
                            value.saturating_add(1)
                        } else {
                            value
                        };
                        (bound, i128::MAX)
                    };
                    domains.narrow(target, (lower, high));
                }
            }
            Expr::InTable {
                tuple,
                rows,
                negated: false,
                ..
            } => {
                // 4.11.8: each integer column can use the union of its
                // rows when all cells are known. Candidate validation
                // still checks that the complete tuple matches one row.
                if rows.is_empty() {
                    return;
                }
                let mut row_domains = vec![IntegerDomains::new(); rows.len()];
                for (position, element) in tuple.iter().enumerate() {
                    let Some(GenerationTarget::Integer(name)) = self.generation_target(element)
                    else {
                        continue;
                    };
                    let Some(cells) = rows
                        .iter()
                        .map(|row| self.table_row_element_domain(row.get(position)?))
                        .collect::<Option<Vec<_>>>()
                    else {
                        continue;
                    };
                    for (row, cell) in row_domains.iter_mut().zip(cells) {
                        narrow_integer_domain(row, name, canonical_set(cell));
                    }
                }
                domains.add_integer_alternatives(row_domains);
            }
            _ => {}
        }
    }

    fn narrow_membership_domain(
        &mut self,
        element: &Expr,
        set: &crate::ast::InSetExpr,
        negated: bool,
        domains: &mut GenerationDomains,
    ) {
        use crate::ast::InSetExpr;
        let Some(target) = self.generation_target(element) else {
            return;
        };
        if let GenerationTarget::ListLength(_) = target {
            if !negated
                && let InSetExpr::Range(low, high) = set
                && let (Some(low), Some(high)) =
                    (self.const_int_eval(low), self.const_int_eval(high))
            {
                domains.narrow(target, (low, high));
            }
            return;
        }
        let GenerationTarget::Integer(name) = target else {
            return;
        };
        if let Some(ranges) = self.constant_integer_set_intervals(set) {
            let allowed = canonical_set(ranges);
            let allowed = if negated {
                complement_interval_set(&allowed, (i128::MIN, i128::MAX))
            } else {
                allowed
            };
            domains.narrow_integers(name, allowed);
        }
    }

    fn constant_integer_set_intervals(
        &mut self,
        set: &crate::ast::InSetExpr,
    ) -> Option<Vec<(i128, i128)>> {
        use crate::ast::InSetExpr;
        match set {
            InSetExpr::Range(low, high) => self
                .const_int_eval(low)
                .zip(self.const_int_eval(high))
                .map(|range| vec![range]),
            InSetExpr::Items(items) => items
                .iter()
                .map(|item| self.const_int_eval(item).map(|value| (value, value)))
                .collect(),
            InSetExpr::Expr(_) => None,
        }
    }

    fn generation_target<'e>(&self, expr: &'e Expr) -> Option<GenerationTarget<'e>> {
        match generation_target(expr) {
            Some(GenerationTarget::Integer(name)) if self.is_generation_constant(name) => None,
            target => target,
        }
    }

    /// Integer values a table cell can match. Unknown and non-integer
    /// cells leave the whole column unrestricted by the sampler.
    fn table_row_element_domain(
        &mut self,
        element: &crate::ast::TableElem,
    ) -> Option<Vec<(i128, i128)>> {
        match element {
            crate::ast::TableElem::Scalar(expr) => {
                let value = self.const_int_eval(expr)?;
                Some(vec![(value, value)])
            }
            crate::ast::TableElem::Set(set) => self.constant_integer_set_intervals(set),
            crate::ast::TableElem::TypeSet { ty, full } => self
                .type_value_range_at(ty, *full, 0)
                .map(|range| vec![range]),
        }
    }

    /// Bias a candidate toward compatible branches and table rows. Full
    /// predicate evaluation checks conditions outside these integer bounds.
    fn sample_integer_alternatives(&mut self, groups: &[Vec<IntegerDomains>]) -> IntegerDomains {
        let mut selected = IntegerDomains::new();
        for alternatives in groups {
            let compatible: Vec<_> = alternatives
                .iter()
                .filter(|row| {
                    row.iter().all(|(name, allowed)| {
                        selected.get(name).is_none_or(|previous| {
                            !intersect_interval_sets(previous, allowed).is_empty()
                        })
                    })
                })
                .collect();
            let alternative = match compatible.as_slice() {
                [] => continue,
                [alternative] => *alternative,
                choices => choices[self.rng.below(choices.len() as u128) as usize],
            };
            for (name, allowed) in alternative {
                narrow_integer_domain(&mut selected, name, allowed.clone());
            }
        }
        selected
    }

    /// Evaluate an expression expected to be an instance-independent
    /// integer constant (`2*K`, `100`); `None` on anything else.
    fn const_int_eval(&mut self, expr: &Expr) -> Option<i128> {
        // A select draws a value when evaluated (GEN-06); it is never a
        // constant.
        if first_select_span(expr).is_some() {
            return None;
        }
        match self.eval(expr, &mut Frame::default(), None) {
            Ok(Value::Int(value)) => Some(value),
            _ => None,
        }
    }

    /// Resolve one `field == select { .. }` leaf against the field's type
    /// (GEN-06, 10.3.12.3). Weights must be non-negative integer
    /// constants and every choice must evaluate; anything else reports
    /// `E0426` instead of leaving the field unbiased.
    ///
    /// The plan's domain is the "current range of legal values" the
    /// choices refer to: the declared range, narrowed by the site's simple
    /// domain constraints and, for domains of at most
    /// [`SELECT_LEGAL_SCAN_LIMIT`] values, by every predicate over the
    /// field alone (`keep x % 2 == 0`). Constraints that relate the field
    /// to other fields are not part of that range; the rejection predicate
    /// still enforces them, and each attempt draws again.
    ///
    /// Choice readings (the reference figures for the keywords are not
    /// reproduced here; these follow the corpus usage):
    ///
    /// - a value or a `[a, b .. c]` range list takes those values;
    /// - `min`/`max` take the lowest/highest value of the range and
    ///   `edges` either of them (numeric fields only);
    /// - `others` takes the values strictly inside the range that no
    ///   value or range-list arm of the same select names;
    /// - `normal(center, stddev)` draws a normal value projected onto the
    ///   closest value of the range (numeric fields only);
    /// - `pass` leaves the field to the lower-priority selects and the
    ///   unbiased sampler.
    fn select_plan(
        &mut self,
        field: &str,
        ty: &TypeExpr,
        leaf: &SelectLeaf<'_>,
        domains: &GenerationDomains,
        predicates: &[&Expr],
    ) -> Result<SelectPlan, ExecError> {
        let span = leaf.span;
        let resolved = self.resolved_hint_type(ty, 0);
        let (kind, declared) = if let Some(range) = self.generation_int_range(ty)? {
            (SelectFieldKind::Integer, range)
        } else if let Some(TypeExpr::Scalar {
            base: ScalarBase::Bool,
            ..
        }) = &resolved
        {
            (SelectFieldKind::Bool, (0, 1))
        } else if let Some(TypeExpr::Named { name, .. }) = &resolved
            && let Some(declared) = self.types.iter().find(|entry| {
                entry.name == *name
                    && entry.kind == DeclarationKind::Type
                    && !entry.enumerals.is_empty()
            })
        {
            let enumerals: Vec<String> = declared
                .enumerals
                .iter()
                .map(|enumeral| enumeral.name.clone())
                .collect();
            let last = enumerals.len() as i128 - 1;
            (
                SelectFieldKind::Enum {
                    type_name: name.clone(),
                    enumerals,
                },
                (0, last),
            )
        } else {
            return Err(self.error(
                "E0426",
                format!(
                    "select distribution on field '{field}' of type '{}': only numeric, bool and enumerated fields are supported",
                    ty.render()
                ),
                span,
            ));
        };
        let mut domain = vec![declared];
        if matches!(kind, SelectFieldKind::Integer) {
            if let Some(allowed) = domains.integers.get(field) {
                domain = intersect_interval_sets(&domain, allowed);
            }
            domain = self.select_legal_codes(field, domain, predicates);
        }
        let mut arms = Vec::with_capacity(leaf.arms.len());
        for arm in leaf.arms {
            let weight = self
                .const_int_eval(&arm.weight)
                .and_then(|weight| u128::try_from(weight).ok())
                .ok_or_else(|| {
                    self.error(
                        "E0426",
                        format!(
                            "select weight '{}' is not a non-negative integer constant",
                            crate::ast::render_expr_compact(&arm.weight)
                        ),
                        arm.weight.span(),
                    )
                })?;
            let choice = self.select_choice(&arm.choice, &kind).map_err(|reason| {
                self.error(
                    "E0426",
                    format!(
                        "select choice '{}' cannot be evaluated: {reason}",
                        crate::macros::render_tokens_text(&arm.choice)
                    ),
                    span,
                )
            })?;
            arms.push((weight, choice));
        }
        if arms
            .iter()
            .try_fold(0u128, |total, (weight, _)| total.checked_add(*weight))
            .is_none()
        {
            return Err(self.error(
                "E0426",
                "the select weights overflow their 128-bit sum",
                span,
            ));
        }
        Ok(SelectPlan {
            field: field.to_owned(),
            kind,
            domain,
            arms,
        })
    }

    /// Evaluate one choice of a generation select for a field of `kind`;
    /// the error is the reason it cannot be evaluated.
    fn select_choice(
        &mut self,
        tokens: &[Token],
        kind: &SelectFieldKind,
    ) -> Result<SelectChoice, String> {
        let numeric = |keyword: &str| match kind {
            SelectFieldKind::Integer => Ok(()),
            _ => Err(format!("'{keyword}' needs a numeric field")),
        };
        match parse_select_choice(tokens)? {
            SelectChoiceSyntax::Keyword("min") => numeric("min").map(|()| SelectChoice::Min),
            SelectChoiceSyntax::Keyword("max") => numeric("max").map(|()| SelectChoice::Max),
            SelectChoiceSyntax::Keyword("edges") => numeric("edges").map(|()| SelectChoice::Edges),
            SelectChoiceSyntax::Keyword("others") => Ok(SelectChoice::Others),
            SelectChoiceSyntax::Keyword(_) => Ok(SelectChoice::Pass),
            SelectChoiceSyntax::Normal(center, stddev) => {
                numeric("normal")?;
                let center = self.select_value_code(&center, kind)?;
                let stddev = self.select_value_code(&stddev, kind)?;
                Ok(SelectChoice::Normal { center, stddev })
            }
            SelectChoiceSyntax::Set(items) => {
                let mut ranges = Vec::with_capacity(items.len());
                for (low, high) in &items {
                    let low = self.select_value_code(low, kind)?;
                    let high = match high {
                        Some(high) => self.select_value_code(high, kind)?,
                        None => low,
                    };
                    if low <= high {
                        ranges.push((low, high));
                    }
                }
                Ok(SelectChoice::Values(canonical_set(ranges)))
            }
            SelectChoiceSyntax::Value(value) => {
                let code = self.select_value_code(&value, kind)?;
                Ok(SelectChoice::Values(vec![(code, code)]))
            }
        }
    }

    /// The code of one constant select value for a field of `kind` (see
    /// [`SelectPlan`]). Integer arithmetic is checked like declaration
    /// bounds.
    fn select_value_code(&mut self, expr: &Expr, kind: &SelectFieldKind) -> Result<i128, String> {
        let text = crate::ast::render_expr_compact(expr);
        match kind {
            SelectFieldKind::Integer => match eval_choice_const(expr, self.define_expressions) {
                Some(crate::elab::Const::Int(value)) => Ok(value),
                _ => Err(format!("'{text}' is not an integer constant")),
            },
            SelectFieldKind::Bool => match eval_choice_const(expr, self.define_expressions) {
                Some(crate::elab::Const::Bool(value)) => Ok(i128::from(value)),
                _ => Err(format!("'{text}' is not a boolean constant")),
            },
            SelectFieldKind::Enum {
                type_name,
                enumerals,
            } => {
                let name = match expr {
                    Expr::Ident { name, .. } => Some(name.clone()),
                    _ => match self.eval(expr, &mut Frame::default(), None) {
                        Ok(Value::Enum {
                            type_name: found,
                            name,
                        }) if found == *type_name => Some(name),
                        _ => None,
                    },
                };
                name.and_then(|name| enumerals.iter().position(|item| *item == name))
                    .map(|index| index as i128)
                    .ok_or_else(|| format!("'{text}' is not an enumeral of '{type_name}'"))
            }
        }
    }

    /// Narrow a select's numeric domain by the predicates over its field
    /// alone, scanning at most [`SELECT_LEGAL_SCAN_LIMIT`] values. A
    /// predicate that does not evaluate for a value keeps the value.
    fn select_legal_codes(
        &mut self,
        field: &str,
        domain: Vec<(i128, i128)>,
        predicates: &[&Expr],
    ) -> Vec<(i128, i128)> {
        let size = domain.iter().try_fold(0u128, |total, &(low, high)| {
            total.checked_add(high.abs_diff(low).checked_add(1)?)
        });
        if size.is_none_or(|size| size > SELECT_LEGAL_SCAN_LIMIT) {
            return domain;
        }
        let relevant: Vec<Expr> = predicates
            .iter()
            .filter(|predicate| {
                single_field_predicate(predicate, field, &|name| self.is_generation_constant(name))
            })
            .map(|predicate| (*predicate).clone())
            .collect();
        if relevant.is_empty() {
            return domain;
        }
        let mut legal = Vec::new();
        for &(low, high) in &domain {
            for value in low..=high {
                let rejected = relevant.iter().any(|predicate| {
                    let mut candidate = predicate.clone();
                    fold_generation_integers(&mut candidate, &|name| {
                        (name == field).then_some(value)
                    });
                    matches!(
                        self.eval(&candidate, &mut Frame::default(), None),
                        Ok(Value::Bool(false))
                    )
                });
                if !rejected {
                    legal.push((value, value));
                }
            }
        }
        canonical_set(legal)
    }

    /// Draw the site's select distributions for one generation attempt
    /// (GEN-06): highest priority first, each select picks an arm with
    /// probability weight/(sum of the eligible weights) and narrows its
    /// field to the arm's values. An arm is eligible when it names at
    /// least one value of the field's current range — the plan's domain
    /// as already narrowed by higher-priority selects — and `pass` is
    /// always eligible. A select with no eligible weight cannot be
    /// satisfied in that range and leaves the field unbiased, like a
    /// dropped soft constraint.
    fn draw_selects(&mut self, base: &GenerationDomains) -> GenerationDomains {
        let mut domains = base.clone();
        if base.selects.is_empty() {
            return domains;
        }
        let mut discrete: BTreeMap<String, Vec<(i128, i128)>> = BTreeMap::new();
        for plan in &base.selects {
            let integer = matches!(plan.kind, SelectFieldKind::Integer);
            let current = if integer {
                domains.integers.get(&plan.field)
            } else {
                discrete.get(&plan.field)
            }
            .map_or_else(
                || plan.domain.clone(),
                |held| intersect_interval_sets(&plan.domain, held),
            );
            let (Some(&(lo, _)), Some(&(_, hi))) = (current.first(), current.last()) else {
                continue;
            };
            let named = canonical_set(
                plan.arms
                    .iter()
                    .flat_map(|(_, choice)| match choice {
                        SelectChoice::Values(values) => values.clone(),
                        _ => Vec::new(),
                    })
                    .collect(),
            );
            // Each arm's values in the current range; `None` for `pass`.
            let sets: Vec<Option<Vec<(i128, i128)>>> = plan
                .arms
                .iter()
                .map(|(_, choice)| match choice {
                    SelectChoice::Min => Some(vec![(lo, lo)]),
                    SelectChoice::Max => Some(vec![(hi, hi)]),
                    SelectChoice::Edges => Some(canonical_set(vec![(lo, lo), (hi, hi)])),
                    SelectChoice::Others => {
                        let inside = if hi - lo >= 2 {
                            intersect_interval_sets(&current, &[(lo + 1, hi - 1)])
                        } else {
                            Vec::new()
                        };
                        Some(intersect_interval_sets(
                            &inside,
                            &complement_interval_set(&named, (i128::MIN, i128::MAX)),
                        ))
                    }
                    SelectChoice::Normal { .. } => Some(current.clone()),
                    SelectChoice::Values(values) => Some(intersect_interval_sets(&current, values)),
                    SelectChoice::Pass => None,
                })
                .collect();
            let weights: Vec<u128> = plan
                .arms
                .iter()
                .zip(&sets)
                .map(|((weight, _), set)| match set {
                    Some(set) if set.is_empty() => 0,
                    _ => *weight,
                })
                .collect();
            // The plan checked that the weights' sum fits.
            let total: u128 = weights.iter().sum();
            if total == 0 {
                continue;
            }
            let mut pick = self.rng.below(total);
            let mut chosen = 0;
            for (index, weight) in weights.iter().enumerate() {
                if pick < *weight {
                    chosen = index;
                    break;
                }
                pick -= weight;
            }
            let allowed = match (&plan.arms[chosen].1, &sets[chosen]) {
                (SelectChoice::Pass, _) | (_, None) => continue,
                (SelectChoice::Normal { center, stddev }, _) => {
                    let value = self.draw_normal(*center, *stddev);
                    let Some(nearest) = current
                        .iter()
                        .map(|&(low, high)| value.clamp(low, high))
                        .min_by_key(|candidate| value.abs_diff(*candidate))
                    else {
                        continue;
                    };
                    vec![(nearest, nearest)]
                }
                (_, Some(set)) => set.clone(),
            };
            if integer {
                for alternatives in &mut domains.integer_alternatives {
                    for alternative in alternatives.iter_mut() {
                        if let Some(held) = alternative.get_mut(&plan.field) {
                            *held = intersect_interval_sets(held, &allowed);
                        }
                    }
                    alternatives
                        .retain(|alternative| alternative.values().all(|held| !held.is_empty()));
                }
                domains.narrow_integers(&plan.field, allowed);
            } else {
                discrete.insert(plan.field.clone(), allowed);
            }
        }
        for (field, allowed) in discrete {
            let Some(code) = self.draw_integer_domain(&allowed) else {
                continue;
            };
            let Some(plan) = base.selects.iter().find(|plan| plan.field == field) else {
                continue;
            };
            let value = match &plan.kind {
                SelectFieldKind::Bool => Value::Bool(code != 0),
                SelectFieldKind::Enum {
                    type_name,
                    enumerals,
                } => Value::Enum {
                    type_name: type_name.clone(),
                    name: enumerals[code as usize].clone(),
                },
                SelectFieldKind::Integer => continue,
            };
            domains.fixed.insert(field, value);
        }
        domains
    }

    /// A Box–Muller normal draw from the seeded RNG, rounded to an
    /// integer (saturating at the i128 range).
    fn draw_normal(&mut self, center: i128, stddev: i128) -> i128 {
        let u1 = self.rng.unit_f64().max(f64::EPSILON);
        let u2 = self.rng.unit_f64();
        let z = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
        (center as f64 + stddev as f64 * z).round() as i128
    }

    /// A `select { .. }` in action position (GEN-06): one weighted draw
    /// with the seeded RNG each time the expression is evaluated. Weights
    /// and choices evaluate in the current scope. A value choice yields
    /// its value, a `[a, b .. c]` range list a uniform draw from its
    /// integers and `normal(center, stddev)` a rounded normal draw. The
    /// range keywords (`min`, `max`, `edges`, `others`, `pass`) refer to
    /// a generated field's legal range, which an action has not got; they
    /// report `E0426`, as do negative weights and an all-zero total.
    fn eval_action_select(
        &mut self,
        arms: &[crate::ast::SelectArm],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let mut weights = Vec::with_capacity(arms.len());
        let mut total = 0u128;
        for arm in arms {
            let weight = match self.eval(&arm.weight, frame, me)? {
                Value::Int(weight) => u128::try_from(weight).ok(),
                _ => None,
            }
            .ok_or_else(|| {
                self.error(
                    "E0426",
                    format!(
                        "select weight '{}' is not a non-negative integer",
                        crate::ast::render_expr_compact(&arm.weight)
                    ),
                    arm.weight.span(),
                )
            })?;
            total = total.checked_add(weight).ok_or_else(|| {
                self.error(
                    "E0426",
                    "the select weights overflow their 128-bit sum",
                    span,
                )
            })?;
            weights.push(weight);
        }
        if total == 0 {
            return Err(self.error(
                "E0426",
                "every weight of the select is zero, so no choice can be drawn",
                span,
            ));
        }
        let mut pick = self.rng.below(total);
        let mut chosen = 0;
        for (index, weight) in weights.iter().enumerate() {
            if pick < *weight {
                chosen = index;
                break;
            }
            pick -= weight;
        }
        let tokens = &arms[chosen].choice;
        let text = crate::macros::render_tokens_text(tokens);
        let syntax = parse_select_choice(tokens).map_err(|reason| {
            self.error(
                "E0426",
                format!("select choice '{text}' cannot be evaluated: {reason}"),
                span,
            )
        })?;
        let integer =
            |this: &mut Self, expr: &Expr, frame: &mut Frame| match this.eval(expr, frame, me)? {
                Value::Int(value) => Ok(value),
                _ => Err(this.error(
                    "E0426",
                    format!(
                        "select choice '{text}': '{}' is not an integer",
                        crate::ast::render_expr_compact(expr)
                    ),
                    span,
                )),
            };
        match syntax {
            SelectChoiceSyntax::Keyword(keyword) => Err(self.error(
                "E0426",
                format!(
                    "select choice '{keyword}' refers to a generated field's legal range; in an action, use values, range lists or normal()"
                ),
                span,
            )),
            SelectChoiceSyntax::Normal(center, stddev) => {
                let center = integer(self, &center, frame)?;
                let stddev = integer(self, &stddev, frame)?;
                Ok(Value::Int(self.draw_normal(center, stddev)))
            }
            SelectChoiceSyntax::Set(items) => {
                let mut ranges = Vec::with_capacity(items.len());
                for (low, high) in &items {
                    let low = integer(self, low, frame)?;
                    let high = match high {
                        Some(high) => integer(self, high, frame)?,
                        None => low,
                    };
                    if low <= high {
                        ranges.push((low, high));
                    }
                }
                let ranges = canonical_set(ranges);
                match self.draw_integer_domain(&ranges) {
                    Some(value) => Ok(Value::Int(value)),
                    None => Err(self.error(
                        "E0426",
                        format!("select choice '{text}' names no value"),
                        span,
                    )),
                }
            }
            SelectChoiceSyntax::Value(value) => self.eval(&value, frame, me),
        }
    }

    /// Sample an integer-valued scalar inside the declared bounds
    /// intersected with `domain`. A contradictory domain falls back to
    /// the natural sampling (the rejection predicate then fails the
    /// attempt); booleans, reals, strings and time are not domain-sampled.
    fn sample_int_in(
        &mut self,
        ty: &TypeExpr,
        domain: &[(i128, i128)],
    ) -> Result<Value, ExecError> {
        let Some(range) = self.generation_int_range(ty)? else {
            return self.sample_type(ty);
        };
        let allowed = intersect_interval_sets(&[range], domain);
        match allowed.as_slice() {
            [(low, high)] => Ok(self.sample_integer_range(*low, *high)),
            _ => match self.draw_integer_domain(&allowed) {
                Some(value) => Ok(Value::Int(value)),
                None => self.sample_type(ty),
            },
        }
    }

    /// Draw by rank from canonical intervals within a declared integer
    /// range, so each eligible value has one rank regardless of gaps.
    fn draw_integer_domain(&mut self, domain: &[(i128, i128)]) -> Option<i128> {
        if domain.is_empty() {
            return None;
        }
        let mut rank = self.rng.below(
            domain
                .iter()
                .map(|&(low, high)| (high - low + 1) as u128)
                .sum(),
        );
        for &(low, high) in domain {
            let count = (high - low + 1) as u128;
            if rank < count {
                return Some(low + rank as i128);
            }
            rank -= count;
        }
        None
    }

    fn sample_integer_range(&mut self, low: i128, high: i128) -> Value {
        if low == high {
            return Value::Int(low);
        }
        Value::Int(low + self.rng.below((high - low + 1) as u128) as i128)
    }

    fn generation_int_range(&self, ty: &TypeExpr) -> Result<Option<(i128, i128)>, ExecError> {
        if !matches!(ty, TypeExpr::Named { .. }) {
            return Ok(natural_range(ty));
        }
        if self
            .resolved_hint_type(ty, 0)
            .as_ref()
            .and_then(natural_range)
            .is_none()
        {
            return Ok(None);
        }
        self.type_value_range_at(ty, false, 0)
            .map(Some)
            .ok_or_else(|| {
                self.error(
                    "E0402",
                    format!("cannot generate the integer range of '{}'", ty.render()),
                    ty.span(),
                )
            })
    }

    fn sample_generation_field(
        &mut self,
        field: &str,
        ty: &TypeExpr,
        domains: &GenerationDomains,
    ) -> Result<Value, ExecError> {
        if let Some(&(minimum, maximum)) = domains.list_lengths.get(field)
            && let Some(TypeExpr::List { element, .. }) = self.resolved_hint_type(ty, 0)
        {
            let low = minimum.max(0);
            let high = if minimum == i128::MIN {
                maximum.min(DEFAULT_GENERATED_LIST_MAX)
            } else if maximum == i128::MAX {
                low.max(DEFAULT_GENERATED_LIST_MAX)
            } else {
                maximum
            }
            .min(MAX_GENERATED_LIST_LENGTH);
            // A contradictory length leaves an empty candidate for the
            // usual constraint validation and soft-constraint retry.
            let length = match low.cmp(&high) {
                std::cmp::Ordering::Less => low + self.rng.below((high - low + 1) as u128) as i128,
                std::cmp::Ordering::Equal => low,
                std::cmp::Ordering::Greater => 0,
            };
            return self.sample_list(&element, length as usize);
        }
        if let Some(value) = domains.fixed.get(field) {
            return Ok(value.clone());
        }
        if let Some(range) = domains.integers.get(field) {
            return self.sample_int_in(ty, range);
        }
        self.sample_type(ty)
    }

    fn sample_list(&mut self, element: &TypeExpr, length: usize) -> Result<Value, ExecError> {
        let mut items = Vec::new();
        items.try_reserve_exact(length).map_err(|_| {
            self.error(
                "E0402",
                "could not allocate generated list items",
                element.span(),
            )
        })?;
        for _ in 0..length {
            items.push(self.sample_type(element)?);
        }
        Ok(Value::List(ListValue {
            items: Rc::new(RefCell::new(items)),
            element: Some(element.render()),
        }))
    }

    /// Sample one value of the declared type within its bounds. Struct
    /// fields are instantiated and randomized recursively (so their own
    /// constraints are enforced); non-literal widths use the default.
    fn sample_type(&mut self, ty: &TypeExpr) -> Result<Value, ExecError> {
        match ty {
            TypeExpr::Scalar { base, width, .. } => Ok(match base {
                ScalarBase::Uint => Value::Int(self.below_width(width, 32)),
                ScalarBase::Int => {
                    let bits = width_bits(width, 32);
                    let raw = self.rng.below(1u128 << bits) as i128;
                    Value::Int(raw - ((1i128 << bits) >> 1))
                }
                // The long bases are 64-bit wide (Table 17, clause
                // 5.2.3.1): an unconstrained `longuint` samples the full
                // unsigned 64-bit range, a `longint` the full signed one.
                // i128 storage holds both without truncation.
                ScalarBase::Longuint => Value::Int(self.below_width(width, 64)),
                ScalarBase::Longint => {
                    let bits = width_bits(width, 64);
                    let raw = self.rng.below(1u128 << bits) as i128;
                    Value::Int(raw - ((1i128 << bits) >> 1))
                }
                ScalarBase::Bit => Value::Int(self.rng.below(2) as i128),
                ScalarBase::Byte => Value::Int(self.rng.below(256) as i128),
                ScalarBase::Nibble => Value::Int(self.rng.below(16) as i128),
                ScalarBase::Bool => Value::Bool(self.rng.below(2) == 1),
                ScalarBase::Real => Value::Real(self.rng.unit_f64()),
                ScalarBase::String => Value::Str(String::new()),
                ScalarBase::Time => Value::Int(0),
            }),
            TypeExpr::List { element, .. } => {
                let length = self.rng.below((DEFAULT_GENERATED_LIST_MAX + 1) as u128) as usize;
                self.sample_list(element, length)
            }
            TypeExpr::Named { name, .. } => {
                if let Some((low, high)) = self.generation_int_range(ty)? {
                    return Ok(self.sample_integer_range(low, high));
                }
                if let Some(list @ TypeExpr::List { .. }) = self.resolved_hint_type(ty, 0) {
                    return self.sample_type(&list);
                }
                let types: &[crate::elab::ElaboratedType] = self.types;
                if let Some(t) = types.iter().find(|t| t.name == name.as_str()) {
                    // Clause 5.2.9: no object is of an interface type — a
                    // generated interface-typed field stays NULL.
                    if t.kind == DeclarationKind::Interface {
                        return Ok(Value::Void);
                    }
                    if t.kind == DeclarationKind::Type {
                        let names: Vec<&str> =
                            t.enumerals.iter().map(|e| e.name.as_str()).collect();
                        if names.is_empty() {
                            return Ok(Value::Void);
                        }
                        let pick = names[self.rng.below(names.len() as u128) as usize];
                        return Ok(Value::Enum {
                            type_name: name.clone(),
                            name: pick.to_owned(),
                        });
                    }
                }
                if self.depth > 50 {
                    return Err(self.error("E0406", "recursion too deep", origin_span()));
                }
                self.depth += 1;
                let index = self.instantiate(name);
                let result = self.gen_object(index, &[]);
                self.depth -= 1;
                result?;
                Ok(Value::Object(index))
            }
            TypeExpr::WhenQualified { value, base, .. } => {
                // A when-qualified field generates an instance of the
                // synthesized subtype view, whose when members (fields,
                // constraints) apply for it (6.7). Chained qualifiers
                // resolve to the combined view name.
                let Some(view_name) = when_view_name(value, base) else {
                    return Ok(Value::Void);
                };
                if self.depth > 50 {
                    return Err(self.error("E0406", "recursion too deep", origin_span()));
                }
                self.depth += 1;
                let index = self.instantiate(&view_name);
                let result = self.gen_object(index, &[]);
                self.depth -= 1;
                result?;
                // A spelling whose view was not synthesized still fixes
                // its qualifier words as determinants (6.7) — but after
                // the base fields' generation, which must not overwrite
                // them back.
                if !self.types.iter().any(|t| t.name == view_name) {
                    let words = when_spelling_words(value, base);
                    if let Some(base_name) = when_view_base(base) {
                        for word in words {
                            self.set_spelled_determinant(index, &base_name, &word);
                        }
                    }
                }
                Ok(Value::Object(index))
            }
            TypeExpr::InlineEnum { names, .. } => {
                // Random enumerand from the inline list.
                if names.is_empty() {
                    return Ok(Value::Void);
                }
                let pick = names[self.rng.below(names.len() as u128) as usize].clone();
                Ok(Value::Enum {
                    type_name: inline_enum_key(names),
                    name: pick,
                })
            }
            // A template reference generates an instance of its
            // monomorphized view (8.3); formals are bound only inside a
            // template's own declaration and yield nothing here.
            TypeExpr::TemplateRef { name, args, .. } => {
                let instance = crate::ast::template_instance_name(name, args);
                if self.depth > 50 {
                    return Err(self.error("E0406", "recursion too deep", origin_span()));
                }
                self.depth += 1;
                let index = self.instantiate(&instance);
                let result = self.gen_object(index, &[]);
                self.depth -= 1;
                result?;
                Ok(Value::Object(index))
            }
            // `typeof()`/`typeof_item()` placeholders resolve during
            // elaboration (5.9); reaching the sampler with one means the
            // static type was undetermined — nothing to generate. The
            // template shapes (a formal, a width-qualified formal, a
            // value actual) never sample.
            TypeExpr::TypeOf { .. } | TypeExpr::TypeOfItem { .. } => Ok(Value::Void),
            TypeExpr::Formal { .. } | TypeExpr::FormalWidth { .. } | TypeExpr::Value { .. } => {
                Ok(Value::Void)
            }
        }
    }

    fn below_width(&mut self, width: &Option<Box<Expr>>, default_bits: u32) -> i128 {
        self.rng.below(1u128 << width_bits(width, default_bits)) as i128
    }

    /// Select a method from an active view with a supported instance layout.
    fn explicit_method_owner(
        &self,
        receiver: usize,
        name: &str,
        span: crate::ast::Span,
    ) -> Result<&str, ExecError> {
        let nominal = self.instances[receiver].type_name.as_str();
        let Some(base) = self.types.iter().find(|ty| ty.name == nominal) else {
            return Ok(nominal);
        };
        if !base.when_of.is_empty() || base.whens.is_empty() {
            return Ok(nominal);
        }
        let mut selected = nominal;
        for view in self.types.iter().filter(|view| {
            !view.when_of.is_empty()
                && view.methods.get(base.methods.len()..).is_some_and(|added| {
                    added
                        .iter()
                        .any(|method| method.name == name && !method.is_static)
                })
                && view
                    .fields
                    .strip_prefix(base.fields.as_slice())
                    .is_some_and(|added| {
                        added
                            .iter()
                            .all(|field| self.is_dynamic_subtype_field(field))
                    })
                && (view.constraints == base.constraints || view.fields.len() > base.fields.len())
                && self.when_root_base(view).as_deref() == Some(nominal)
                && self.instance_matches_view(receiver, view, false)
        }) {
            if self.type_is_a(&view.name, selected) {
                selected = &view.name;
            } else if !self.type_is_a(selected, &view.name) {
                return Err(self.error(
                    "E0402",
                    format!("method '{name}' matches multiple active when subtypes of '{nominal}'"),
                    span,
                ));
            }
        }
        Ok(selected)
    }

    fn peek_statement_receiver(
        &self,
        expr: &Expr,
        frame: &Frame,
        me: Option<usize>,
    ) -> Option<usize> {
        match expr {
            Expr::Ident { name, .. } if name == "me" || name == "self" => me,
            Expr::Ident { name, .. } => match frame
                .locals
                .get(name)
                .or_else(|| me.and_then(|index| self.instances[index].get(name)))
            {
                Some(Value::Object(index)) => Some(*index),
                _ => None,
            },
            Expr::MemberAccess { object, name, .. } => {
                let index = self.peek_statement_receiver(object, frame, me)?;
                match self.instances[index].get(name) {
                    Some(Value::Object(index)) => Some(*index),
                    _ => None,
                }
            }
            Expr::Paren { expr, .. } => self.peek_statement_receiver(expr, frame, me),
            _ => None,
        }
    }

    fn statement_type_name(ty: &TypeExpr) -> Option<String> {
        match ty {
            TypeExpr::Named { name, .. } => Some(name.clone()),
            TypeExpr::WhenQualified { value, base, .. } => when_view_name(value, base),
            TypeExpr::TemplateRef { name, args, .. } => {
                Some(crate::ast::template_instance_name(name, args))
            }
            _ => None,
        }
    }

    /// Resolve receiver kinds without evaluating a receiver or argument.
    /// The later call preparation evaluates each expression exactly once.
    fn statement_receiver_type(
        &self,
        expr: &Expr,
        frame: &Frame,
        me: Option<usize>,
    ) -> Option<String> {
        if let Some(index) = self.peek_statement_receiver(expr, frame, me) {
            return Some(self.instances[index].type_name.clone());
        }
        if let Some(ty) = self.static_type_of(expr, frame, me) {
            return Self::statement_type_name(&ty);
        }
        match expr {
            Expr::Paren { expr, .. } => self.statement_receiver_type(expr, frame, me),
            Expr::New { ty: Some(ty), .. } | Expr::CastAs { ty, .. } => {
                Self::statement_type_name(ty)
            }
            Expr::Index { base, .. } => match self.static_type_of(base, frame, me)? {
                TypeExpr::List { element, .. } => Self::statement_type_name(&element),
                _ => None,
            },
            Expr::Call { callee, .. } => {
                let (owner, name) = match callee.as_ref() {
                    Expr::Ident { name, .. } => (self.instances[me?].type_name.clone(), name),
                    Expr::MemberAccess { object, name, .. } => {
                        (self.statement_receiver_type(object, frame, me)?, name)
                    }
                    _ => return None,
                };
                let method = self
                    .types
                    .iter()
                    .find(|ty| ty.name == owner)?
                    .methods
                    .iter()
                    .find(|method| method.name == *name)?;
                Self::statement_type_name(method.return_type.as_ref()?)
            }
            _ => None,
        }
    }

    /// A whole call used as a statement can carry a suspension without
    /// an expression-value continuation. Builtins and unresolved value
    /// receivers keep their ordinary expression dispatch.
    fn declared_statement_call(
        &mut self,
        expr: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Option<Flow>, ExecError> {
        if !self.suspend_eligible() {
            return Ok(None);
        }
        if let Expr::Paren { expr, .. } = expr {
            return self.declared_statement_call(expr, frame, me);
        }
        let Expr::Call { callee, args, span } = expr else {
            return Ok(None);
        };
        let (type_name, name) = match callee.as_ref() {
            Expr::Ident { name, .. } if !crate::builtins::is_builtin_routine(name) => {
                let Some(index) = me else {
                    return Ok(None);
                };
                (self.instances[index].type_name.clone(), name)
            }
            Expr::MemberAccess { object, name, .. }
                if !crate::builtins::is_builtin_routine(name) =>
            {
                let Some(type_name) = self.statement_receiver_type(object, frame, me) else {
                    return Ok(None);
                };
                (type_name, name)
            }
            _ => return Ok(None),
        };
        if !self.types.iter().any(|ty| {
            ty.name == type_name
                && ty
                    .methods
                    .iter()
                    .any(|method| method.name == *name && !method.is_static)
        }) {
            return Ok(None);
        }
        let hints = if args.iter().any(expr_needs_context) {
            self.call_arg_hints(callee, args.len(), frame, me)
        } else {
            Vec::new()
        };
        let mut values = Vec::with_capacity(args.len());
        for (index, arg) in args.iter().enumerate() {
            values.push(self.eval_with_hint(
                hints.get(index).cloned().flatten(),
                arg,
                frame,
                me,
            )?);
        }
        let receiver = match callee.as_ref() {
            Expr::Ident { .. } => me.expect("enclosing instance was checked"),
            Expr::MemberAccess { object, .. } => match self.eval(object, frame, me)? {
                Value::Object(index) => index,
                _ => return Err(self.error("E0402", "method call requires an object", *span)),
            },
            _ => unreachable!("callee shape was checked"),
        };
        self.begin_statement_call(receiver, name, values, *span, frame)
            .map(Some)
    }

    fn method_frame(
        &mut self,
        block: &MethodDecl,
        prototype: &MethodDecl,
        args: &[Value],
        span: crate::ast::Span,
    ) -> Result<Frame, ExecError> {
        if args.len() != block.params.len() {
            return Err(self.error(
                "E0402",
                format!(
                    "method '{}' expects {} argument(s), got {}",
                    block.name,
                    block.params.len(),
                    args.len()
                ),
                span,
            ));
        }
        let mut frame = Frame {
            return_type: block
                .return_type
                .clone()
                .or_else(|| prototype.return_type.clone()),
            ..Frame::default()
        };
        for (index, (parameter, arg)) in block.params.iter().zip(args).enumerate() {
            let declared = parameter.ty.as_ref().or_else(|| {
                prototype
                    .params
                    .get(index)
                    .and_then(|parameter| parameter.ty.as_ref())
            });
            if let Some(ty) = declared {
                frame.local_types.insert(parameter.name.clone(), ty.clone());
            }
            let value = self.bind_slot_value(arg.clone(), declared, span)?;
            frame.locals.insert(parameter.name.clone(), value);
        }
        Ok(frame)
    }

    /// Reference results start NULL; scalar/list/value results use the existing
    /// representation defaults. Creating a result slot must not instantiate a
    /// reference object or run its init hook.
    fn method_result_default(&mut self, ty: Option<&TypeExpr>) -> Value {
        let Some(ty) = ty.and_then(|ty| self.resolved_hint_type(ty, 0)) else {
            return Value::Void;
        };
        let value_type = match &ty {
            TypeExpr::Scalar { .. } | TypeExpr::List { .. } | TypeExpr::InlineEnum { .. } => true,
            TypeExpr::Named { name, .. } => {
                name == "set"
                    || self.types.iter().any(|entry| {
                        entry.name == *name
                            && matches!(
                                entry.kind,
                                crate::ast::DeclarationKind::Type
                                    | crate::ast::DeclarationKind::NumericType
                            )
                    })
            }
            TypeExpr::TemplateRef { name, args, .. } => {
                let canonical = crate::ast::template_instance_name(name, args);
                self.types.iter().any(|entry| {
                    entry.name == canonical
                        && entry.kind == crate::ast::DeclarationKind::NumericType
                })
            }
            _ => false,
        };
        if value_type {
            self.default_for(&ty)
        } else {
            Value::Void
        }
    }

    fn method_execution_frame(
        &mut self,
        block: &MethodDecl,
        program: &crate::methods::Program<'a>,
        progress: &crate::methods::Progress,
        kind: crate::methods::BodyKind,
        span: crate::ast::Span,
    ) -> Result<Frame, ExecError> {
        let mut frame = self.method_frame(block, program.prototype, &progress.args, span)?;
        frame.method_owner = program.owner.map(str::to_owned);
        if let Some(ty) = frame.return_type.clone()
            && !block.params.iter().any(|p| p.name == "result")
        {
            let value = if kind == crate::methods::BodyKind::After {
                self.bind_slot_value(progress.result.clone(), Some(&ty), span)?
            } else {
                self.method_result_default(Some(&ty))
            };
            frame.locals.insert("result".to_owned(), value);
            frame.local_types.insert("result".to_owned(), ty);
        }
        Ok(frame)
    }

    fn complete_method_body(
        progress: &mut crate::methods::Progress,
        block: &MethodDecl,
        kind: crate::methods::BodyKind,
        on_return: usize,
        frame: &Frame,
        flow: Flow,
    ) {
        let returned = matches!(&flow, Flow::Return(_));
        progress.result = match flow {
            Flow::Return(value) => value,
            _ if frame.return_type.is_some() => {
                frame.locals.get("result").cloned().unwrap_or(Value::Void)
            }
            _ => Value::Void,
        };
        if kind == crate::methods::BodyKind::Before && !returned {
            progress.args = block
                .params
                .iter()
                .map(|p| {
                    frame
                        .locals
                        .get(&p.name)
                        .expect("bound method parameter")
                        .clone()
                })
                .collect();
        }
        progress.pc = if returned { on_return } else { progress.pc + 1 };
    }

    fn execute_atomic_method(
        &mut self,
        program: &crate::methods::Program<'a>,
        args: Vec<Value>,
        me: Option<usize>,
        span: crate::ast::Span,
        locals: Option<&BTreeMap<String, Value>>,
    ) -> Result<Value, ExecError> {
        let mut progress = crate::methods::Progress::new(args);
        while let Some(step) = program.steps.get(progress.pc).copied() {
            if progress.control(step) {
                continue;
            }
            let crate::methods::Step::Body {
                method,
                kind,
                on_return,
            } = step
            else {
                progress.result =
                    self.method_result_default(program.prototype.return_type.as_ref());
                progress.pc += 1;
                continue;
            };
            let mut frame = self.method_execution_frame(method, program, &progress, kind, span)?;
            if let Some(locals) = locals {
                for (name, value) in locals {
                    frame
                        .locals
                        .entry(name.clone())
                        .or_insert_with(|| value.clone());
                }
            }
            let flow = self.exec_block(&method.body, &mut frame, me)?;
            if matches!(flow, Flow::Stop) {
                self.stop_requested = true;
                break;
            }
            Self::complete_method_body(&mut progress, method, kind, on_return, &frame, flow);
        }
        Ok(progress.result)
    }

    fn begin_statement_call(
        &mut self,
        receiver: usize,
        name: &str,
        args: Vec<Value>,
        span: crate::ast::Span,
        caller: &Frame,
    ) -> Result<Flow, ExecError> {
        let method_owner = self.explicit_method_owner(receiver, name, span)?.to_owned();
        let declared = resolve_method_blocks(self.types, &method_owner, name, span)
            .is_ok_and(|blocks| blocks.iter().any(|block| !block.is_static));
        if !declared {
            self.call_method_on_type(receiver, &method_owner, name, args, span)?;
            return Ok(Flow::Normal);
        }
        self.exec_statement_call(
            StatementCall {
                receiver,
                method_owner,
                name: name.to_owned(),
                progress: crate::methods::Progress::new(args),
                entry_complete: false,
                frame: Frame::default(),
                span,
            },
            caller,
            None,
        )
        .map(|flow| match flow {
            Flow::Return(_) => Flow::Normal,
            other => other,
        })
    }

    /// Carry one method call through all its composed blocks. The path
    /// stores each callee's locals at its call boundary; the scheduler's
    /// outer frame always remains the caller's frame.
    fn exec_statement_call(
        &mut self,
        mut call: StatementCall,
        caller: &Frame,
        mut resume: Option<&[PathLevel]>,
    ) -> Result<Flow, ExecError> {
        if self.depth > 200 {
            return Err(self.error("E0406", "recursion too deep", call.span));
        }
        self.depth += 1;
        let result = (|| {
            let types = self.types;
            resolve_method_blocks(types, &call.method_owner, &call.name, call.span)?;
            let program = crate::methods::Program::instance(
                types,
                self.method_layers,
                &call.method_owner,
                &call.name,
            );
            let call_level = self.exec_context.len().checked_sub(1).ok_or_else(|| {
                self.error(
                    "E0402",
                    "internal: method continuation without a caller",
                    call.span,
                )
            })?;
            if !call.entry_complete {
                if call.progress.args.len() != program.prototype.params.len() {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "method '{}' expects {} argument(s), got {}",
                            call.name,
                            program.prototype.params.len(),
                            call.progress.args.len()
                        ),
                        call.span,
                    ));
                }
                if let Some(event) =
                    self.entry_event_key(&program, &call.progress.args, call.receiver)?
                    && !is_every_cycle_event(&event)
                    && !self.event_occurred_this_cycle(&event)
                {
                    self.exec_context[call_level].child = Some(Child::Call(Box::new(call.clone())));
                    self.exec_context.push(PathLevel {
                        index: 0,
                        child: None,
                    });
                    let flow =
                        self.suspend_here(caller, call.span, false, self.cycle + 1, true, None);
                    self.exec_context.pop();
                    if let Some(pending) = &mut self.pending_suspension {
                        pending.wake_event = Some(event);
                    }
                    return flow;
                }
                call.entry_complete = true;
                resume = None;
            }
            while let Some(step) = program.steps.get(call.progress.pc).copied() {
                if call.progress.control(step) {
                    continue;
                }
                let crate::methods::Step::Body {
                    method,
                    kind,
                    on_return,
                } = step
                else {
                    call.progress.result =
                        self.method_result_default(program.prototype.return_type.as_ref());
                    call.progress.pc += 1;
                    continue;
                };
                let mut frame = if resume.is_some() {
                    call.frame.clone()
                } else {
                    self.method_execution_frame(method, &program, &call.progress, kind, call.span)?
                };
                call.frame = frame.clone();
                self.exec_context[call_level].child = Some(Child::Call(Box::new(call.clone())));
                let flow = match resume.take() {
                    Some(path) => self.exec_block_resumable(
                        &method.body,
                        &mut frame,
                        Some(call.receiver),
                        path,
                    )?,
                    None => self.exec_block(&method.body, &mut frame, Some(call.receiver))?,
                };
                match flow {
                    Flow::Suspend => {
                        let Some(pending) = self.pending_suspension.as_mut() else {
                            return Err(self.error(
                                "E0402",
                                "internal: method suspension without state",
                                call.span,
                            ));
                        };
                        call.frame = pending.frame.clone();
                        pending.path[call_level].child = Some(Child::Call(Box::new(call)));
                        pending.frame = caller.clone();
                        return Ok(Flow::Suspend);
                    }
                    Flow::Stop => {
                        self.stop_requested = true;
                        return Ok(Flow::Stop);
                    }
                    flow => Self::complete_method_body(
                        &mut call.progress,
                        method,
                        kind,
                        on_return,
                        &frame,
                        flow,
                    ),
                }
            }
            Ok(Flow::Return(call.progress.result))
        })();
        self.depth -= 1;
        result
    }

    fn call_method(
        &mut self,
        object_index: usize,
        name: &str,
        args: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let type_name = self.instances[object_index].type_name.clone();
        self.call_method_on_type(object_index, &type_name, name, args, span)
    }

    fn call_method_on_type(
        &mut self,
        object_index: usize,
        type_name: &str,
        name: &str,
        args: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let types: &[crate::elab::ElaboratedType] = self.types;
        let blocks = match resolve_method_blocks(types, type_name, name, span) {
            Ok(blocks) => blocks,
            Err(diagnostic) => {
                // No user method of the name: the predefined any_unit
                // queries (7.4) dispatch here (a user definition of the
                // same name wins, having resolved above).
                match (name, args.as_slice()) {
                    ("e_path", []) => return self.instance_e_path(object_index, span),
                    ("get_children", []) => {
                        return Ok(self.instance_children(object_index, false));
                    }
                    ("get_children", [Value::Bool(with_ports)]) => {
                        return Ok(self.instance_children(object_index, *with_ports));
                    }
                    ("get_ports", []) => return Ok(self.instance_ports(object_index)),
                    ("get_ports_recursively", []) => {
                        return Ok(self.instance_ports_recursively(object_index));
                    }
                    ("rerun", _) => return self.request_rerun(object_index, &args, span),
                    ("do_bind_unit", _) => return self.do_bind_unit(&args, span),
                    _ => {}
                }
                // The recognised-but-unimplemented 2019 surface (E0419)
                // reports instead of the unknown-method error.
                if let Some(stub) = self.unimplemented_2019(name, &args, span) {
                    return Err(stub);
                }
                return Err(diagnostic);
            }
        };
        // A static method is called as `Type::name(...)` (clause 17.2.2)
        // — the instance form has no static dispatch: it would hand the
        // method a `me` that a static method must not have.
        if blocks.iter().all(|block| block.is_static) {
            return Err(self.error(
                "E0402",
                format!(
                    "'{name}' is a static method of '{type_name}'; call it as '{type_name}::{name}(...)' (clause 17.2.2)"
                ),
                span,
            ));
        }
        if self.depth > 200 {
            return Err(self.error("E0406", "recursion too deep", span));
        }
        self.depth += 1;
        // Atomic callback/fallback dispatch. Scheduled instance calls use
        // exec_statement_call, including calls in ordinary expressions.
        self.atomic_depth += 1;
        let program = crate::methods::Program::instance(types, self.method_layers, type_name, name);
        let outcome = self.execute_atomic_method(&program, args, Some(object_index), span, None);
        self.atomic_depth -= 1;
        self.depth -= 1;
        outcome
    }

    /// `Type::method(args)` — the static method dispatch (clause
    /// 17.2.2): the composed static blocks of the declaring type run
    /// without a receiver. A static method is not a TCM: its body is an
    /// atomic region like an inline call, and bare static-field references
    /// inside it resolve against the declaring type and its ancestors.
    fn call_static_method(
        &mut self,
        type_name: &str,
        name: &str,
        args: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let blocks: Vec<&MethodDecl> = self
            .static_methods
            .get(type_name)
            .map(|methods| {
                methods
                    .iter()
                    .filter(|method| method.name == name)
                    .collect()
            })
            .unwrap_or_default();
        if blocks.is_empty() {
            return Err(self.error(
                "E0401",
                format!("static method '{type_name}::{name}' not found"),
                span,
            ));
        }
        if self.depth > 200 {
            return Err(self.error("E0406", "recursion too deep", span));
        }
        self.depth += 1;
        self.atomic_depth += 1;
        let previous_context = self.static_context.take();
        self.static_context = Some(type_name.to_owned());
        let program = crate::methods::Program::static_method(&blocks);
        let outcome = self.execute_atomic_method(&program, args, None, span, None);
        self.static_context = previous_context;
        self.atomic_depth -= 1;
        self.depth -= 1;
        outcome
    }

    /// The value of `Type::field` from the static store (clause
    /// 6.9.3/4.17.4). The well-formedness pass validates the access
    /// shape; a missing entry is a runtime gap (see the store's design
    /// note on `Interp::statics`).
    fn read_static_field(
        &self,
        type_name: &str,
        member: &str,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        self.statics
            .get(type_name)
            .and_then(|fields| fields.get(member))
            .cloned()
            .ok_or_else(|| {
                self.error(
                    "E0401",
                    format!("unknown static member '{type_name}::{member}'"),
                    span,
                )
            })
    }

    /// The declaring type of a static field referenced by bare name, or
    /// `None`. The starting point is the enclosing instance's type (an
    /// instance method sees its type's and its ancestors' statics) or,
    /// inside a static method, the static context's type. The walk
    /// follows the composed `base` chain (like parents, when views to
    /// their base) to the type whose registry declares the field — the
    /// same name its store entry lives under.
    fn bare_static_field_owner(&self, me: Option<usize>, name: &str) -> Option<String> {
        let start = match (me, &self.static_context) {
            (Some(index), _) => self.instances[index].type_name.clone(),
            (None, Some(type_name)) => type_name.clone(),
            (None, None) => return None,
        };
        self.static_field_owner_from(&start, name)
    }

    fn static_field_owner_from(&self, start: &str, name: &str) -> Option<String> {
        let mut current = start.to_owned();
        // The chain is bounded (elaboration rejects cycles); the cap
        // keeps a pathological type list from looping here.
        for _ in 0..64 {
            if let Some(fields) = self.static_fields.get(&current)
                && fields.iter().any(|field| field.name == name)
            {
                return Some(current);
            }
            let base = self
                .types
                .iter()
                .find(|ty| ty.name == current)
                .and_then(|ty| ty.base.clone())?;
            current = base;
        }
        None
    }

    /// Dispatch a built-in routine call.
    fn call_builtin(
        &mut self,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
        me: Option<usize>,
    ) -> Result<Value, ExecError> {
        if name == "out" {
            let text = self.format_values_checked(&values, span)?;
            self.output.push_str(&text);
            return Ok(Value::Void);
        }
        if name == "outf" {
            return self.call_outf(values, span);
        }
        if name == "dut_error" || name == "error" {
            let text = self.format_values_checked(&values, span)?;
            // Inside a failing check's else body the call reports that
            // check (its name selects set_check_by_name rules).
            let check_name = match self.active_check.as_mut() {
                Some(check) => {
                    check.reported = true;
                    check.name.clone()
                }
                None => None,
            };
            self.report_check_failure(check_name.as_deref(), Some(&text), name, me);
            return Ok(Value::Void);
        }
        if name == "message" {
            // 24.9.2.14: the message path first calls the receiving
            // instance's user_message_handler() when its type defines
            // one (an empty hook by default; `extend any_unit` refines
            // it for every unit), then the message text prints — the
            // severity argument is skipped in this subset (verbosity
            // filtering is not modeled).
            if let Some(index) = me {
                let type_name = self.instances[index].type_name.clone();
                if resolve_method_blocks(self.types, &type_name, "user_message_handler", span)
                    .is_ok()
                {
                    self.call_method(index, "user_message_handler", Vec::new(), span)?;
                }
            }
            let text = self.format_values_checked(&values[1..], span)?;
            self.output.push_str(&text);
            self.output.push('\n');
            return Ok(Value::Void);
        }
        if name == "append" {
            // String concatenation form; list append is a later milestone.
            let text = self.format_values_checked(&values, span)?;
            return Ok(Value::Str(text));
        }
        if name == "stop_run" {
            self.stop_requested = true;
            return Ok(Value::Void);
        }
        if name == "raise_objection" || name == "drop_objection" {
            return self.call_objection(name, &values, span);
        }
        if name == "pack" {
            // pack(NULL, item) packs the item's physical fields,
            // MSB-first in declaration order, into one integer. Only the
            // null-packing argument form occurs in the corpora; the
            // packing-options argument is ignored.
            let Some(Value::Object(index)) =
                values.iter().rev().find(|v| matches!(v, Value::Object(_)))
            else {
                return Err(self.error("E0402", "'pack' expects an object to pack", span));
            };
            return self.pack_object(*index, span);
        }
        if name.starts_with("hdl_") {
            return self.call_hdl(name, values, span);
        }
        if name == "set_check" || name == "set_check_by_name" {
            return self.call_set_check(name, &values, span);
        }
        if name == "do_bind" {
            // 9.13.3.2: perform the declarative port bindings — legal
            // only in the connect_ports() generation sub-phase (E0420
            // elsewhere). No procedural bindings are pending in the
            // `keep bind` model: the recorded edges apply statically.
            if !values.is_empty() {
                return Err(self.error(
                    "E0402",
                    format!("'do_bind' expects no arguments, got {}", values.len()),
                    span,
                ));
            }
            if !self.in_connect_ports {
                return Err(self.error(
                    "E0420",
                    "do_bind() may only be called in the connect_ports() sub-phase (9.13.3)",
                    span,
                ));
            }
            return Ok(Value::Void);
        }
        if name == "deep_copy" {
            // 29.2.2: the general deep copy (scalars, strings, sets,
            // lists, structs).
            let [value] = values.as_slice() else {
                return Err(self.error(
                    "E0402",
                    format!("'deep_copy' expects one argument, got {}", values.len()),
                    span,
                ));
            };
            return self.deep_copy_value(value, 0, span);
        }
        if let Some(diagnostic) = self.bare_annotation_api_call(name, span) {
            return Err(diagnostic);
        }
        // The recognised-but-unimplemented 2019 surface (E0419) sits
        // between the implemented builtins and the unknown-routine error.
        if let Some(diagnostic) = self.unimplemented_2019(name, &values, span) {
            return Err(diagnostic);
        }
        Err(self.error("E0405", format!("routine '{name}' is not supported"), span))
    }

    /// The clause 35.4 annotation API on `@T` (T10.3, LANG-17).
    ///
    /// - `@T.get_all_annotations()` is implemented for real: the list of
    ///   the type's recorded attachments (clause 35.3), each rendered
    ///   source-like with its attribute values as written — a
    ///   `list of string`.
    /// - `@T.is_applicable(element)` returns the default hook result,
    ///   TRUE: the default hook does not inspect its element, and an
    ///   annotation type cannot be extended (clause 35.2, E0320) nor
    ///   declare methods (E0137), so no restricting extension exists.
    /// - `@T.get_attached_annotation(element)` (non-repeatable types
    ///   only) and `@T.get_attached_annotations_list(element)` look up
    ///   the attachments of one definition element. This stage has no
    ///   `rf_definition_element` model (reflection, clause 32.1.3), so
    ///   the only `rf_definition_element` value a program can hold is
    ///   NULL: a NULL element and any non-reflection value are precise
    ///   E0402 argument diagnostics, and `get_attached_annotation()` on
    ///   a repeatable type is an E0402 type diagnostic.
    /// - `get_definition_element()` is an instance method of an
    ///   annotation; on the annotation type it is an E0402 receiver
    ///   diagnostic (annotations are recorded metadata here, never
    ///   instance values).
    ///
    /// The argument-element check is [`Self::annotation_element_argument`].
    fn call_annotation_type_method(
        &self,
        type_name: &str,
        name: &str,
        values: &[Value],
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let Some(&repeatable) = self.annotation_types.get(type_name) else {
            return Err(self.error(
                "E0401",
                format!("unknown annotation type '@{type_name}'"),
                span,
            ));
        };
        match name {
            "get_all_annotations" => {
                if !values.is_empty() {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "'get_all_annotations()' expects no arguments, got {}",
                            values.len()
                        ),
                        span,
                    ));
                }
                let items = self
                    .attached_annotations
                    .get(type_name)
                    .map(|annotations| {
                        annotations
                            .iter()
                            .map(|annotation| Value::Str(render_attached_annotation(annotation)))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                Ok(Value::List(ListValue {
                    items: Rc::new(RefCell::new(items)),
                    element: Some("string".to_owned()),
                }))
            }
            "get_attached_annotation" | "get_attached_annotations_list" => {
                if name == "get_attached_annotation" && repeatable {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "'get_attached_annotation()' is defined only for non-repeatable annotation types (clause 35.4); '@{type_name}' is repeatable; use 'get_attached_annotations_list()'"
                        ),
                        span,
                    ));
                }
                self.annotation_element_argument(type_name, name, values, span)?;
                Err(self.error(
                    "E0402",
                    format!(
                        "'@{type_name}.{name}()' got a NULL element: there is no definition element to look up (clause 35.4)"
                    ),
                    span,
                ))
            }
            "is_applicable" => {
                self.annotation_element_argument(type_name, name, values, span)?;
                Ok(Value::Bool(true))
            }
            "get_definition_element" => Err(self.error(
                "E0402",
                format!(
                    "'get_definition_element()' is an instance method of an annotation (clause 35.4) and cannot be called on the annotation type '@{type_name}'; this stage records annotations as metadata, not instance values"
                ),
                span,
            )),
            _ => Err(self.error(
                "E0405",
                format!("annotation type '@{type_name}' has no method '{name}'"),
                span,
            )),
        }
    }

    /// The element argument of the clause 35.4 element-taking calls:
    /// exactly one argument, an `rf_definition_element`. Without a
    /// reflection model the only such value is NULL (an
    /// `rf_definition_element`-typed variable defaults to it), so `Ok`
    /// means the element is NULL; any other value is an E0402 argument
    /// type diagnostic.
    fn annotation_element_argument(
        &self,
        type_name: &str,
        name: &str,
        values: &[Value],
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let [element] = values else {
            return Err(self.error(
                "E0402",
                format!("'{name}()' expects one argument, got {}", values.len()),
                span,
            ));
        };
        if matches!(element, Value::Void) {
            return Ok(());
        }
        Err(self.error(
            "E0402",
            format!(
                "'@{type_name}.{name}()' expects an rf_definition_element argument, got {}",
                self.value_kind(element)
            ),
            span,
        ))
    }

    /// A clause 35.4 annotation-API name called without the `@T`
    /// receiver (LANG-17): the static methods and the hook belong to an
    /// annotation type, and `get_definition_element()` to an annotation
    /// instance — neither is in scope for a bare call in this stage
    /// (annotation types declare no methods, E0137). `None` for other
    /// names.
    fn bare_annotation_api_call(&self, name: &str, span: crate::ast::Span) -> Option<ExecError> {
        let message = match name {
            "get_attached_annotation" | "get_attached_annotations_list" | "is_applicable" => {
                format!(
                    "'{name}()' is a method of an annotation type (clause 35.4); call it on the type, as '@name.{name}(element)'"
                )
            }
            "get_definition_element" => "'get_definition_element()' is an instance method of an annotation (clause 35.4) and needs an annotation receiver; this stage records annotations as metadata, not instance values".to_owned(),
            _ => return None,
        };
        Some(self.error("E0402", message, span))
    }

    /// Whether a bare call of a clause 35.4 annotation-API name resolves
    /// to a method the enclosing instance's type declares: such a user
    /// method wins over the [`Self::bare_annotation_api_call`]
    /// diagnostic (`is_applicable` is an ordinary method name too).
    fn bare_annotation_api_name_is_user_method(&self, name: &str, me: Option<usize>) -> bool {
        if !is_annotation_api_name(name) {
            return false;
        }
        let Some(index) = me else {
            return false;
        };
        let type_name = self.instances[index].type_name.as_str();
        self.types.iter().any(|ty| {
            ty.name == type_name
                && ty
                    .methods
                    .iter()
                    .any(|method| method.name == name && !method.is_static)
        })
    }

    /// The E0419 stub dispatch ([`UNIMPLEMENTED_2019`]): a recognised
    /// name with a compatible arity reports "'name()' is recognised
    /// (clause X) but not implemented in this stage"; a recognised name
    /// with the wrong arity reports the arity mismatch (the stubs parse
    /// and arity-check). `None` when the name is not in the table.
    fn unimplemented_2019(
        &self,
        name: &str,
        values: &[Value],
        span: crate::ast::Span,
    ) -> Option<ExecError> {
        let (_, clause, (min, max)) = UNIMPLEMENTED_2019
            .iter()
            .find(|(candidate, _, _)| *candidate == name)?;
        if values.len() < *min || values.len() > *max {
            let expected = if min == max {
                format!("{min}")
            } else {
                format!("{min}-{max}")
            };
            return Some(self.error(
                "E0402",
                format!(
                    "'{name}' expects {expected} argument(s), got {}",
                    values.len()
                ),
                span,
            ));
        }
        Some(self.error(
            "E0419",
            format!("'{name}()' is recognised (clause {clause}) but not implemented in this stage"),
            span,
        ))
    }

    /// `pack(NULL, obj)` — concatenate the object's physical fields
    /// MSB-first into one integer (per-field widths from their scalar
    /// declarations; non-physical and `!` fields are excluded).
    fn pack_object(&mut self, index: usize, span: crate::ast::Span) -> Result<Value, ExecError> {
        let type_name = self.instances[index].type_name.clone();
        let types: &[crate::elab::ElaboratedType] = self.types;
        let Some(ty) = types.iter().find(|t| t.name == type_name) else {
            return Err(self.error("E0401", format!("unknown type '{type_name}'"), span));
        };
        let mut packed: i128 = 0;
        for field in &ty.fields {
            if !field.physical || field.no_gen {
                continue;
            }
            let Some(value) = self.instances[index].get(&field.name) else {
                continue;
            };
            let Value::Int(bits) = value else {
                return Err(self.error(
                    "E0402",
                    format!("field '{}' cannot be packed (not an integer)", field.name),
                    span,
                ));
            };
            let width = field_width_bits(&field.ty).unwrap_or(1) as u32;
            packed = (packed << width) | (bits & ((1i128 << width) - 1));
        }
        Ok(Value::Int(packed))
    }

    /// Whether the instance's type declares a `simple_port`/`event_port`
    /// member of the name (clause 9). The declared list drives the
    /// lookup, not the instance's HDL-bound subset — every declared
    /// port is a member, bound or not.
    fn instance_has_port(&self, index: usize, name: &str) -> bool {
        self.instance_port_declarations(index)
            .any(|(_, port)| port.name == name)
    }

    fn instance_port_declarations(
        &self,
        index: usize,
    ) -> impl Iterator<Item = (&'a crate::elab::ElaboratedType, &'a crate::elab::PortInfo)> + '_
    {
        let nominal = &self.instances[index].type_name;
        self.types
            .iter()
            .filter_map(move |view| {
                let start = if &view.name == nominal {
                    0
                } else if self.active_when_view(index, view) {
                    self.when_parent(view)
                        .map_or(0, |parent| parent.ports.len())
                } else {
                    return None;
                };
                Some((view, &view.ports[start..]))
            })
            .flat_map(|(view, ports)| ports.iter().map(move |port| (view, port)))
    }

    fn instance_hdl_path(&self, index: usize, name: &str) -> Option<&str> {
        self.instances[index].port_path(name).or_else(|| {
            self.instance_port_declarations(index)
                .find(|(_, port)| port.name == name)
                .and_then(|(_, port)| port.hdl_path.as_deref())
        })
    }

    /// The predefined any_unit instance-path query (7.4): the dotted
    /// field path from `sys` (`sys.u1`, `sys.u2[0]`), following the
    /// same field order the field tree walks. `E0402` for an instance
    /// outside the tree under sys (a local `var`'s struct).
    fn instance_e_path(&self, target: usize, span: crate::ast::Span) -> Result<Value, ExecError> {
        let Some(sys_index) = self
            .instances
            .iter()
            .position(|instance| instance.type_name == "sys")
        else {
            return Err(self.error("E0402", "e_path() has no root sys instance", span));
        };
        fn walk(interp: &Interp, index: usize, path: &str, target: usize) -> Option<String> {
            if index == target {
                return Some(path.to_owned());
            }
            let fields: Vec<(String, Value)> = interp.instances[index]
                .fields
                .iter()
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect();
            for (field_name, value) in fields {
                match value {
                    Value::Object(child) => {
                        let child_path = format!("{path}.{field_name}");
                        if let Some(found) = walk(interp, child, &child_path, target) {
                            return Some(found);
                        }
                    }
                    Value::List(list) => {
                        let items = list.items.borrow().clone();
                        for (position, item) in items.iter().enumerate() {
                            let Value::Object(child) = item else {
                                continue;
                            };
                            let child_path = format!("{path}.{field_name}[{position}]");
                            if let Some(found) = walk(interp, *child, &child_path, target) {
                                return Some(found);
                            }
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        match walk(self, sys_index, "sys", target) {
            Some(path) => Ok(Value::Str(path)),
            None => Err(self.error(
                "E0402",
                "e_path() has no instance path: the struct is not in the field tree under sys",
                span,
            )),
        }
    }

    /// `get_children([with_ports])` (7.4.4): the direct child unit
    /// instances in instance-field declaration order — lists flatten in
    /// index order, NULL fields are skipped — plus, with the argument
    /// TRUE, the unit's own ports (the `any_port` children).
    fn instance_children(&self, index: usize, with_ports: bool) -> Value {
        let type_name = self.instances[index].type_name.clone();
        let types: &[crate::elab::ElaboratedType] = self.types;
        let mut children: Vec<Value> = Vec::new();
        if let Some(ty) = types.iter().find(|t| t.name == type_name) {
            for field in &ty.fields {
                let Some(value) = self.instances[index].get(&field.name) else {
                    continue;
                };
                match value {
                    Value::Object(_) if self.field_type_is_unit(&field.ty) => {
                        if !matches!(value, Value::Void) {
                            children.push(value.clone());
                        }
                    }
                    Value::List(list) => {
                        let element = match &field.ty {
                            TypeExpr::List { element, .. } => element.as_ref(),
                            _ => continue,
                        };
                        if !self.field_type_is_unit(element) {
                            continue;
                        }
                        let items = list.items.borrow().clone();
                        for item in items {
                            if matches!(item, Value::Object(_)) {
                                children.push(item);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if with_ports {
            children.extend(
                self.instance_port_declarations(index)
                    .map(|(_, port)| Value::Port {
                        owner: index,
                        name: port.name.clone(),
                    }),
            );
        }
        Value::List(ListValue {
            items: Rc::new(RefCell::new(children)),
            element: Some("any_unit".to_owned()),
        })
    }

    /// `get_ports()` (7.4.5): the unit's own ports as `any_port`
    /// handles, in declaration order.
    fn instance_ports(&self, index: usize) -> Value {
        let ports = self
            .instance_port_declarations(index)
            .map(|(_, port)| Value::Port {
                owner: index,
                name: port.name.clone(),
            })
            .collect();
        Value::List(ListValue {
            items: Rc::new(RefCell::new(ports)),
            element: Some("any_port".to_owned()),
        })
    }

    /// `get_ports_recursively()` (7.4.6): the unit's ports followed by
    /// every sub-instance's, in field-tree order.
    fn instance_ports_recursively(&self, index: usize) -> Value {
        let ports = self
            .field_tree(index)
            .into_iter()
            .flat_map(|owner| {
                self.instance_port_declarations(owner)
                    .map(move |(_, port)| Value::Port {
                        owner,
                        name: port.name.clone(),
                    })
            })
            .collect();
        Value::List(ListValue {
            items: Rc::new(RefCell::new(ports)),
            element: Some("any_port".to_owned()),
        })
    }

    /// Whether the type expression names a unit type (directly or
    /// through a when-qualified spelling).
    fn field_type_is_unit(&self, ty: &TypeExpr) -> bool {
        let types: &[crate::elab::ElaboratedType] = self.types;
        match ty {
            TypeExpr::Named { name, .. } => types
                .iter()
                .any(|t| t.name == *name && t.kind == DeclarationKind::Unit),
            TypeExpr::WhenQualified { base, .. } => self.field_type_is_unit(base),
            _ => false,
        }
    }

    /// The 9.13 port binding methods over the `keep bind` simple_port
    /// model plus the `do_bind_unit()` edges: `get_bound_set()`
    /// (9.13.9), `is_connected()` (9.13.10), `disconnect()` (9.13.11),
    /// `disconnect_bound_set()` (9.13.12) and `remap_hdl_path()` are
    /// implemented. `connect()` is the directed method-port connection;
    /// only simple and event ports exist in this stage (method ports
    /// are not parsed), so on those receivers it is an E0402 operand
    /// error that names the binding forms that do apply.
    fn call_port_method(
        &mut self,
        owner: usize,
        port: &str,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        match (name, values.as_slice()) {
            ("get_bound_set", []) => {
                // 9.13.9: the bound set contains the port itself; a
                // disconnected port's set is the port alone. The set's
                // members are the port handles of the owner instance —
                // the `keep bind` model binds a type's own ports to
                // each other.
                let members = self.port_bound_set(owner, port);
                let items = members
                    .into_iter()
                    .map(|(member_owner, member_name)| Value::Port {
                        owner: member_owner,
                        name: member_name,
                    })
                    .collect();
                Ok(Value::List(ListValue {
                    items: Rc::new(RefCell::new(items)),
                    element: Some("any_port".to_owned()),
                }))
            }
            ("is_connected", []) => Ok(Value::Bool(self.port_is_connected(owner, port))),
            ("disconnect", []) => {
                // 9.13.11: remove every connection of the port; its
                // bound set becomes the port itself.
                let node = (owner, port.to_owned());
                self.unit_port_binds
                    .retain(|(first, second)| *first != node && *second != node);
                self.disconnected_ports.insert(node);
                Ok(Value::Void)
            }
            ("connect", [_]) => {
                let kind = self.port_kind_name(owner, port);
                Err(self.error(
                    "E0402",
                    format!(
                        "'connect()' connects method ports (9.13); '{port}' is {kind}, which binds \
                         through keep bind() or do_bind_unit(); method ports are not modelled in \
                         this stage"
                    ),
                    span,
                ))
            }
            ("connect", _) => Err(self.error(
                "E0402",
                format!("'connect' expects 1 argument(s), got {}", values.len()),
                span,
            )),
            ("remap_hdl_path", _) => self.remap_port_hdl_path(owner, port, &values, span),
            ("disconnect_bound_set", []) => {
                // 9.13.12: disconnect every port of the bound set.
                let members = self.port_bound_set(owner, port);
                for member in members {
                    self.unit_port_binds
                        .retain(|(first, second)| *first != member && *second != member);
                    self.disconnected_ports.insert(member);
                }
                Ok(Value::Void)
            }
            _ => {
                if let Some(diagnostic) = self.unimplemented_2019(name, &values, span) {
                    return Err(diagnostic);
                }
                Err(self.error(
                    "E0401",
                    format!("unknown method '{name}' on port '{port}'"),
                    span,
                ))
            }
        }
    }

    /// The port's bound set (9.13.9): the connected component of the
    /// type's `keep bind(p, q)` edges that contains the port, the port
    /// itself included — over the owning instance's ports (the model's
    /// binds are intra-instance). Edges touching a port disconnected
    /// since run start drop out.
    fn port_bound_set(&self, owner: usize, port: &str) -> Vec<(usize, String)> {
        let start = (owner, port.to_owned());
        let mut visited: BTreeSet<(usize, String)> = BTreeSet::from([start.clone()]);
        let mut queue = vec![start];
        while let Some(current) = queue.pop() {
            let mut partners: Vec<(usize, String)> = Vec::new();
            // The type's `keep bind` edges between the instance's own
            // ports; an edge to (or from) a port disconnected on this
            // instance no longer connects.
            if !self.disconnected_ports.contains(&current)
                && let Some(edges) = self
                    .type_port_binds
                    .get(&self.instances[current.0].type_name)
            {
                for (first, second) in edges {
                    let partner = if *first == current.1 {
                        second
                    } else if *second == current.1 {
                        first
                    } else {
                        continue;
                    };
                    let partner = (current.0, partner.clone());
                    if !self.disconnected_ports.contains(&partner) {
                        partners.push(partner);
                    }
                }
            }
            // The procedural `do_bind_unit()` edges, across instances.
            // `disconnect()` removes these outright, so an edge present
            // here was made after any disconnect of its ports.
            for (first, second) in &self.unit_port_binds {
                if *first == current {
                    partners.push(second.clone());
                } else if *second == current {
                    partners.push(first.clone());
                }
            }
            for partner in partners {
                if visited.insert(partner.clone()) {
                    queue.push(partner);
                }
            }
        }
        visited.into_iter().collect()
    }

    /// The port's declared kind, for diagnostics.
    fn port_kind_name(&self, owner: usize, port: &str) -> &'static str {
        let is_event = self
            .instance_port_declarations(owner)
            .find(|(_, info)| info.name == port)
            .is_some_and(|(_, info)| info.is_event);
        if is_event {
            "an event_port"
        } else {
            "a simple_port"
        }
    }

    /// `rerun()` (28.3.5.1) on any struct: deactivate it at the end of
    /// the current tick (its coroutines removed, `quit()` run) and
    /// reactivate it at the start of the next cycle (`run()` run again).
    /// Legal only while the run-phase scheduler runs (`E0420`
    /// elsewhere); a second request in the same tick is one rerun.
    fn request_rerun(
        &mut self,
        index: usize,
        args: &[Value],
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        if !args.is_empty() {
            return Err(self.error(
                "E0402",
                format!("'rerun' expects 0 argument(s), got {}", args.len()),
                span,
            ));
        }
        if !self.in_run_phase {
            return Err(self.error(
                "E0420",
                "rerun() may only be called during the run phase (28.3.5.1)",
                span,
            ));
        }
        if !self.pending_reruns.contains(&index) {
            self.pending_reruns.push(index);
        }
        Ok(Value::Void)
    }

    /// `do_bind_unit(unit1, unit2)` (9.13.5): bind every port of
    /// `unit1` to the port of the same name in `unit2`. The call is
    /// directed (not symmetric): every `unit1` port needs a same-named
    /// port of the same kind (simple or event) in `unit2`, while
    /// `unit2`'s other ports stay as they are. Legal only in the
    /// connect_ports() sub-phase (`E0420` elsewhere). The arguments are
    /// validated before any edge is recorded, so a failing call binds
    /// nothing. Port directions and element types are not compared:
    /// the elaborated port model does not keep them.
    fn do_bind_unit(&mut self, args: &[Value], span: crate::ast::Span) -> Result<Value, ExecError> {
        let [first, second] = args else {
            return Err(self.error(
                "E0402",
                format!("'do_bind_unit' expects 2 argument(s), got {}", args.len()),
                span,
            ));
        };
        if !self.in_connect_ports {
            return Err(self.error(
                "E0420",
                "do_bind_unit() may only be called in the connect_ports() sub-phase (9.13.3)",
                span,
            ));
        }
        let mut units = [0usize; 2];
        for (slot, value) in units.iter_mut().zip([first, second]) {
            let Value::Object(index) = value else {
                return Err(self.error(
                    "E0402",
                    format!(
                        "'do_bind_unit' expects two unit instances, got {}",
                        self.value_kind(value)
                    ),
                    span,
                ));
            };
            let type_name = &self.instances[*index].type_name;
            let base = type_name.rsplit(' ').next().unwrap_or(type_name);
            let is_unit = self
                .types
                .iter()
                .any(|t| t.name == base && t.kind == DeclarationKind::Unit);
            if !is_unit {
                return Err(self.error(
                    "E0402",
                    format!("'do_bind_unit' expects two unit instances, got struct '{type_name}'"),
                    span,
                ));
            }
            *slot = *index;
        }
        let [source, target] = units;
        if source == target {
            return Err(self.error(
                "E0402",
                "'do_bind_unit' cannot bind a unit instance to itself",
                span,
            ));
        }
        let target_ports: Vec<(String, bool)> = self
            .instance_port_declarations(target)
            .map(|(_, port)| (port.name.clone(), port.is_event))
            .collect();
        let source_ports: Vec<(String, bool)> = self
            .instance_port_declarations(source)
            .map(|(_, port)| (port.name.clone(), port.is_event))
            .collect();
        let mut edges = Vec::new();
        for (name, is_event) in source_ports {
            let Some((_, target_event)) = target_ports.iter().find(|(other, _)| *other == name)
            else {
                return Err(self.error(
                    "E0402",
                    format!(
                        "'do_bind_unit': port '{name}' of '{}' has no port of the same name in '{}'",
                        self.instances[source].type_name, self.instances[target].type_name
                    ),
                    span,
                ));
            };
            if *target_event != is_event {
                return Err(self.error(
                    "E0402",
                    format!(
                        "'do_bind_unit': port '{name}' is {} in '{}' but {} in '{}'",
                        self.port_kind_name(source, &name),
                        self.instances[source].type_name,
                        self.port_kind_name(target, &name),
                        self.instances[target].type_name
                    ),
                    span,
                ));
            }
            for (owner, port) in [(source, &name), (target, &name)] {
                let type_name = &self.instances[owner].type_name;
                if self
                    .type_port_unbound
                    .get(type_name)
                    .is_some_and(|ports| ports.contains(port))
                {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "'do_bind_unit': port '{port}' of '{type_name}' is declared \
                             keep bind({port}, empty)"
                        ),
                        span,
                    ));
                }
            }
            edges.push(((source, name.clone()), (target, name)));
        }
        for edge in edges {
            let reversed = (edge.1.clone(), edge.0.clone());
            if !self.unit_port_binds.contains(&edge) && !self.unit_port_binds.contains(&reversed) {
                self.unit_port_binds.push(edge);
            }
        }
        Ok(Value::Void)
    }

    /// `port.remap_hdl_path(path)` (9.13): replace the port's HDL path
    /// on this instance (a `keep <port>.hdl_path() == ..` binding
    /// included) with `path`. Legal only in the connect_ports()
    /// sub-phase, before any port value is accessed (`E0420`
    /// elsewhere); the path must be a non-empty string.
    fn remap_port_hdl_path(
        &mut self,
        owner: usize,
        port: &str,
        values: &[Value],
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let [value] = values else {
            return Err(self.error(
                "E0402",
                format!(
                    "'remap_hdl_path' expects 1 argument(s), got {}",
                    values.len()
                ),
                span,
            ));
        };
        let Value::Str(path) = value else {
            return Err(self.error(
                "E0402",
                format!(
                    "'remap_hdl_path' expects a string path, got {}",
                    self.value_kind(value)
                ),
                span,
            ));
        };
        if path.is_empty() {
            return Err(self.error("E0402", "'remap_hdl_path' expects a non-empty path", span));
        }
        if !self.in_connect_ports {
            return Err(self.error(
                "E0420",
                "remap_hdl_path() may only be called in the connect_ports() sub-phase (9.13.3)",
                span,
            ));
        }
        let ports = &mut self.instances[owner].ports;
        match ports.iter_mut().find(|(name, _)| name == port) {
            Some((_, slot)) => *slot = path.clone(),
            None => ports.push((port.to_owned(), path.clone())),
        }
        Ok(Value::Void)
    }

    /// 9.13.10: TRUE when the port is connected — a bound set larger
    /// than the port itself, or an HDL path on the port. A port bound
    /// to nothing on purpose (`keep bind(p, empty)`) and a
    /// disconnected port are FALSE either way.
    fn port_is_connected(&self, owner: usize, port: &str) -> bool {
        let type_name = self.instances[owner].type_name.clone();
        if self
            .type_port_unbound
            .get(&type_name)
            .is_some_and(|ports| ports.iter().any(|name| name == port))
        {
            return false;
        }
        if self.disconnected_ports.contains(&(owner, port.to_owned())) {
            return false;
        }
        if self.port_bound_set(owner, port).len() > 1 {
            return true;
        }
        self.instance_hdl_path(owner, port).is_some()
    }

    /// Coverage configuration (29.9). Category and option arguments
    /// are names; only option values evaluate in the caller's frame.
    /// Configuration changes commit together after validation.
    fn set_runtime_config(
        &mut self,
        routine: &str,
        args: &[Expr],
        span: crate::ast::Span,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Value, ExecError> {
        let maximum = routine == "set_config_max";
        if args.len() < 3 || args.len().is_multiple_of(2) {
            return Err(self.error(
                "E0402",
                format!("{routine} expects a category and one or more option/value pairs (29.9)"),
                span,
            ));
        }
        let Expr::Ident { name: category, .. } = &args[0] else {
            return Err(self.error(
                "E0402",
                format!("{routine} category must be a keyword"),
                span,
            ));
        };
        match category.as_str() {
            "cover" => {}
            "print" | "memory" => {
                return self.set_auxiliary_config(routine, category, args, frame, me);
            }
            _ => {
                return Err(self.error(
                    "E0419",
                    format!("{routine} category '{category}' is not implemented (29.9)"),
                    span,
                ));
            }
        }
        let mut config = self.coverage_config.clone();
        for pair in args[1..].as_chunks::<2>().0 {
            let Expr::Ident { name: option, .. } = &pair[0] else {
                return Err(self.error(
                    "E0402",
                    format!("{routine} option must be a keyword"),
                    span,
                ));
            };
            match option.as_str() {
                "mode" | "check_illegal_immediately" if maximum => {
                    return Err(self.error(
                        "E0402",
                        format!("set_config_max expects a numeric option, got '{option}'"),
                        pair[0].span(),
                    ));
                }
                "mode" => {
                    // Values are implementation-defined (29.9). Off
                    // pauses collection; both collecting modes retain
                    // counts. No interactive post-processing API exists.
                    config.mode = match &pair[1] {
                        Expr::Ident { name, .. } if name == "normal" || name == "count_only" => {
                            true
                        }
                        Expr::Ident { name, .. } if name == "off" => false,
                        expr => {
                            match self.eval(expr, frame, me)? {
                                Value::Bool(enabled) => enabled,
                                _ => return Err(self.error(
                                    "E0402",
                                    "cover mode expects normal, count_only, off or a Boolean value",
                                    pair[1].span(),
                                )),
                            }
                        }
                    };
                }
                "max_int_buckets" => {
                    let Value::Int(count) = self.eval(&pair[1], frame, me)? else {
                        return Err(self.error(
                            "E0402",
                            "max_int_buckets expects an integer",
                            pair[1].span(),
                        ));
                    };
                    // A documented resource bound, not a language
                    // bound. Builder clients can choose their own cap.
                    if !(0..=65_536).contains(&count) {
                        return Err(self.error(
                            "E0402",
                            "max_int_buckets must be between 0 and 65536",
                            pair[1].span(),
                        ));
                    }
                    let count = count as u64;
                    config.max_int_buckets = if maximum {
                        config.max_int_buckets.max(count)
                    } else {
                        count
                    };
                }
                "check_illegal_immediately" => {
                    let Value::Bool(enabled) = self.eval(&pair[1], frame, me)? else {
                        return Err(self.error(
                            "E0402",
                            "check_illegal_immediately expects a Boolean value",
                            pair[1].span(),
                        ));
                    };
                    config.check_illegal_immediately = enabled;
                }
                "at_least" => {
                    let Value::Int(goal) = self.eval(&pair[1], frame, me)? else {
                        return Err(self.error(
                            "E0402",
                            "at_least expects an integer",
                            pair[1].span(),
                        ));
                    };
                    let goal = u64::try_from(goal).map_err(|_| {
                        self.error(
                            "E0402",
                            "at_least must be a nonnegative u64 value",
                            pair[1].span(),
                        )
                    })?;
                    config.at_least = if maximum {
                        config.at_least.max(goal)
                    } else {
                        goal
                    };
                }
                _ => {
                    return Err(self.error(
                        "E0419",
                        format!("cover configuration option '{option}' is not implemented (29.9)"),
                        pair[0].span(),
                    ));
                }
            }
        }
        if config.max_int_buckets != self.coverage_config.max_int_buckets
            || config.at_least != self.coverage_config.at_least
        {
            if self.evaluating_coverage {
                return Err(self.error(
                    "E0402",
                    "coverage schema options cannot change during coverage expression evaluation",
                    span,
                ));
            }
            if self
                .coverage
                .iter()
                .flat_map(|entry| &entry.groups)
                .any(|group| group.samples != 0)
            {
                return Err(self.error(
                    "E0402",
                    if config.max_int_buckets != self.coverage_config.max_int_buckets {
                        "max_int_buckets cannot change after coverage sampling starts"
                    } else {
                        "at_least cannot change after coverage sampling starts"
                    },
                    span,
                ));
            }
            let schema_config = crate::coverage::CoverageConfig {
                mode: true,
                ..config.clone()
            };
            self.coverage = crate::coverage::build_types(self.types, &schema_config);
            self.overall_grade = None;
        }
        self.coverage_was_enabled |= config.mode;
        self.coverage_config = config;
        Ok(Value::Void)
    }

    /// The `print` and `memory` configuration categories (29.9). Every
    /// pair is validated before any value commits, as for `cover`.
    /// `print radix` takes `dec`, `hex` or `bin` and affects `print`
    /// actions executed after the call. `memory gc_threshold` takes a
    /// nonnegative integer; with no garbage collector it is recorded only.
    fn set_auxiliary_config(
        &mut self,
        routine: &str,
        category: &str,
        args: &[Expr],
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Value, ExecError> {
        let maximum = routine == "set_config_max";
        let mut radix = self.print_radix;
        let mut gc_threshold = self.memory_gc_threshold;
        for pair in args[1..].as_chunks::<2>().0 {
            let Expr::Ident { name: option, .. } = &pair[0] else {
                return Err(self.error(
                    "E0402",
                    format!("{routine} option must be a keyword"),
                    pair[0].span(),
                ));
            };
            match (category, option.as_str()) {
                ("print", "radix") if maximum => {
                    return Err(self.error(
                        "E0402",
                        format!("set_config_max expects a numeric option, got '{option}'"),
                        pair[0].span(),
                    ));
                }
                ("print", "radix") => {
                    radix = match &pair[1] {
                        Expr::Ident { name, .. } if name == "dec" => PrintRadix::Dec,
                        Expr::Ident { name, .. } if name == "hex" => PrintRadix::Hex,
                        Expr::Ident { name, .. } if name == "bin" => PrintRadix::Bin,
                        expr => {
                            return Err(self.error(
                                "E0402",
                                "print radix expects dec, hex or bin",
                                expr.span(),
                            ));
                        }
                    };
                }
                ("memory", "gc_threshold") => {
                    let Value::Int(bytes) = self.eval(&pair[1], frame, me)? else {
                        return Err(self.error(
                            "E0402",
                            "gc_threshold expects an integer",
                            pair[1].span(),
                        ));
                    };
                    let bytes = u64::try_from(bytes).map_err(|_| {
                        self.error(
                            "E0402",
                            "gc_threshold must be a nonnegative u64 value",
                            pair[1].span(),
                        )
                    })?;
                    gc_threshold = Some(match gc_threshold {
                        Some(current) if maximum => current.max(bytes),
                        _ => bytes,
                    });
                }
                _ => {
                    return Err(self.error(
                        "E0419",
                        format!(
                            "{category} configuration option '{option}' is not implemented (29.9)"
                        ),
                        pair[0].span(),
                    ));
                }
            }
        }
        self.print_radix = radix;
        self.memory_gc_threshold = gc_threshold;
        Ok(Value::Void)
    }

    /// The accepted configuration reported in [`RunResult`].
    fn runtime_config(&self) -> RuntimeConfig {
        RuntimeConfig {
            cover: self.coverage_config.clone(),
            print_radix: self.print_radix,
            memory_gc_threshold: self.memory_gc_threshold,
        }
    }

    /// The `covers` singleton methods (14.9): the procedural cover
    /// group sampling (14.8.2.10), the overall grade compute/read pair
    /// (14.9.6), the coverage-database path query, and the
    /// configuration calls that fall to the E0419 table.
    fn call_covers_method(
        &mut self,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        match (name, values.as_slice()) {
            ("sample_cg", [Value::Str(spec)]) => {
                // 14.8.2.10: sample a cover group (all its instances)
                // by name, without emitting its sampling event — not
                // permitted before the post_generate() sub-phase ran.
                if !self.post_generate_done {
                    return Err(self.error(
                        "E0402",
                        "covers.sample_cg() is not permitted before the post_generate() sub-phase (14.8.2.10)",
                        span,
                    ));
                }
                self.sample_cover_group_by_name(spec, span)?;
                Ok(Value::Void)
            }
            ("sample_cg", _) => Err(self.error(
                "E0402",
                "'covers.sample_cg' expects the cover group name string (\"type.group\")",
                span,
            )),
            ("compute_overall_grade", []) => Ok(Value::Real(self.compute_overall_grade_value())),
            ("get_overall_grade", []) => {
                // 14.9.6: reads the last computed value; a run that
                // never computed one computes it once here (the read
                // cannot fail, so the split keeps the compute/write
                // pairing observable without a stale-zero state).
                if self.overall_grade.is_none() {
                    self.compute_overall_grade_value();
                }
                Ok(Value::Real(self.overall_grade.unwrap_or(0.0)))
            }
            ("get_ucd_path", []) => {
                // 14.9.15-14.9.17: the coverage-database file path —
                // coverage-database files are out of scope for this
                // stage (no coverage database is written), so the path
                // is the empty string.
                Ok(Value::Str(String::new()))
            }
            _ => {
                if let Some(diagnostic) = self.unimplemented_2019(name, &values, span) {
                    return Err(diagnostic);
                }
                Err(self.error(
                    "E0405",
                    format!("method 'covers.{name}' is not supported"),
                    span,
                ))
            }
        }
    }

    /// The normalised overall coverage grade (14.9.6): the mean grade
    /// over every collected group that has one, 0.0-1.0 (the grade
    /// model is the covered-bucket fraction; the 1M-100M raw scale the
    /// prose normalises is Specman-internal). Stores the value for
    /// `get_overall_grade()`.
    fn compute_overall_grade_value(&mut self) -> f64 {
        self.prepare_coverage_instances(true);
        self.refresh_coverage_effects();
        if !self.coverage_was_enabled {
            self.overall_grade = Some(0.0);
            return 0.0;
        }
        let mut sum = 0.0f64;
        let mut count = 0usize;
        for entry in &self.coverage {
            for group in entry.groups.iter().filter(|group| group.is_reported()) {
                if let Some(grade) = group.grade() {
                    sum += grade;
                    count += 1;
                }
            }
        }
        let grade = if count == 0 { 0.0 } else { sum / count as f64 };
        self.overall_grade = Some(grade);
        grade
    }

    /// `covers.sample_cg("type.group")` (14.8.2.10): sample every live
    /// instance of the type that owns a group of the name, once per
    /// instance, without emitting the group's sampling event. Cover
    /// groups identify by their recorded name here — the sampling
    /// event's path as written (the parser's group naming).
    fn sample_cover_group_by_name(
        &mut self,
        spec: &str,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let Some((type_name, group_name)) = spec.rsplit_once('.') else {
            return Err(self.error("E0402", "covers.sample_cg expects \"type.group\"", span));
        };
        let Some(entry_index) = self
            .coverage
            .iter()
            .position(|entry| entry.type_name == type_name)
        else {
            return Err(self.error(
                "E0401",
                format!("no cover group '{spec}': type '{type_name}' has no coverage"),
                span,
            ));
        };
        let group_indices: Vec<usize> = self.coverage[entry_index]
            .groups
            .iter()
            .enumerate()
            .filter(|(_, group)| group.name == group_name && group.unit_owner.is_none())
            .map(|(index, _)| index)
            .collect();
        if group_indices.is_empty() {
            return Err(self.error(
                "E0401",
                format!("no cover group named '{group_name}' on type '{type_name}'"),
                span,
            ));
        }
        let instance_indices: Vec<usize> = self
            .instances
            .iter()
            .enumerate()
            .filter(|(owner, _)| {
                self.types
                    .iter()
                    .find(|ty| ty.name == type_name)
                    .is_some_and(|ty| self.instance_carries_type(*owner, ty))
            })
            .map(|(index, _)| index)
            .collect();
        for owner in instance_indices {
            for group_index in &group_indices {
                self.sample_group_on_instance(entry_index, *group_index, owner, span);
            }
        }
        Ok(())
    }

    /// The `files` singleton methods (30.5): `flush_log_file()` (30.5.16)
    /// commits the log written so far. The run's log is its captured
    /// output (there is no separate log-file sink in this stage), so
    /// the flush records the output length at the call in
    /// [`RunResult::log_flushes`]. Every other member is unsupported.
    fn call_files_method(
        &mut self,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        if name == "flush_log_file" {
            if !values.is_empty() {
                return Err(self.error(
                    "E0402",
                    format!(
                        "'flush_log_file' expects 0 argument(s), got {}",
                        values.len()
                    ),
                    span,
                ));
            }
            self.log_flushes.push(self.output.len());
            return Ok(Value::Void);
        }
        if let Some(diagnostic) = self.unimplemented_2019(name, &values, span) {
            return Err(diagnostic);
        }
        Err(self.error(
            "E0405",
            format!("method 'files.{name}' is not supported"),
            span,
        ))
    }

    // -----------------------------------------------------------------
    // Check effects (16.3.6, 16.3.7) and objections. The modeled
    // subset, documented rather than guessed:
    // - A check failure is a failing `check [name] that` action or a
    //   `dut_error()`/`error()` call. A failing check counts once: the
    //   first `dut_error` of its else body reports it with that
    //   message; a body that reports nothing reports it silently with an
    //   empty message.
    // - `set_check(match, effect [, root_unit])` installs a rule matched
    //   against the failure's message text: case-insensitive, whole
    //   string, `...` matches any characters and `*` any run of
    //   non-whitespace characters; an AWK-style `/.../` pattern reports
    //   E0410. `set_check_by_name(name, effect [, root_unit])` matches
    //   the check's name exactly; unnamed checks and bare `dut_error`
    //   calls never match it.
    // - With a root unit, a rule applies only to failures raised by an
    //   instance in that unit's field tree. Rules apply to failures after
    //   the call; the last matching rule wins.
    // - Effects: ERROR and ERROR_CONTINUE count a DUT error, print the
    //   message and continue (the stage default when no rule matches;
    //   whether ERROR should halt the run is not modeled);
    //   ERROR_BREAK_RUN counts, prints and then stops the run as
    //   `stop_run()` does; WARNING counts a DUT warning and prints the
    //   message as a warning; IGNORE drops the failure. ERROR_AUTOMATIC
    //   is recognised and reports E0419; other values report E0402.
    // - Objections: only the TEST_DONE kind, one run-wide count. The
    //   drop that returns it to zero stops scheduling TCMs; the post-run
    //   phases still run. Dropping below zero reports E0402. Per-unit
    //   counters, drain time and the objection query/hook methods are
    //   not modeled.
    // Expect-rule failures and coverage `illegal` reports keep their own
    // counting paths and are not subject to check-effect rules.
    // -----------------------------------------------------------------

    /// `set_check` / `set_check_by_name`: validate and record one rule.
    fn call_set_check(
        &mut self,
        name: &str,
        values: &[Value],
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let by_name = name == "set_check_by_name";
        if values.len() < 2 || values.len() > 3 {
            return Err(self.error(
                "E0402",
                format!("'{name}' expects 2 or 3 arguments, got {}", values.len()),
                span,
            ));
        }
        let Value::Str(pattern) = &values[0] else {
            let what = if by_name {
                "the check name"
            } else {
                "the match string"
            };
            return Err(self.error(
                "E0402",
                format!("'{name}' expects {what} as a string first"),
                span,
            ));
        };
        if by_name {
            if pattern.contains('*') || pattern.contains("...") {
                return Err(self.error(
                    "E0410",
                    "'set_check_by_name' matches a check name exactly; wildcard patterns are not supported",
                    span,
                ));
            }
        } else if pattern.len() >= 2 && pattern.starts_with('/') && pattern.ends_with('/') {
            return Err(self.error(
                "E0410",
                "AWK-style regular expression string matching is not supported",
                span,
            ));
        }
        let effect = match &values[1] {
            Value::Enum { name: effect, .. } => match effect.as_str() {
                "ERROR" => Some(CheckEffect::Error),
                "ERROR_CONTINUE" => Some(CheckEffect::ErrorContinue),
                "ERROR_BREAK_RUN" => Some(CheckEffect::ErrorBreakRun),
                "WARNING" => Some(CheckEffect::Warning),
                "IGNORE" => Some(CheckEffect::Ignore),
                "ERROR_AUTOMATIC" => {
                    return Err(self.error(
                        "E0419",
                        "check effect 'ERROR_AUTOMATIC' is recognised (clause 16.3.6) but not implemented in this stage",
                        span,
                    ));
                }
                _ => None,
            },
            _ => None,
        };
        let Some(effect) = effect else {
            return Err(self.error(
                "E0402",
                format!(
                    "'{name}' expects a check effect (ERROR, ERROR_CONTINUE, ERROR_BREAK_RUN, WARNING or IGNORE) second"
                ),
                span,
            ));
        };
        let root = match values.get(2) {
            None => None,
            Some(Value::Object(index)) if self.instance_is_unit(*index) => Some(*index),
            Some(_) => {
                return Err(self.error(
                    "E0402",
                    format!("'{name}' expects a unit instance as the root unit"),
                    span,
                ));
            }
        };
        self.check_rules.push(CheckRule {
            by_name,
            pattern: pattern.clone(),
            effect,
            root,
        });
        Ok(Value::Void)
    }

    fn instance_is_unit(&self, index: usize) -> bool {
        let type_name = &self.instances[index].type_name;
        self.types
            .iter()
            .any(|t| &t.name == type_name && t.kind == DeclarationKind::Unit)
    }

    /// The effect of a check failure: the last matching rule's, or the
    /// stage default (ERROR).
    fn check_effect(
        &self,
        check_name: Option<&str>,
        message: &str,
        me: Option<usize>,
    ) -> CheckEffect {
        let mut trees: BTreeMap<usize, bool> = BTreeMap::new();
        let mut effect = CheckEffect::Error;
        for rule in &self.check_rules {
            let matched = if rule.by_name {
                check_name == Some(rule.pattern.as_str())
            } else {
                check_message_matches(&rule.pattern, message)
            };
            if !matched {
                continue;
            }
            if let Some(root) = rule.root {
                let inside = *trees
                    .entry(root)
                    .or_insert_with(|| me.is_some_and(|me| self.field_tree(root).contains(&me)));
                if !inside {
                    continue;
                }
            }
            effect = rule.effect;
        }
        effect
    }

    /// Report one check failure under its effect. `message` is the
    /// formatted `dut_error` text (`None` for a check whose else body
    /// reported nothing); `label` prefixes the printed error line.
    fn report_check_failure(
        &mut self,
        check_name: Option<&str>,
        message: Option<&str>,
        label: &str,
        me: Option<usize>,
    ) {
        let effect = self.check_effect(check_name, message.unwrap_or(""), me);
        match effect {
            CheckEffect::Error | CheckEffect::ErrorContinue | CheckEffect::ErrorBreakRun => {
                self.dut_errors += 1;
                if let Some(text) = message {
                    self.output.push_str(&format!("{label}: {text}\n"));
                }
                if effect == CheckEffect::ErrorBreakRun {
                    self.stop_requested = true;
                }
            }
            CheckEffect::Warning => {
                self.dut_warnings += 1;
                if let Some(text) = message {
                    self.output.push_str(&format!("warning: {text}\n"));
                }
            }
            CheckEffect::Ignore => {}
        }
    }

    /// `raise_objection(TEST_DONE)` / `drop_objection(TEST_DONE)`.
    fn call_objection(
        &mut self,
        name: &str,
        values: &[Value],
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        match values {
            [
                Value::Enum {
                    type_name,
                    name: kind,
                },
            ] if type_name == OBJECTION_KIND && kind == "TEST_DONE" => {}
            [_] => {
                return Err(self.error(
                    "E0402",
                    format!("'{name}' supports only the TEST_DONE objection kind"),
                    span,
                ));
            }
            _ => {
                return Err(self.error(
                    "E0402",
                    format!(
                        "'{name}' expects 1 argument (the objection kind), got {}",
                        values.len()
                    ),
                    span,
                ));
            }
        }
        if name == "raise_objection" {
            self.test_done_objections += 1;
            return Ok(Value::Void);
        }
        if self.test_done_objections == 0 {
            return Err(self.error(
                "E0402",
                "drop_objection(TEST_DONE) without an outstanding raised objection",
                span,
            ));
        }
        self.test_done_objections -= 1;
        if self.test_done_objections == 0 {
            self.objections_ended = true;
        }
        Ok(Value::Void)
    }

    // -----------------------------------------------------------------
    // The 32.2 instance iterator (T11.2) — the one reflection surface
    // implemented for real. `start(root)` / `start_all()` compute the
    // full depth-first walk over the instance field tree once; `next()`
    // moves along it and the `get_current_*` queries read the recorded
    // walk. Lists flatten in index order (nested lists recurse), an
    // already-visited object is not revisited, and only struct
    // instances reached through instance fields are visited (no port
    // traversal — the with_ports hook is a stub). Catalogue:
    // docs/REFLECTION_2019.md. Documented approximations: the walk is
    // a start-time snapshot; the descent is capped at
    // INSTANCE_WALK_MAX_DEPTH like the phase-method field tree; the
    // current path counts from the iteration root (the root's depth is
    // 0) and its string spells the root by its e_path when the root is
    // in the field tree under sys (`sys` for the run's root unit), by
    // its type name otherwise.
    // -----------------------------------------------------------------

    /// The `instance_iterator` methods (32.2).
    fn call_instance_iterator_method(
        &mut self,
        handle: Rc<RefCell<InstanceIteratorState>>,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        match (name, values.as_slice()) {
            ("start", [Value::Object(root)]) => {
                let root = *root;
                let root_label = self.iterator_root_label(root);
                let visits = self.walk_instance_tree(root);
                *handle.borrow_mut() = InstanceIteratorState {
                    visits,
                    root_label,
                    started: true,
                    cursor: Some(0),
                };
                Ok(Value::Void)
            }
            ("start", _) => Err(self.error(
                "E0402",
                "'start' expects the root instance to iterate from",
                span,
            )),
            ("start_all", []) => {
                // `start_all()` roots the walk at the run's root unit —
                // the whole field tree under sys.
                let sys_index = self.sys_instance();
                let Some(root) = sys_index else {
                    return Err(self.error(
                        "E0402",
                        "'start_all' has no root sys instance to iterate from",
                        span,
                    ));
                };
                let visits = self.walk_instance_tree(root);
                *handle.borrow_mut() = InstanceIteratorState {
                    visits,
                    root_label: "sys".to_owned(),
                    started: true,
                    cursor: Some(0),
                };
                Ok(Value::Void)
            }
            ("start_all", _) => Err(self.error(
                "E0402",
                format!("'start_all' expects no arguments, got {}", values.len()),
                span,
            )),
            ("finish", []) => {
                // `finish()` ends the iteration: the cursor is dropped,
                // the current-instance queries report from here on.
                let mut state = handle.borrow_mut();
                state.started = false;
                state.cursor = None;
                Ok(Value::Void)
            }
            ("finish", _) => Err(self.error(
                "E0402",
                format!("'finish' expects no arguments, got {}", values.len()),
                span,
            )),
            ("next", []) => {
                // Advance one visit; TRUE while the iterator points at
                // an instance afterwards. The root visited by `start()`
                // is current without a `next()` — the first `next()`
                // moves past it.
                let mut state = handle.borrow_mut();
                if !state.started {
                    return Err(self.error(
                        "E0402",
                        "the instance iterator has not been started — call start(root) or start_all() first (clause 32.2)",
                        span,
                    ));
                }
                let Some(cursor) = state.cursor.as_mut() else {
                    return Ok(Value::Bool(false));
                };
                *cursor += 1;
                if *cursor < state.visits.len() {
                    Ok(Value::Bool(true))
                } else {
                    state.cursor = None;
                    Ok(Value::Bool(false))
                }
            }
            ("next", _) => Err(self.error(
                "E0402",
                format!("'next' expects no arguments, got {}", values.len()),
                span,
            )),
            ("get_current_instance", []) => {
                let item = self.iterator_current_item(&handle, span)?;
                Ok(Value::Object(item.instance))
            }
            ("get_current_depth", []) => {
                let path = self.iterator_current_path(&handle, span)?;
                // The depth is the field-step count from the iteration
                // root: the root itself is depth 0, a list item shares
                // its field's depth.
                Ok(Value::Int((path.len() as i128).saturating_sub(1)))
            }
            ("get_current_path", []) => {
                let path = self.iterator_current_path(&handle, span)?;
                let items = path
                    .iter()
                    .map(|item| Value::InstancePathItem(Rc::new(item.clone())))
                    .collect();
                Ok(Value::List(ListValue {
                    items: Rc::new(RefCell::new(items)),
                    element: Some("instance_path_item".to_owned()),
                }))
            }
            ("get_current_path_item", []) => {
                let path = self.iterator_current_path(&handle, span)?;
                let item = path.last().expect("a current path is never empty");
                Ok(Value::InstancePathItem(Rc::new(item.clone())))
            }
            ("get_path_item_by_index", [Value::Int(index)]) => {
                let path = self.iterator_current_path(&handle, span)?;
                if *index < 0 || *index >= path.len() as i128 {
                    return Err(self.error(
                        "E0404",
                        format!(
                            "path item index {index} out of range (path length {})",
                            path.len()
                        ),
                        span,
                    ));
                }
                let item = &path[*index as usize];
                Ok(Value::InstancePathItem(Rc::new(item.clone())))
            }
            ("get_path_item_by_index", _) => Err(self.error(
                "E0402",
                "'get_path_item_by_index' expects the 0-based item index",
                span,
            )),
            ("get_current_path_string", []) => {
                let path = self.iterator_current_path(&handle, span)?;
                let state = handle.borrow();
                Ok(Value::Str(render_iterator_path(&path, &state.root_label)))
            }
            ("get_current_path_string", _) => Err(self.error(
                "E0402",
                format!(
                    "'get_current_path_string' expects no arguments, got {}",
                    values.len()
                ),
                span,
            )),
            // The 32.2 user-extension hooks: skip_field takes an
            // rf_struct_member (no reflection model), skip_instance and
            // with_ports are methods a user extends the iterator type
            // with — extending a built-in type is not supported in this
            // stage. Recognised, E0419.
            ("skip_field" | "skip_instance" | "with_ports", _) => Err(self.error(
                "E0419",
                format!("'{name}()' is recognised (clause 32.2) but not implemented in this stage"),
                span,
            )),
            _ => Err(self.error(
                "E0405",
                format!("method '{name}' is not supported on instance_iterator"),
                span,
            )),
        }
    }

    /// The run's root `sys` instance index, if the run has one.
    fn sys_instance(&self) -> Option<usize> {
        self.instances
            .iter()
            .position(|instance| instance.type_name == "sys")
    }

    /// The spelling the iterator's path strings use for the iteration
    /// root: its e_path when the root is in the field tree under sys
    /// (`sys` for the root unit itself), its type name otherwise (a
    /// struct created by `new` is outside the field tree).
    fn iterator_root_label(&self, root: usize) -> String {
        if self.sys_instance() == Some(root) {
            return "sys".to_owned();
        }
        if let Ok(Value::Str(path)) = self.instance_e_path(root, (origin(), origin())) {
            return path;
        }
        self.instances[root].type_name.clone()
    }

    /// The full depth-first visit order over `root`'s instance field
    /// tree: pre-order (an instance before its descendants), instance
    /// fields in declaration order, list items flattened in index
    /// order (nested lists recurse), an already-visited object
    /// skipped. Each visit records its full path from the root.
    fn walk_instance_tree(&self, root: usize) -> Vec<Rc<Vec<InstancePathItem>>> {
        let mut visits = Vec::new();
        let mut visited = BTreeSet::new();
        let root_path = Rc::new(vec![InstancePathItem {
            instance: root,
            field: None,
            list_indices: Vec::new(),
        }]);
        self.collect_instance_walk(root, root_path, &mut visits, &mut visited, 0);
        visits
    }

    fn collect_instance_walk(
        &self,
        index: usize,
        path: Rc<Vec<InstancePathItem>>,
        visits: &mut Vec<Rc<Vec<InstancePathItem>>>,
        visited: &mut BTreeSet<usize>,
        depth: u32,
    ) {
        if depth > INSTANCE_WALK_MAX_DEPTH || !visited.insert(index) {
            return;
        }
        visits.push(path.clone());
        // Snapshot the field values: the walk never holds a borrow (a
        // list's shared storage may be aliased elsewhere).
        for (field_name, value) in self.active_instance_fields(index) {
            self.walk_field_value(&path, &field_name, &value, visits, visited, depth);
        }
    }

    /// Descend one field value of the walk: an instance field's object
    /// is one child step; a list contributes one child step per
    /// contained object, in index order (nested lists recurse, the
    /// index chain extending: `grid[0][2]`).
    fn walk_field_value(
        &self,
        path: &Rc<Vec<InstancePathItem>>,
        field_name: &str,
        value: &Value,
        visits: &mut Vec<Rc<Vec<InstancePathItem>>>,
        visited: &mut BTreeSet<usize>,
        depth: u32,
    ) {
        match value {
            Value::Object(child) => {
                let mut child_path = (**path).clone();
                child_path.push(InstancePathItem {
                    instance: *child,
                    field: Some(field_name.to_owned()),
                    list_indices: Vec::new(),
                });
                self.collect_instance_walk(*child, Rc::new(child_path), visits, visited, depth + 1);
            }
            Value::List(list) => {
                let items = list.items.borrow().clone();
                self.walk_list_items(path, field_name, &items, Vec::new(), visits, visited, depth);
            }
            _ => {}
        }
    }

    /// The list arm of [`walk_field_value`]: `chain` carries the index
    /// chain of the enclosing list items (empty for the field's own
    /// list). The chain is length-capped — a list stored inside itself
    /// cannot recurse forever.
    #[allow(clippy::too_many_arguments)]
    fn walk_list_items(
        &self,
        path: &Rc<Vec<InstancePathItem>>,
        field_name: &str,
        items: &[Value],
        chain: Vec<usize>,
        visits: &mut Vec<Rc<Vec<InstancePathItem>>>,
        visited: &mut BTreeSet<usize>,
        depth: u32,
    ) {
        for (position, item) in items.iter().enumerate() {
            let mut child_chain = chain.clone();
            child_chain.push(position);
            match item {
                Value::Object(child) => {
                    let mut child_path = (**path).clone();
                    child_path.push(InstancePathItem {
                        instance: *child,
                        field: Some(field_name.to_owned()),
                        list_indices: child_chain,
                    });
                    self.collect_instance_walk(
                        *child,
                        Rc::new(child_path),
                        visits,
                        visited,
                        depth + 1,
                    );
                }
                Value::List(nested) => {
                    if child_chain.len() >= INSTANCE_WALK_MAX_INDICES {
                        continue;
                    }
                    let nested_items = nested.items.borrow().clone();
                    self.walk_list_items(
                        path,
                        field_name,
                        &nested_items,
                        child_chain,
                        visits,
                        visited,
                        depth,
                    );
                }
                _ => {}
            }
        }
    }

    /// The current visit's path; the diagnostic names the iterator's
    /// state (not started / iteration over) when there is none.
    fn iterator_current_path(
        &self,
        handle: &Rc<RefCell<InstanceIteratorState>>,
        span: crate::ast::Span,
    ) -> Result<Vec<InstancePathItem>, ExecError> {
        let state = handle.borrow();
        if !state.started {
            return Err(self.error(
                "E0402",
                "the instance iterator has not been started — call start(root) or start_all() first (clause 32.2)",
                span,
            ));
        }
        let Some(cursor) = state.cursor else {
            return Err(self.error(
                "E0402",
                "the instance iterator's walk is over — no current instance remains",
                span,
            ));
        };
        Ok(state.visits[cursor].as_ref().clone())
    }

    /// Like [`iterator_current_path`], as the current path's last item.
    fn iterator_current_item(
        &self,
        handle: &Rc<RefCell<InstanceIteratorState>>,
        span: crate::ast::Span,
    ) -> Result<InstancePathItem, ExecError> {
        Ok(self
            .iterator_current_path(handle, span)?
            .pop()
            .expect("a recorded visit's path is never empty"))
    }

    /// The `instance_path_item` methods (32.2): the descriptors of one
    /// step of an iterator path. The items are handed out by the
    /// iterator; constructing one directly is the E0419 stub.
    fn call_instance_path_item_method(
        &self,
        item: Rc<InstancePathItem>,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        match (name, values.as_slice()) {
            ("get_instance", []) => Ok(Value::Object(item.instance)),
            ("get_instance", _) => Err(self.error(
                "E0402",
                format!("'get_instance' expects no arguments, got {}", values.len()),
                span,
            )),
            ("get_field", []) => match &item.field {
                // The root step has no field: NULL.
                Some(field) => Ok(Value::Str(field.clone())),
                None => Ok(Value::Void),
            },
            ("get_field", _) => Err(self.error(
                "E0402",
                format!("'get_field' expects no arguments, got {}", values.len()),
                span,
            )),
            ("get_list_index", []) => match item.list_indices.last() {
                Some(index) => Ok(Value::Int(*index as i128)),
                // Not a list step: NULL.
                None => Ok(Value::Void),
            },
            ("get_list_index", _) => Err(self.error(
                "E0402",
                format!(
                    "'get_list_index' expects no arguments, got {}",
                    values.len()
                ),
                span,
            )),
            ("get_list_indices", []) => {
                let indices = item
                    .list_indices
                    .iter()
                    .map(|index| Value::Int(*index as i128))
                    .collect();
                Ok(Value::List(ListValue {
                    items: Rc::new(RefCell::new(indices)),
                    element: Some("int".to_owned()),
                }))
            }
            ("get_list_indices", _) => Err(self.error(
                "E0402",
                format!(
                    "'get_list_indices' expects no arguments, got {}",
                    values.len()
                ),
                span,
            )),
            _ => Err(self.error(
                "E0405",
                format!("method '{name}' is not supported on instance_path_item"),
                span,
            )),
        }
    }

    // -----------------------------------------------------------------
    // The clause 33 resource-sharing structs: `semaphore`,
    // `rdv_semaphore` and `locker`. The blocking calls are TCM calls —
    // a successful one yields to the scheduler like any TCM (31.2.5's
    // non-preemptive model interrupts at TCM calls), a blocked one
    // parks the coroutine on the object's FIFO waiter queue until the
    // wake pass services it. `try_up()`/`try_down()` and the value
    // queries never block and never switch.
    // -----------------------------------------------------------------

    /// A statement-position clause 33 blocking call returns the turn's
    /// flow; any other spelling evaluates through the expression
    /// evaluator (`None` here).
    fn sync_statement_call(
        &mut self,
        expr: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Option<Flow>, ExecError> {
        let Expr::Call { callee, args, span } = expr else {
            return Ok(None);
        };
        if !args.is_empty() {
            return Ok(None);
        }
        let Expr::MemberAccess { object, name, .. } = callee.as_ref() else {
            return Ok(None);
        };
        if !matches!(name.as_str(), "up" | "down" | "lock" | "release") {
            return Ok(None);
        }
        let Value::Sync(sync) = self.eval(object, frame, me)? else {
            // Not a sync receiver: the generic call path produces its
            // own (correct) error or method resolution.
            return Ok(None);
        };
        let kind = sync.borrow().kind;
        let blocking = match (kind, name.as_str()) {
            (SyncKind::Locker, "lock" | "release") => true,
            (SyncKind::Semaphore | SyncKind::RdvSemaphore, "up" | "down") => true,
            // A blocking-spelled call on the wrong surface ("up" on a
            // locker, "release" on a semaphore) is the generic path's
            // no-such-method error.
            _ => false,
        };
        if !blocking {
            return Ok(None);
        }
        let outcome = match name.as_str() {
            "up" => self.sync_transfer(sync, SyncWaiter::Up, *span, frame, true)?,
            "down" => self.sync_transfer(sync, SyncWaiter::Down, *span, frame, true)?,
            "lock" => self.sync_lock_acquire(sync, *span, frame, true)?,
            _ => self.sync_lock_release(sync, *span, frame, true)?,
        };
        Ok(Some(match outcome {
            SyncOutcome::Done(_) => Flow::Normal,
            SyncOutcome::Yield => Flow::Suspend,
        }))
    }

    /// One clause 33 method call reached through the expression
    /// evaluator: the non-blocking surface plus the blocking calls run
    /// inline (an expression is an atomic fragment — a call that would
    /// block reports E0421 instead of suspending mid-expression).
    fn call_sync_method(
        &mut self,
        sync: Rc<RefCell<SyncState>>,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
        frame: &Frame,
    ) -> Result<Value, ExecError> {
        let kind = sync.borrow().kind;
        // Locker surface.
        if kind == SyncKind::Locker {
            match (name, values.as_slice()) {
                ("lock", []) => {
                    return self
                        .sync_lock_acquire(sync, span, frame, false)
                        .map(SyncOutcome::value);
                }
                ("lock", _) => {
                    return Err(self.error("E0402", "'lock()' expects no arguments", span));
                }
                ("release", []) => {
                    return self
                        .sync_lock_release(sync, span, frame, false)
                        .map(SyncOutcome::value);
                }
                ("release", _) => {
                    return Err(self.error("E0402", "'release()' expects no arguments", span));
                }
                _ => {}
            }
        }
        // Semaphore surfaces.
        match (name, values.as_slice()) {
            ("up", []) => self
                .sync_transfer(sync, SyncWaiter::Up, span, frame, false)
                .map(SyncOutcome::value),
            ("up", _) => Err(self.error("E0402", "'up()' expects no arguments", span)),
            ("down", []) => self
                .sync_transfer(sync, SyncWaiter::Down, span, frame, false)
                .map(SyncOutcome::value),
            ("down", _) => Err(self.error("E0402", "'down()' expects no arguments", span)),
            ("try_up", []) => self.sync_try(sync, SyncWaiter::Up),
            ("try_up", _) => Err(self.error("E0402", "'try_up()' expects no arguments", span)),
            ("try_down", []) => self.sync_try(sync, SyncWaiter::Down),
            ("try_down", _) => Err(self.error("E0402", "'try_down()' expects no arguments", span)),
            ("set_value", [Value::Int(new_value)]) => self.sync_set_value(sync, *new_value, span),
            ("set_value", _) => Err(self.error("E0402", "'set_value()' expects the value", span)),
            ("get_value", []) => Ok(Value::Int(sync.borrow().available)),
            ("get_value", _) => {
                Err(self.error("E0402", "'get_value()' expects no arguments", span))
            }
            ("set_max_value", [Value::Int(new_max)]) => {
                self.sync_set_max_value(sync, *new_max, span)
            }
            ("set_max_value", _) => {
                Err(self.error("E0402", "'set_max_value()' expects the maximum", span))
            }
            ("get_max_value", []) => Ok(Value::Int(sync.borrow().max_value)),
            ("get_max_value", _) => {
                Err(self.error("E0402", "'get_max_value()' expects no arguments", span))
            }
            _ => Err(self.error(
                "E0405",
                format!("'{}' has no method '{name}'", kind.name()),
                span,
            )),
        }
    }

    /// One `up()`/`down()` call: the transfer, or the park. On an
    /// `rdv_semaphore` both directions block until they coincide.
    /// `statement_position` marks the statement-level call, which may
    /// yield or park; an expression-position call runs inline.
    #[allow(clippy::too_many_arguments)]
    fn sync_transfer(
        &mut self,
        sync: Rc<RefCell<SyncState>>,
        direction: SyncWaiter,
        span: crate::ast::Span,
        frame: &Frame,
        statement_position: bool,
    ) -> Result<SyncOutcome, ExecError> {
        sync.borrow_mut().transfer_attempted = true;
        let kind = sync.borrow().kind;
        if kind == SyncKind::RdvSemaphore {
            return self.sync_rdv_transfer(sync, direction, span, frame, statement_position);
        }
        let satisfiable = {
            let state = sync.borrow();
            // FIFO: a request queues behind any pending request of the
            // same direction — blocked calls are serviced in request
            // order (31.2.1), and a fresh call does not steal ahead.
            let same_direction_pending =
                state.waiters.iter().any(|(_, waiter)| *waiter == direction);
            match direction {
                SyncWaiter::Up => !same_direction_pending && state.available < state.max_value,
                SyncWaiter::Down => !same_direction_pending && state.available > 0,
                SyncWaiter::Lock => false,
            }
        };
        if satisfiable {
            match direction {
                SyncWaiter::Up => sync.borrow_mut().available += 1,
                SyncWaiter::Down => sync.borrow_mut().available -= 1,
                SyncWaiter::Lock => {}
            }
            return self.yield_turn(span, frame, statement_position);
        }
        self.sync_block(sync, direction, span, frame, statement_position)
    }

    /// The `rdv_semaphore` transfer (31.2.1): `up()` and `down()` block
    /// until they coincide, and the paired `up()` thread always runs
    /// first, followed immediately by the `down()` thread. When a call
    /// of the other direction is already parked, the pairing wakes that
    /// parked half; the `up()` half runs this scheduling round and the
    /// `down()` half the next — the documented deterministic reading of
    /// the pairing order.
    fn sync_rdv_transfer(
        &mut self,
        sync: Rc<RefCell<SyncState>>,
        direction: SyncWaiter,
        span: crate::ast::Span,
        frame: &Frame,
        statement_position: bool,
    ) -> Result<SyncOutcome, ExecError> {
        let partner = if direction == SyncWaiter::Up {
            SyncWaiter::Down
        } else {
            SyncWaiter::Up
        };
        let paired_serial = {
            let mut state = sync.borrow_mut();
            state
                .waiters
                .iter()
                .position(|(_, waiter)| *waiter == partner)
                .and_then(|position| state.waiters.remove(position))
                .map(|(serial, _)| serial)
        };
        if let Some(serial) = paired_serial {
            // Wake the parked half. The pairing keeps the up() half
            // ahead: the parked up() runs this round, the parked down()
            // the next.
            for co in self.coroutines.iter_mut() {
                if let Some((other_sync, other_serial)) = &co.wake_sync
                    && Rc::ptr_eq(other_sync, &sync)
                    && *other_serial == serial
                {
                    co.wake_sync = None;
                    co.eligible_at_cycle = if partner == SyncWaiter::Up {
                        self.cycle
                    } else {
                        self.cycle + 1
                    };
                    co.suspended_temporal = false;
                    break;
                }
            }
            if direction == SyncWaiter::Up {
                return self.yield_turn(span, frame, statement_position);
            }
            // The down() half follows one round later.
            if !(statement_position && self.suspend_eligible()) {
                return Err(self.blocking_call_error(span));
            }
            self.suspend_here(frame, span, true, self.cycle + 1, false, None)?;
            Ok(SyncOutcome::Yield)
        } else {
            self.sync_block(sync, direction, span, frame, statement_position)
        }
    }

    /// A `try_up()`/`try_down()`: never blocks, never switches (31.2.2).
    /// The FIFO rule holds — a try fails while a pending call of its own
    /// direction waits.
    fn sync_try(
        &mut self,
        sync: Rc<RefCell<SyncState>>,
        direction: SyncWaiter,
    ) -> Result<Value, ExecError> {
        sync.borrow_mut().transfer_attempted = true;
        let kind = sync.borrow().kind;
        let mut state = sync.borrow_mut();
        let same_direction_pending = state.waiters.iter().any(|(_, waiter)| *waiter == direction);
        let changed = match kind {
            SyncKind::RdvSemaphore => false,
            SyncKind::Semaphore => match direction {
                SyncWaiter::Up => !same_direction_pending && state.available < state.max_value,
                SyncWaiter::Down => !same_direction_pending && state.available > 0,
                SyncWaiter::Lock => false,
            },
            SyncKind::Locker => false,
        };
        if changed {
            match direction {
                SyncWaiter::Up => state.available += 1,
                SyncWaiter::Down => state.available -= 1,
                SyncWaiter::Lock => {}
            }
        }
        Ok(Value::Bool(changed))
    }

    /// `locker.lock()`: acquire when free; otherwise park (31.2.5, FIFO
    /// order of grant).
    fn sync_lock_acquire(
        &mut self,
        sync: Rc<RefCell<SyncState>>,
        span: crate::ast::Span,
        frame: &Frame,
        statement_position: bool,
    ) -> Result<SyncOutcome, ExecError> {
        if sync.borrow().holder.is_none() {
            let holder = self.current_coroutine_id;
            sync.borrow_mut().holder = holder;
            return self.yield_turn(span, frame, statement_position);
        }
        self.sync_block(sync, SyncWaiter::Lock, span, frame, statement_position)
    }

    /// `locker.release()` (31.2.5): `lock()` and `release()` are issued
    /// by the same entity — releasing from another coroutine, or a
    /// locker nothing holds, is E0423.
    fn sync_lock_release(
        &mut self,
        sync: Rc<RefCell<SyncState>>,
        span: crate::ast::Span,
        frame: &Frame,
        statement_position: bool,
    ) -> Result<SyncOutcome, ExecError> {
        let holder = self.current_coroutine_id;
        if holder.is_some() && sync.borrow().holder == holder {
            sync.borrow_mut().holder = None;
            self.yield_turn(span, frame, statement_position)
        } else {
            Err(self.error(
                "E0423",
                "'release()' on a locker not held by the calling entity",
                span,
            ))
        }
    }

    /// Park the coroutine on the object's waiter queue: the wake pass
    /// services it when the condition holds. A call that would block
    /// outside a statement-position suspendable context is E0421.
    fn sync_block(
        &mut self,
        sync: Rc<RefCell<SyncState>>,
        direction: SyncWaiter,
        span: crate::ast::Span,
        frame: &Frame,
        statement_position: bool,
    ) -> Result<SyncOutcome, ExecError> {
        if !(statement_position && self.suspend_eligible()) {
            return Err(self.blocking_call_error(span));
        }
        let serial = {
            let mut state = sync.borrow_mut();
            let serial = state.next_serial;
            state.next_serial += 1;
            state.waiters.push_back((serial, direction));
            serial
        };
        self.pending_wake_sync = Some((sync, serial));
        self.suspend_here(frame, span, true, self.cycle + 1, false, None)?;
        Ok(SyncOutcome::Yield)
    }

    /// The scheduler-side wake pass, run before every turn pick: service
    /// the oldest waiter whose condition holds, until a full sweep makes
    /// no progress. The queue front is the oldest request; the sweep
    /// walks the parked coroutines in request order, so blocked calls
    /// run in their blocked order (the FIFO reading of 31.2.1).
    fn service_sync_waiters(&mut self) {
        loop {
            let mut progressed = false;
            let mut waiters: Vec<(u64, usize, Rc<RefCell<SyncState>>)> = Vec::new();
            for (position, co) in self.coroutines.iter().enumerate() {
                if let Some((sync, serial)) = &co.wake_sync {
                    waiters.push((*serial, position, Rc::clone(sync)));
                }
            }
            waiters.sort_by_key(|(serial, _, _)| *serial);
            for (_, position, sync) in waiters {
                let Some(serial) = self.coroutines[position]
                    .wake_sync
                    .as_ref()
                    .map(|(_, serial)| *serial)
                else {
                    continue;
                };
                let kind = sync.borrow().kind;
                let Some((front_serial, front_waiter)) = sync.borrow().waiters.front().copied()
                else {
                    continue;
                };
                // FIFO: only the queue front is serviced this round.
                if front_serial != serial {
                    continue;
                }
                match kind {
                    SyncKind::Semaphore => {
                        let mut state = sync.borrow_mut();
                        let serviceable = (front_waiter == SyncWaiter::Up
                            && state.available < state.max_value)
                            || (front_waiter == SyncWaiter::Down && state.available > 0);
                        if serviceable {
                            match front_waiter {
                                SyncWaiter::Up => state.available += 1,
                                _ => state.available -= 1,
                            }
                            state.waiters.pop_front();
                            drop(state);
                            self.wake_sync_waiter(&sync, serial, self.cycle);
                            progressed = true;
                        }
                    }
                    SyncKind::Locker => {
                        let mut state = sync.borrow_mut();
                        if state.holder.is_none() {
                            state.holder = Some(self.coroutines[position].id);
                            state.waiters.pop_front();
                            drop(state);
                            self.wake_sync_waiter(&sync, serial, self.cycle);
                            progressed = true;
                        }
                    }
                    // The rendezvous: pair the front with the oldest
                    // opposite-direction waiter. The pairing keeps the
                    // up() half ahead: it runs this round, the down()
                    // half the next (see `sync_rdv_transfer`).
                    SyncKind::RdvSemaphore => {
                        let partner = if front_waiter == SyncWaiter::Up {
                            SyncWaiter::Down
                        } else {
                            SyncWaiter::Up
                        };
                        let partner_position = {
                            let state = sync.borrow();
                            state
                                .waiters
                                .iter()
                                .enumerate()
                                .skip(1)
                                .find(|(_, (_, waiter))| *waiter == partner)
                                .map(|(queue_position, _)| queue_position)
                        };
                        let Some(queue_position) = partner_position else {
                            continue;
                        };
                        let partner_serial = sync
                            .borrow_mut()
                            .waiters
                            .remove(queue_position)
                            .map(|(serial, _)| serial);
                        let Some(partner_serial) = partner_serial else {
                            continue;
                        };
                        sync.borrow_mut().waiters.pop_front();
                        // The up() half of the pairing runs this round,
                        // the down() half the next.
                        let (front_eligible, partner_eligible) = if front_waiter == SyncWaiter::Up {
                            (self.cycle, self.cycle + 1)
                        } else {
                            (self.cycle + 1, self.cycle)
                        };
                        self.wake_sync_waiter(&sync, serial, front_eligible);
                        self.wake_sync_waiter(&sync, partner_serial, partner_eligible);
                        progressed = true;
                    }
                }
            }
            if !progressed {
                break;
            }
        }
    }

    /// Wake one parked waiter of `sync` at the given eligibility.
    fn wake_sync_waiter(
        &mut self,
        sync: &Rc<RefCell<SyncState>>,
        serial: u64,
        eligible_at_cycle: u64,
    ) {
        for co in self.coroutines.iter_mut() {
            if let Some((other_sync, other_serial)) = &co.wake_sync
                && Rc::ptr_eq(other_sync, sync)
                && *other_serial == serial
            {
                co.wake_sync = None;
                co.eligible_at_cycle = eligible_at_cycle;
                co.suspended_temporal = false;
                break;
            }
        }
    }

    /// The scheduler-side yield of a successful blocking call: the turn
    /// ends at the call (31.2.5's non-preemptive model interrupts at
    /// TCM calls); the coroutine rejoins the round-robin this cycle,
    /// resuming after the statement. An expression-position (inline,
    /// atomic) call runs without the switch.
    fn yield_turn(
        &mut self,
        span: crate::ast::Span,
        frame: &Frame,
        statement_position: bool,
    ) -> Result<SyncOutcome, ExecError> {
        if statement_position && self.suspend_eligible() {
            self.suspend_here(frame, span, true, self.cycle, false, None)?;
            return Ok(SyncOutcome::Yield);
        }
        Ok(SyncOutcome::Done(Value::Void))
    }

    /// 31.2.3: `set_value()` — non-negative, within the maximum, and
    /// forbidden once `up()`/`down()` was called; an `rdv_semaphore`
    /// stays at 0.
    fn sync_set_value(
        &mut self,
        sync: Rc<RefCell<SyncState>>,
        new_value: i128,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let (kind, transfer_attempted, max_value) = {
            let state = sync.borrow();
            (state.kind, state.transfer_attempted, state.max_value)
        };
        if transfer_attempted {
            return Err(self.error(
                "E0422",
                "'set_value()' cannot be called after 'up()' or 'down()' was called (31.2.3)",
                span,
            ));
        }
        let valid = match kind {
            SyncKind::RdvSemaphore => new_value == 0,
            _ => new_value >= 0 && new_value <= max_value,
        };
        if !valid {
            return Err(self.error(
                "E0422",
                format!("'set_value({new_value})' is outside the semaphore's value range (31.2.3)"),
                span,
            ));
        }
        sync.borrow_mut().available = new_value;
        Ok(Value::Void)
    }

    /// 31.2.4: `set_max_value()` — positive, not smaller than the
    /// current value, forbidden once `up()`/`down()` was called; an
    /// `rdv_semaphore`'s maximum stays 0.
    fn sync_set_max_value(
        &mut self,
        sync: Rc<RefCell<SyncState>>,
        new_max: i128,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let (kind, transfer_attempted, available) = {
            let state = sync.borrow();
            (state.kind, state.transfer_attempted, state.available)
        };
        if transfer_attempted {
            return Err(self.error(
                "E0422",
                "'set_max_value()' cannot be called after 'up()' or 'down()' was called (31.2.4)",
                span,
            ));
        }
        let valid = match kind {
            SyncKind::RdvSemaphore => new_max == 0,
            _ => new_max > 0 && new_max >= available,
        };
        if !valid {
            return Err(self.error(
                "E0422",
                format!(
                    "'set_max_value({new_max})' is outside the semaphore's maximum range (31.2.4)"
                ),
                span,
            ));
        }
        sync.borrow_mut().max_value = new_max;
        Ok(Value::Void)
    }

    // The 32.3 procedural table API (T9.3): the `table_manager`
    // singleton, the methods on a `table` value and on a `table_row`
    // value. Rows are numbered from 0, columns from 1 (column 0 is the
    // row index). A table read from a file is cached per run and
    // read-only — modifying it is the copy-first runtime error.
    // -----------------------------------------------------------------

    /// The `table_manager` singleton methods (32.3).
    fn call_table_manager_method(
        &mut self,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        match (name, values.as_slice()) {
            ("create_table", [Value::List(list)]) => {
                let items = list.items.borrow().clone();
                let columns: Vec<String> =
                    items.iter().map(|item| self.format_value(item)).collect();
                let header = Rc::new(RefCell::new(crate::tables::TableRowValue {
                    cells: columns.clone(),
                    ..Default::default()
                }));
                Ok(Value::Table(Rc::new(RefCell::new(
                    crate::tables::TableValue {
                        columns,
                        header: Some(header),
                        ..Default::default()
                    },
                ))))
            }
            ("create_table", _) => Err(self.error(
                "E0402",
                "'table_manager.create_table' expects the column-name list",
                span,
            )),
            ("create_table_without_column_names", [Value::Int(size)]) => {
                if *size < 0 {
                    return Err(self.error(
                        "E0404",
                        format!("table size {size} is negative"),
                        span,
                    ));
                }
                Ok(Value::Table(Rc::new(RefCell::new(
                    crate::tables::TableValue {
                        columns: vec![String::new(); *size as usize],
                        ..Default::default()
                    },
                ))))
            }
            ("create_table_without_column_names", _) => Err(self.error(
                "E0402",
                "'table_manager.create_table_without_column_names' expects the column count",
                span,
            )),
            ("create_empty_table", []) => Ok(Value::Table(Rc::new(RefCell::new(
                crate::tables::TableValue::default(),
            )))),
            ("create_empty_table", _) => Err(self.error(
                "E0402",
                "'table_manager.create_empty_table' expects no arguments",
                span,
            )),
            ("create_row", [Value::Int(size)]) => {
                if *size < 0 {
                    return Err(self.error("E0404", format!("row size {size} is negative"), span));
                }
                Ok(Value::TableRow {
                    table: None,
                    row: Rc::new(RefCell::new(crate::tables::TableRowValue {
                        cells: vec![String::new(); *size as usize],
                        ..Default::default()
                    })),
                })
            }
            ("create_row", _) => Err(self.error(
                "E0402",
                "'table_manager.create_row' expects the cell count",
                span,
            )),
            ("create_row_with_data", [Value::List(list)]) => {
                let items = list.items.borrow().clone();
                Ok(Value::TableRow {
                    table: None,
                    row: Rc::new(RefCell::new(crate::tables::TableRowValue {
                        cells: items.iter().map(|item| self.format_value(item)).collect(),
                        ..Default::default()
                    })),
                })
            }
            ("create_row_with_data", _) => Err(self.error(
                "E0402",
                "'table_manager.create_row_with_data' expects the data list",
                span,
            )),
            ("read_table_from_csv", [Value::Str(file), Value::Str(tag)])
            | ("read_table_from_csv", [Value::Str(file), Value::Str(tag), Value::Bool(_)]) => {
                let error_if_none = match values.last() {
                    Some(Value::Bool(flag)) => *flag,
                    _ => true,
                };
                self.read_table_from_csv_cached(file, tag, error_if_none, span)
            }
            ("read_table_from_csv", _) => Err(self.error(
                "E0402",
                "'table_manager.read_table_from_csv' expects (file-name, tag [, error_if_none])",
                span,
            )),
            ("read_all_tables_from_csv", [Value::Str(file)]) => {
                let key = crate::tables::with_csv_extension(file);
                let tables = crate::tables::read_csv_tables(&key).map_err(|err| {
                    self.error("E0401", format!("read_all_tables_from_csv: {err}"), span)
                })?;
                let items: Vec<Value> = tables
                    .into_iter()
                    .map(|entry| Value::Table(Rc::new(RefCell::new(entry.table))))
                    .collect();
                Ok(Value::List(ListValue {
                    items: Rc::new(RefCell::new(items)),
                    element: Some("table".to_owned()),
                }))
            }
            ("read_all_tables_from_csv", _) => Err(self.error(
                "E0402",
                "'table_manager.read_all_tables_from_csv' expects the file name",
                span,
            )),
            // The excel readers are the honest 32.3 stubs: no Excel
            // reader exists in this stage.
            ("read_table_from_excel", _) | ("read_all_tables_from_excel", _) => Err(self.error(
                "E0419",
                format!("'{name}()' is recognised (clause 32.3) but not implemented in this stage"),
                span,
            )),
            ("is_empty_line", [Value::Str(line)]) | ("is_table_end", [Value::Str(line)]) => {
                Ok(Value::Bool(crate::tables::is_empty_line(line)))
            }
            ("is_empty_line", _) | ("is_table_end", _) => Err(self.error(
                "E0402",
                "'table_manager.{name}' expects the csv line string",
                span,
            )),
            ("skip_row", [Value::Str(line)]) => {
                // The tag-complement reading: the line's text after the
                // first comma (see the module-level design note).
                Ok(Value::Str(
                    line.split_once(',')
                        .map(|(_, rest)| rest.trim().to_owned())
                        .unwrap_or_default(),
                ))
            }
            ("skip_row", _) => Err(self.error(
                "E0402",
                "'table_manager.skip_row' expects the csv line string",
                span,
            )),
            ("get_table_tag_from_row", [Value::Str(line)]) => {
                Ok(Value::Str(crate::tables::table_tag_from_row(line)))
            }
            ("get_table_tag_from_row", _) => Err(self.error(
                "E0402",
                "'table_manager.get_table_tag_from_row' expects the csv line string",
                span,
            )),
            _ => Err(self.error(
                "E0405",
                format!("method 'table_manager.{name}' is not supported"),
                span,
            )),
        }
    }

    /// `table_manager.read_table_from_csv(file, tag [, error_if_none])`
    /// (32.3): the file-read table is cached per run and read-only —
    /// one shared value per (resolved path, tag). With
    /// `error_if_none` FALSE a missing table reads as NULL.
    fn read_table_from_csv_cached(
        &mut self,
        file: &str,
        tag: &str,
        error_if_none: bool,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let key = crate::tables::with_csv_extension(file);
        let cache_key = (key.clone(), tag.to_owned());
        if let Some(cached) = self.table_cache.get(&cache_key) {
            return Ok(Value::Table(cached.clone()));
        }
        let tables = crate::tables::read_csv_tables(&key)
            .map_err(|err| self.error("E0401", format!("read_table_from_csv: {err}"), span))?;
        let Some(entry) = tables.into_iter().find(|entry| entry.tag == tag) else {
            if error_if_none {
                return Err(self.error(
                    "E0401",
                    format!("read_table_from_csv: no table '{tag}' in '{key}'"),
                    span,
                ));
            }
            return Ok(Value::Void);
        };
        let handle = Rc::new(RefCell::new(entry.table));
        self.table_cache.insert(cache_key, handle.clone());
        Ok(Value::Table(handle))
    }

    /// The `table` value methods (32.3). Mutating methods report the
    /// copy-first error on a file-read (read-only) table.
    fn call_table_value_method(
        &mut self,
        table: Rc<RefCell<crate::tables::TableValue>>,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let read_only = table.borrow().read_only;
        let source = table
            .borrow()
            .file_name
            .clone()
            .unwrap_or_else(|| "the table".to_owned());
        let mutate = |name: &str| -> Result<(), ExecError> {
            if read_only {
                return Err(ExecError::new(
                    "E0402",
                    format!(
                        "'{name}' modifies a table read from '{source}', which is read-only; copy() it first (32.3)"
                    ),
                    span.0,
                    span.1,
                ));
            }
            Ok(())
        };
        match (name, values.as_slice()) {
            ("get_csv_file_name", []) => Ok(Value::Str(
                table.borrow().file_name.clone().unwrap_or_default(),
            )),
            ("get_excel_file_name", []) | ("get_excel_sheet_name", []) => {
                // No Excel source exists in this stage: the empty
                // answers (the csv readers never set one).
                Ok(Value::Str(String::new()))
            }
            ("get_columns_num", []) => Ok(Value::Int(table.borrow().columns.len() as i128)),
            ("get_column_name", [Value::Int(column)]) => {
                let index = column_index(table.borrow().columns.len(), *column, span)?;
                Ok(Value::Str(table.borrow().columns[index - 1].clone()))
            }
            ("set_column_name", [Value::Int(column), value]) => {
                mutate(name)?;
                let text = self.format_value(value);
                let mut borrowed = table.borrow_mut();
                let index = column_index(borrowed.columns.len(), *column, span)?;
                borrowed.columns[index - 1] = text.clone();
                if let Some(header) = &borrowed.header {
                    let mut row = header.borrow_mut();
                    while row.cells.len() < index {
                        row.cells.push(String::new());
                    }
                    row.cells[index - 1] = text;
                }
                drop(borrowed);
                Ok(Value::Void)
            }
            ("get_header_row", []) => match &table.borrow().header {
                Some(header) => Ok(Value::TableRow {
                    table: Some(table.clone()),
                    row: header.clone(),
                }),
                None => Ok(Value::Void),
            },
            ("replace_header_row", [Value::TableRow { row, .. }]) => {
                mutate(name)?;
                let cells = row.borrow().cells.clone();
                let mut borrowed = table.borrow_mut();
                borrowed.header = Some(row.clone());
                if !cells.is_empty() {
                    borrowed.columns = cells;
                }
                drop(borrowed);
                Ok(Value::Void)
            }
            ("get_rows_num", []) => Ok(Value::Int(table.borrow().rows.len() as i128)),
            ("get_row", [Value::Int(index)]) => {
                let rows_len = table.borrow().rows.len();
                if *index < 0 || *index >= rows_len as i128 {
                    return Err(self.error(
                        "E0404",
                        format!("table row index {index} out of range (size {rows_len})"),
                        span,
                    ));
                }
                let row = table.borrow().rows[*index as usize].clone();
                Ok(Value::TableRow {
                    table: Some(table.clone()),
                    row,
                })
            }
            ("get_column_index_by_name", [value]) => {
                let column = self.format_value(value);
                Ok(Value::Int(
                    table
                        .borrow()
                        .columns
                        .iter()
                        .position(|name| *name == column)
                        .map_or(0, |position| position as i128 + 1),
                ))
            }
            ("add_row", []) => {
                mutate(name)?;
                let width = table.borrow().columns.len();
                let row = Rc::new(RefCell::new(crate::tables::TableRowValue {
                    cells: vec![String::new(); width],
                    ..Default::default()
                }));
                table.borrow_mut().rows.push(row);
                Ok(Value::Void)
            }
            ("add_row", [Value::TableRow { row, .. }]) => {
                mutate(name)?;
                table.borrow_mut().rows.push(row.clone());
                Ok(Value::Void)
            }
            ("add_filled_row", [Value::List(list)]) => {
                mutate(name)?;
                let items = list.items.borrow().clone();
                let row = Rc::new(RefCell::new(crate::tables::TableRowValue {
                    cells: items.iter().map(|item| self.format_value(item)).collect(),
                    ..Default::default()
                }));
                table.borrow_mut().rows.push(row);
                Ok(Value::Void)
            }
            ("insert_row", [Value::Int(position)]) => {
                mutate(name)?;
                let width = table.borrow().columns.len();
                let row = Rc::new(RefCell::new(crate::tables::TableRowValue {
                    cells: vec![String::new(); width],
                    ..Default::default()
                }));
                insert_row_at(&mut table.borrow_mut(), *position, row, span)?;
                Ok(Value::Void)
            }
            ("insert_row", [Value::Int(position), Value::TableRow { row, .. }]) => {
                mutate(name)?;
                insert_row_at(&mut table.borrow_mut(), *position, row.clone(), span)?;
                Ok(Value::Void)
            }
            ("insert_filled_row", [Value::Int(position), Value::List(list)]) => {
                mutate(name)?;
                let items = list.items.borrow().clone();
                let row = Rc::new(RefCell::new(crate::tables::TableRowValue {
                    cells: items.iter().map(|item| self.format_value(item)).collect(),
                    ..Default::default()
                }));
                insert_row_at(&mut table.borrow_mut(), *position, row, span)?;
                Ok(Value::Void)
            }
            ("replace_row", [Value::Int(position), Value::TableRow { row, .. }]) => {
                mutate(name)?;
                let rows_len = table.borrow().rows.len();
                if *position < 0 || *position >= rows_len as i128 {
                    return Err(self.error(
                        "E0404",
                        format!("table row index {position} out of range (size {rows_len})"),
                        span,
                    ));
                }
                table.borrow_mut().rows[*position as usize] = row.clone();
                Ok(Value::Void)
            }
            ("delete_row", [Value::Int(position)]) => {
                mutate(name)?;
                let rows_len = table.borrow().rows.len();
                if *position < 0 || *position >= rows_len as i128 {
                    return Err(self.error(
                        "E0404",
                        format!("table row index {position} out of range (size {rows_len})"),
                        span,
                    ));
                }
                table.borrow_mut().rows.remove(*position as usize);
                Ok(Value::Void)
            }
            ("delete_column", [Value::Int(column)]) => {
                mutate(name)?;
                let index = column_index(table.borrow().columns.len(), *column, span)?;
                let mut borrowed = table.borrow_mut();
                borrowed.columns.remove(index - 1);
                for row in &borrowed.rows {
                    let mut row = row.borrow_mut();
                    if index - 1 < row.cells.len() {
                        row.cells.remove(index - 1);
                    }
                }
                if let Some(header) = &borrowed.header
                    && index - 1 < header.borrow().cells.len()
                {
                    header.borrow_mut().cells.remove(index - 1);
                }
                drop(borrowed);
                Ok(Value::Void)
            }
            ("copy", []) => Ok(Value::Table(Rc::new(RefCell::new(table.borrow().copied())))),
            ("copy_with_rows", [Value::List(list)]) => {
                // The copy restricted to the given rows (0-based row
                // indexes, or table_row handles selected by identity).
                let items = list.items.borrow().clone();
                let mut selection = Vec::with_capacity(items.len());
                for item in &items {
                    match item {
                        Value::Int(index) => {
                            if *index < 0 {
                                return Err(self.error(
                                    "E0404",
                                    format!("table row index {index} is negative"),
                                    span,
                                ));
                            }
                            selection.push(Some(*index));
                        }
                        Value::TableRow { row, .. } => {
                            selection
                                .push(table.borrow().row_index(row).map(|index| index as i128));
                        }
                        _ => {
                            return Err(self.error(
                                "E0402",
                                "'copy_with_rows' expects row indexes or table rows",
                                span,
                            ));
                        }
                    }
                }
                let borrowed = table.borrow();
                let mut copy = borrowed.copied();
                copy.rows.clear();
                for index in selection {
                    let Some(index) = index else {
                        return Err(self.error(
                            "E0404",
                            "copy_with_rows: one of the given rows is not in this table",
                            span,
                        ));
                    };
                    let rows_len = borrowed.rows.len();
                    if index >= rows_len as i128 {
                        return Err(self.error(
                            "E0404",
                            format!("table row index {index} out of range (size {rows_len})"),
                            span,
                        ));
                    }
                    let row = Rc::new(RefCell::new(borrowed.rows[index as usize].borrow().clone()));
                    copy.rows.push(row);
                }
                drop(borrowed);
                Ok(Value::Table(Rc::new(RefCell::new(copy))))
            }
            _ => Err(self.error(
                "E0405",
                format!("method 'table.{name}' is not supported"),
                span,
            )),
        }
    }

    /// The `table_row` value methods (32.3). A row obtained from a
    /// read-only table reports the copy-first error on `set_data`; a
    /// standalone row (`create_row`/`create_row_with_data`) is writable.
    fn call_table_row_value_method(
        &mut self,
        table: Option<Rc<RefCell<crate::tables::TableValue>>>,
        row: Rc<RefCell<crate::tables::TableRowValue>>,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let read_only = table.as_ref().is_some_and(|t| t.borrow().read_only);
        let source = table
            .as_ref()
            .and_then(|t| t.borrow().file_name.clone())
            .unwrap_or_else(|| "the table".to_owned());
        match (name, values.as_slice()) {
            ("get_size", []) => Ok(Value::Int(row.borrow().cells.len() as i128)),
            ("get_data", [Value::Int(column)]) => {
                if *column == 0 {
                    // Column 0 is the row index (32.3): read through the
                    // owning table by row identity.
                    let Some(t) = &table else {
                        return Err(self.error(
                            "E0402",
                            "the row index (column 0) is only defined for a row of a table",
                            span,
                        ));
                    };
                    let index = t.borrow().row_index(&row);
                    return Ok(Value::Str(
                        index.map(|index| index.to_string()).unwrap_or_default(),
                    ));
                }
                let index = column_index(row.borrow().cells.len(), *column, span)?;
                Ok(Value::Str(row.borrow().cells[index - 1].clone()))
            }
            ("set_data", [Value::Int(column), value]) => {
                if read_only {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "'set_data' modifies a row of the table read from '{source}', which is read-only; copy() the table first (32.3)"
                        ),
                        span,
                    ));
                }
                if *column == 0 {
                    return Err(self.error(
                        "E0402",
                        "the row index (column 0) is not writable",
                        span,
                    ));
                }
                let text = self.format_value(value);
                let mut borrowed = row.borrow_mut();
                let index = column_index(borrowed.cells.len(), *column, span)?;
                while borrowed.cells.len() < index {
                    borrowed.cells.push(String::new());
                }
                borrowed.cells[index - 1] = text;
                drop(borrowed);
                Ok(Value::Void)
            }
            ("get_csv_line_num", []) => Ok(Value::Int(row.borrow().line.unwrap_or(0) as i128)),
            ("get_csv_file_name", []) => Ok(Value::Str(
                row.borrow().file_name.clone().unwrap_or_default(),
            )),
            ("get_excel_file_name", []) | ("get_excel_sheet_name", []) => {
                // No Excel source exists in this stage: the empty answers.
                Ok(Value::Str(String::new()))
            }
            ("copy_source_info_from", [Value::TableRow { row: other, .. }]) => {
                let other = other.borrow().clone();
                row.borrow_mut().copy_source_info_from(&other);
                Ok(Value::Void)
            }
            ("copy", []) => Ok(Value::TableRow {
                table: None,
                row: Rc::new(RefCell::new(row.borrow().clone())),
            }),
            _ => Err(self.error(
                "E0405",
                format!("method 'table_row.{name}' is not supported"),
                span,
            )),
        }
    }

    /// `deep_copy(<exp>)` (29.2.2): scalars, strings, enumerals and
    /// sets are values — returned as-is; a list deep copy mints a
    /// FRESH list object whose items are deep copies (`list_ptr==`
    /// FALSE against the original, 4.11.4); a struct deep copy is a
    /// new instance of the same type whose fields are deep copies,
    /// followed by the struct's own `copy()` blocks (29.2.2: copy() of
    /// every copied struct is called) when the type defines any.
    fn deep_copy_value(
        &mut self,
        value: &Value,
        depth: u32,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        if depth > 32 {
            return Err(self.error("E0406", "deep_copy nesting too deep", span));
        }
        match value {
            Value::Int(_)
            | Value::Real(_)
            | Value::Bool(_)
            | Value::Str(_)
            | Value::Enum { .. }
            | Value::Set(_)
            | Value::Void
            | Value::Port { .. } => Ok(value.clone()),
            // A clause 33 sync object deep copies as the same object:
            // the synchronization state is identity, not value.
            Value::Sync(_) => Ok(value.clone()),
            // A custom numeric value deep copies by value (T7.1): a
            // fresh implementing-struct instance through the same
            // copy rule a slot binding uses (`numeric_assign` when the
            // struct defines it, a per-field deep copy otherwise).
            Value::Custom { .. } => self.copy_custom_numeric(value, span),
            // A table deep copy (32.3's `copy`): a fresh writable table
            // with fresh row handles (see `TableValue::copied`).
            Value::Table(table) => Ok(Value::Table(Rc::new(RefCell::new(table.borrow().copied())))),
            Value::TableRow { row, .. } => Ok(Value::TableRow {
                table: None,
                row: Rc::new(RefCell::new(row.borrow().clone())),
            }),
            // An iterator copy (32.2, T11.2): an independent iterator
            // positioned identically — the same recorded walk, its own
            // cursor.
            Value::InstanceIterator(handle) => {
                let state = handle.borrow().clone();
                Ok(Value::InstanceIterator(Rc::new(RefCell::new(state))))
            }
            // A path item is an immutable snapshot: the copy shares it.
            Value::InstancePathItem(item) => Ok(Value::InstancePathItem(item.clone())),
            Value::List(list) => {
                let items = list.items.borrow().clone();
                let mut copies = Vec::with_capacity(items.len());
                for item in &items {
                    copies.push(self.deep_copy_value(item, depth + 1, span)?);
                }
                Ok(Value::List(ListValue {
                    items: Rc::new(RefCell::new(copies)),
                    element: list.element.clone(),
                }))
            }
            Value::Object(index) => {
                let index = *index;
                let type_name = self.instances[index].type_name.clone();
                let new_index = self.instantiate(&type_name);
                let fields: Vec<(String, Value)> = self.instances[index]
                    .fields
                    .iter()
                    .map(|(name, value)| (name.clone(), value.clone()))
                    .collect();
                for (field_name, field_value) in fields {
                    let copied = self.deep_copy_value(&field_value, depth + 1, span)?;
                    self.instances[new_index].set(&field_name, copied);
                }
                for (slot, field_value) in self.instances[index].subtype_fields.clone() {
                    let copied = self.deep_copy_value(&field_value, depth + 1, span)?;
                    self.instances[new_index]
                        .subtype_fields
                        .insert(slot, copied);
                }
                if resolve_method_blocks(self.types, &type_name, "copy", span).is_ok() {
                    self.call_method(new_index, "copy", Vec::new(), span)?;
                }
                Ok(Value::Object(new_index))
            }
        }
    }

    // ------------------------------------------------------------------
    // Custom numeric types (5.2.15, 5.8.4, clause 31 — T7.1/T7.3): the
    // by-value value model over the implementing struct's instances and
    // the operator dispatch onto its `numeric_i` methods.
    // ------------------------------------------------------------------

    /// Whether `name` declares a `numeric_type` (5.8.4): values of the
    /// name take their behavior from the implementing struct's
    /// `numeric_i` methods, not from a plain struct's.
    fn is_custom_numeric_type(&self, name: &str) -> bool {
        self.types
            .iter()
            .any(|t| t.name == name && t.kind == DeclarationKind::NumericType)
    }

    /// The implementing struct of custom numeric type `name` — the
    /// `numeric_type` declaration's underlying reference (5.8.4).
    fn numeric_impl_struct(&self, name: &str) -> Option<String> {
        let types: &[crate::elab::ElaboratedType] = self.types;
        let declared = types
            .iter()
            .find(|t| t.name == name && t.kind == DeclarationKind::NumericType)?;
        declared
            .underlying
            .as_ref()
            .and_then(|ty| ty.declared_name())
            .map(str::to_owned)
    }

    /// The `numeric_format_kind` enumerand for the default print radix:
    /// `dec` (T7.3 — `out`/`print`/`append` render a custom numeric
    /// value with `numeric_to_string(dec)`).
    fn numeric_radix_dec() -> Value {
        Value::Enum {
            type_name: "numeric_format_kind".to_owned(),
            name: "dec".to_owned(),
        }
    }

    /// Call one `numeric_i`-shaped method on the implementing-struct
    /// instance behind a custom numeric value (T7.3's dispatch). The
    /// instance is the `me` receiver; `other`/`res` arguments arrive as
    /// struct objects, so the method's writes (`res.raw = ...`) land in
    /// the shared instance. `Ok(None)` when the struct does not define
    /// the method — the operator sites turn that into `E0418`; the
    /// lifecycle sites accept the absence.
    fn call_numeric_method(
        &mut self,
        instance: usize,
        method: &str,
        args: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Option<Value>, ExecError> {
        let type_name = self.instances[instance].type_name.clone();
        let types: &[crate::elab::ElaboratedType] = self.types;
        if resolve_method_blocks(types, &type_name, method, span).is_err() {
            return Ok(None);
        }
        let value = self.call_method(instance, method, args, span)?;
        Ok(Some(value))
    }

    /// A fresh custom-numeric value of `type_name` (T7.1's defaulting
    /// rule): a new instance of the implementing struct whose
    /// `set_initial_value()` defines the initial state — the method
    /// runs when the struct defines it; its absence leaves the fields
    /// at their own defaults.
    fn new_custom_numeric(&mut self, type_name: &str, span: crate::ast::Span) -> Value {
        let Some(impl_name) = self.numeric_impl_struct(type_name) else {
            return Value::Void;
        };
        let index = self.instantiate(&impl_name);
        let _ = self.call_numeric_method(index, "set_initial_value", Vec::new(), span);
        Value::Custom {
            type_name: type_name.to_owned(),
            instance: index,
        }
    }

    /// The fresh result instance of a custom-numeric operation (the
    /// `res` of the clause 31 `(other, res)` method shapes), or the
    /// honest error when the type's declaration is broken.
    fn custom_result_instance(
        &mut self,
        type_name: &str,
        span: crate::ast::Span,
    ) -> Result<usize, ExecError> {
        match self.new_custom_numeric(type_name, span) {
            Value::Custom { instance, .. } => Ok(instance),
            _ => Err(self.error(
                "E0402",
                format!("numeric_type '{type_name}' has no implementing struct"),
                span,
            )),
        }
    }

    /// The by-value copy of one custom numeric value (T7.1): a fresh
    /// implementing-struct instance, default-initialized
    /// (`set_initial_value()` when defined), then the struct's
    /// `numeric_assign(other)` — the clause 31 copy the struct authors
    /// when plain field-by-field copying is wrong. Without
    /// `numeric_assign` the fields deep copy one by one.
    fn copy_custom_numeric(
        &mut self,
        value: &Value,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let Value::Custom {
            type_name,
            instance,
        } = value
        else {
            return Ok(value.clone());
        };
        let (type_name, instance) = (type_name.clone(), *instance);
        let Some(impl_name) = self.numeric_impl_struct(&type_name) else {
            return Ok(Value::Custom {
                type_name,
                instance,
            });
        };
        let fresh = self.instantiate(&impl_name);
        let _ = self.call_numeric_method(fresh, "set_initial_value", Vec::new(), span);
        let assigned =
            self.call_numeric_method(fresh, "numeric_assign", vec![Value::Object(instance)], span)?;
        if assigned.is_none() {
            // No numeric_assign: the fields deep copy — the honest
            // by-value fallback, because a custom numeric's storage is
            // its struct instance's storage.
            let fields: Vec<(String, Value)> = self.instances[instance]
                .fields
                .iter()
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect();
            for (name, field_value) in fields {
                let copied = self.deep_copy_value(&field_value, 0, span)?;
                self.instances[fresh].set(&name, copied);
            }
        }
        Ok(Value::Custom {
            type_name,
            instance: fresh,
        })
    }

    /// Build a plain scalar into a custom-numeric value of `type_name`
    /// (T7.3's implicit conversions): a fresh instance initialized by
    /// `set_initial_value()`, then `numeric_from_int(v)` or
    /// `numeric_from_real(v)` writes the scalar in. A struct without
    /// the conversion pair reports `E0418`.
    fn convert_scalar_to_custom(
        &mut self,
        value: &Value,
        type_name: &str,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let (method, arg) = match value {
            Value::Int(v) => ("numeric_from_int", Value::Int(*v)),
            Value::Real(v) => ("numeric_from_real", Value::Real(*v)),
            other => {
                return Err(self.error(
                    "E0402",
                    format!(
                        "cannot build a '{}' value from {} (a custom numeric value takes an int or real)",
                        type_name,
                        self.value_kind(other)
                    ),
                    span,
                ));
            }
        };
        let fresh = self.custom_result_instance(type_name, span)?;
        if self
            .call_numeric_method(fresh, method, vec![arg], span)?
            .is_none()
        {
            return Err(self.numeric_method_missing(type_name, "conversion", method, span));
        }
        Ok(Value::Custom {
            type_name: type_name.to_owned(),
            instance: fresh,
        })
    }

    /// The `E0418` diagnostic (T7.1): an operation or conversion the
    /// clause 31 dispatch needs has no definition in the numeric type's
    /// implementing struct.
    fn numeric_method_missing(
        &self,
        type_name: &str,
        what: &str,
        method: &str,
        span: crate::ast::Span,
    ) -> ExecError {
        self.error(
            "E0418",
            format!("{what} is not implemented by numeric type '{type_name}' ({method} missing)"),
            span,
        )
    }

    /// Bind `value` into a slot of declared type `ty` (T7.1's value
    /// semantics and implicit conversions):
    ///
    /// - a custom-numeric value copies wherever it is bound — a typed
    ///   or type-inferring slot, a field, a method parameter — so the
    ///   source and the bound value never share storage
    ///   (`numeric_assign` when the struct defines it, a deep field
    ///   copy otherwise);
    /// - a plain int/real builds into a custom-numeric slot through
    ///   the `numeric_from_int`/`numeric_from_real` pair
    ///   (`var a: fx_t = 3`);
    /// - a custom value of a *different* numeric type is the honest
    ///   `E0402` (an `as_a` conversion is the spelled route);
    /// - everything else passes through unchanged.
    fn bind_slot_value(
        &mut self,
        value: Value,
        ty: Option<&TypeExpr>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        if let Some(TypeExpr::Named { name, .. }) = ty
            && self.is_custom_numeric_type(name)
        {
            match &value {
                Value::Custom { type_name, .. } if type_name != name => {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "cannot assign a '{type_name}' value to a '{name}' slot (use as_a('{name}'))"
                        ),
                        span,
                    ));
                }
                Value::Custom { .. } => return self.copy_custom_numeric(&value, span),
                Value::Int(_) | Value::Real(_) => {
                    return self.convert_scalar_to_custom(&value, name, span);
                }
                _ => {}
            }
        }
        if matches!(value, Value::Custom { .. }) {
            return self.copy_custom_numeric(&value, span);
        }
        Ok(value)
    }

    /// The source symbol of a binary operator, for the `E0418` message.
    fn operator_symbol(op: BinaryOp) -> &'static str {
        match op {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Mod => "%",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::Eq | BinaryOp::IdentityEq => "==",
            BinaryOp::NotEq | BinaryOp::IdentityNe => "!=",
            BinaryOp::BitAnd => "&",
            BinaryOp::BitOr => "|",
            BinaryOp::BitXor => "^",
            BinaryOp::ShiftLeft => "<<",
            BinaryOp::ShiftRight => ">>",
            _ => "operator",
        }
    }

    /// The `other` operand of a custom-numeric binary operation: a
    /// second custom value of the same type shares its instance; a
    /// plain scalar converts into the custom type first (T7.3 —
    /// `numeric_from_int`/`numeric_from_real`).
    fn custom_operand_instance(
        &mut self,
        other: Value,
        type_name: &str,
        op: BinaryOp,
        span: crate::ast::Span,
    ) -> Result<usize, ExecError> {
        match other {
            Value::Custom {
                type_name: other_type,
                instance,
            } if other_type == type_name => Ok(instance),
            Value::Custom {
                type_name: other_type,
                ..
            } => Err(self.error(
                "E0402",
                format!(
                    "operator '{}' between numeric types '{type_name}' and '{other_type}' is not supported (use as_a)",
                    Self::operator_symbol(op)
                ),
                span,
            )),
            scalar @ (Value::Int(_) | Value::Real(_)) => {
                match self.convert_scalar_to_custom(&scalar, type_name, span)? {
                    Value::Custom { instance, .. } => Ok(instance),
                    _ => unreachable!("convert_scalar_to_custom returns a custom value"),
                }
            }
            other => Err(self.error(
                "E0402",
                format!(
                    "invalid operand ({}) for '{}' on a custom numeric value",
                    self.value_kind(&other),
                    Self::operator_symbol(op)
                ),
                span,
            )),
        }
    }

    /// Operators and comparisons on custom numeric values (5.2.15, 5.7,
    /// clause 31 — T7.3): the arithmetic shapes call the struct's
    /// `numeric_add/subtract/multiply/divide/modulo(other, res)` with a
    /// fresh result instance; comparisons call `numeric_compare(other)`
    /// (the -1/0/1 result reads against 0); the bitwise shapes call
    /// `numeric_bit_and/or/xor(other, res)` and
    /// `numeric_shift_left/right(n, res)`. A plain scalar operand
    /// converts into the custom type first. A method the struct does
    /// not define is the runtime `E0418`.
    fn apply_custom_binary(
        &mut self,
        op: BinaryOp,
        lhs: Value,
        rhs: Value,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        use BinaryOp::*;
        let lhs_is_custom = matches!(lhs, Value::Custom { .. });
        let (type_name, instance, other_value) = if lhs_is_custom {
            let Value::Custom {
                type_name,
                instance,
            } = lhs
            else {
                unreachable!("lhs_is_custom checked above")
            };
            (type_name, instance, rhs)
        } else {
            let Value::Custom {
                type_name,
                instance,
            } = rhs
            else {
                unreachable!("apply_custom_binary dispatched on a custom operand")
            };
            (type_name, instance, lhs)
        };
        // Comparisons dispatch through numeric_compare(other): int.
        if let Lt | Le | Gt | Ge | Eq | NotEq = op {
            let other_instance = self.custom_operand_instance(other_value, &type_name, op, span)?;
            let ordering = self
                .call_numeric_method(
                    instance,
                    "numeric_compare",
                    vec![Value::Object(other_instance)],
                    span,
                )?
                .ok_or_else(|| {
                    self.numeric_method_missing(
                        &type_name,
                        &format!("operation '{}'", Self::operator_symbol(op)),
                        "numeric_compare",
                        span,
                    )
                })?;
            let Value::Int(ordering) = ordering else {
                return Err(self.error("E0402", "numeric_compare must return an int", span));
            };
            let result = match op {
                Lt => ordering < 0,
                Le => ordering <= 0,
                Gt => ordering > 0,
                Ge => ordering >= 0,
                Eq => ordering == 0,
                _ => ordering != 0,
            };
            return Ok(Value::Bool(result));
        }
        // The (other, res) shapes: a fresh instance carries the result.
        let method = match op {
            Add => "numeric_add",
            Sub => "numeric_subtract",
            Mul => "numeric_multiply",
            Div => "numeric_divide",
            Mod => "numeric_modulo",
            BitAnd => "numeric_bit_and",
            BitOr => "numeric_bit_or",
            BitXor => "numeric_bit_xor",
            ShiftLeft | ShiftRight => {
                return self.apply_custom_shift(op, instance, other_value, &type_name, span);
            }
            // Native string matching and the list-pointer identity
            // operators have no numeric_i method.
            _ => {
                return Err(self.error(
                    "E0402",
                    format!(
                        "operator '{}' is not supported on a custom numeric value",
                        Self::operator_symbol(op)
                    ),
                    span,
                ));
            }
        };
        let other_instance = self.custom_operand_instance(other_value, &type_name, op, span)?;
        let res = self.custom_result_instance(&type_name, span)?;
        if self
            .call_numeric_method(
                instance,
                method,
                vec![Value::Object(other_instance), Value::Object(res)],
                span,
            )?
            .is_none()
        {
            return Err(self.numeric_method_missing(
                &type_name,
                &format!("operation '{}'", Self::operator_symbol(op)),
                method,
                span,
            ));
        }
        Ok(Value::Custom {
            type_name,
            instance: res,
        })
    }

    /// The shift shapes: the right operand is the integer shift amount
    /// (`numeric_shift_left/right(n: int, res)` — clause 31.4), never
    /// converted to the custom type.
    fn apply_custom_shift(
        &mut self,
        op: BinaryOp,
        instance: usize,
        other_value: Value,
        type_name: &str,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let Value::Int(n) = other_value else {
            return Err(self.error("E0402", "shift amount must be an integer", span));
        };
        let method = if op == BinaryOp::ShiftLeft {
            "numeric_shift_left"
        } else {
            "numeric_shift_right"
        };
        let res = self.custom_result_instance(type_name, span)?;
        if self
            .call_numeric_method(
                instance,
                method,
                vec![Value::Int(n), Value::Object(res)],
                span,
            )?
            .is_none()
        {
            return Err(self.numeric_method_missing(
                type_name,
                &format!("operation '{}'", Self::operator_symbol(op)),
                method,
                span,
            ));
        }
        Ok(Value::Custom {
            type_name: type_name.to_owned(),
            instance: res,
        })
    }

    /// Unary `numeric_unary_minus/plus/bit_not(res)` on a custom
    /// numeric value (clause 31.4, T7.3): the method writes into a
    /// fresh result instance.
    fn custom_unary(
        &mut self,
        op: UnaryOp,
        type_name: &str,
        instance: usize,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let (method, symbol) = match op {
            UnaryOp::Negate => ("numeric_unary_minus", "-"),
            UnaryOp::Plus => ("numeric_unary_plus", "+"),
            _ => ("numeric_bit_not", "~"),
        };
        let res = self.custom_result_instance(type_name, span)?;
        if self
            .call_numeric_method(instance, method, vec![Value::Object(res)], span)?
            .is_none()
        {
            return Err(self.numeric_method_missing(
                type_name,
                &format!("operation unary '{symbol}'"),
                method,
                span,
            ));
        }
        Ok(Value::Custom {
            type_name: type_name.to_owned(),
            instance: res,
        })
    }

    /// `custom_value.as_a(target)` (5.10.2, T7.3): a scalar target
    /// calls the matching `numeric_to_*` conversion of the clause 31
    /// pair (`as_a(int)` is `numeric_to_int()`); another numeric type
    /// writes this value into a fresh instance of the target's struct
    /// via `numeric_to_numeric(other)`; the same type is a by-value
    /// copy. A struct without the conversion reports `E0418`.
    fn custom_numeric_as_a(
        &mut self,
        value: Value,
        ty: &TypeExpr,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let Value::Custom {
            type_name,
            instance,
        } = value
        else {
            unreachable!("custom_numeric_as_a dispatched on a custom value")
        };
        match ty {
            TypeExpr::Named { name, .. } if *name == type_name => self.copy_custom_numeric(
                &Value::Custom {
                    type_name,
                    instance,
                },
                span,
            ),
            TypeExpr::Named { name, .. } if self.is_custom_numeric_type(name) => {
                let target = self.custom_result_instance(name, span)?;
                if self
                    .call_numeric_method(
                        instance,
                        "numeric_to_numeric",
                        vec![Value::Object(target)],
                        span,
                    )?
                    .is_none()
                {
                    return Err(self.numeric_method_missing(
                        &type_name,
                        &format!("conversion to '{name}'"),
                        "numeric_to_numeric",
                        span,
                    ));
                }
                Ok(Value::Custom {
                    type_name: name.clone(),
                    instance: target,
                })
            }
            TypeExpr::Scalar { base, width, .. } => {
                let (method, wrap) = match base {
                    ScalarBase::Int if is_star_width(width) => ("numeric_to_unbounded", None),
                    ScalarBase::Int => ("numeric_to_int", Some((width_bits(width, 32), true))),
                    ScalarBase::Uint => ("numeric_to_uint", Some((width_bits(width, 32), false))),
                    ScalarBase::Longint => ("numeric_to_longint", Some((64, true))),
                    ScalarBase::Longuint => ("numeric_to_longuint", Some((64, false))),
                    ScalarBase::Real => ("numeric_to_real", None),
                    ScalarBase::String => ("numeric_to_string", None),
                    _ => {
                        return Err(self.error(
                            "E0402",
                            format!("cannot cast a '{}' value to {}", type_name, base.name()),
                            span,
                        ));
                    }
                };
                let converted = if method == "numeric_to_string" {
                    // The string conversion is numeric_to_string's
                    // radix query; the plain `as_a(string)` reading is
                    // the decimal radix.
                    self.call_numeric_method(
                        instance,
                        method,
                        vec![Self::numeric_radix_dec()],
                        span,
                    )?
                } else {
                    self.call_numeric_method(instance, method, Vec::new(), span)?
                };
                let Some(converted) = converted else {
                    return Err(self.numeric_method_missing(
                        &type_name,
                        &format!("conversion to '{}'", base.name()),
                        method,
                        span,
                    ));
                };
                match (converted, wrap) {
                    (Value::Int(v), Some((bits, signed))) => {
                        Ok(Value::Int(wrap_to_width(v, bits, signed)))
                    }
                    (value, _) => Ok(value),
                }
            }
            _ => Err(self.error(
                "E0402",
                format!("cannot cast a '{type_name}' value to this type"),
                span,
            )),
        }
    }

    /// Format one value for the message surfaces (`out`, `print`,
    /// `append`, `dut_error`, `message`): a custom numeric value
    /// renders through its struct's `numeric_to_string(dec)` (T7.3 —
    /// `dec` is the default radix); a struct without the method is the
    /// runtime `E0418`.
    fn format_value_checked(
        &mut self,
        value: &Value,
        span: crate::ast::Span,
    ) -> Result<String, ExecError> {
        match self
            .eval_action(|this| this.format_value_checked_inner(value, span).map(Value::Str))?
        {
            Value::Str(text) => Ok(text),
            _ => unreachable!("formatted evaluation stores a string"),
        }
    }

    fn format_value_checked_inner(
        &mut self,
        value: &Value,
        span: crate::ast::Span,
    ) -> Result<String, ExecError> {
        if let Value::Custom {
            type_name,
            instance,
        } = value
        {
            let rendered = self
                .call_numeric_method(
                    *instance,
                    "numeric_to_string",
                    vec![Self::numeric_radix_dec()],
                    span,
                )?
                .ok_or_else(|| {
                    self.numeric_method_missing(type_name, "output", "numeric_to_string", span)
                })?;
            let Value::Str(text) = rendered else {
                return Err(self.error("E0402", "numeric_to_string must return a string", span));
            };
            return Ok(text);
        }
        Ok(self.format_value(value))
    }

    /// The checked form of the message paths' formatting loop.
    fn format_values_checked(
        &mut self,
        values: &[Value],
        span: crate::ast::Span,
    ) -> Result<String, ExecError> {
        let mut text = String::new();
        for value in values {
            text.push_str(&self.format_value_checked(value, span)?);
        }
        Ok(text)
    }

    /// Evaluate a per-item expression with scoped item and index bindings.
    fn eval_list_item(
        &mut self,
        expr: &Expr,
        item: &Value,
        index: usize,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Value, ExecError> {
        let bindings = [("it", item.clone()), ("index", Value::Int(index as i128))];
        let previous = bindings.map(|(name, value)| {
            (
                name,
                frame.locals.insert(name.to_owned(), value),
                frame.local_types.remove(name),
            )
        });
        frame.local_types.insert(
            "index".to_owned(),
            TypeExpr::Scalar {
                base: ScalarBase::Int,
                width: None,
                span: expr.span(),
            },
        );
        let result = self.eval(expr, frame, me);
        for (name, value, ty) in previous {
            if let Some(value) = value {
                frame.locals.insert(name.to_owned(), value);
            } else {
                frame.locals.remove(name);
            }
            if let Some(ty) = ty {
                frame.local_types.insert(name.to_owned(), ty);
            } else {
                frame.local_types.remove(name);
            }
        }
        result
    }

    /// Clause 27.4.2: map an expression over a snapshot into a fresh list.
    fn call_list_apply(
        &mut self,
        list: &ListValue,
        args: &[Expr],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let [expr] = args else {
            return Err(self.error("E0402", "apply() expects one item expression", span));
        };
        let element = self.list_item_expression_type(
            expr,
            list.element
                .as_deref()
                .and_then(crate::parser::parse_type_text),
            frame,
            me,
        );
        let items = list.items.borrow().clone();
        let mut mapped = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            let value = self.eval_list_item(expr, item, index, frame, me)?;
            if matches!(value, Value::List(_))
                || (matches!(value, Value::Void) && element.is_none())
            {
                return Err(self.error(
                    "E0402",
                    "apply() requires a single value per item",
                    expr.span(),
                ));
            }
            mapped.push(value);
        }
        Ok(Value::List(ListValue {
            items: Rc::new(RefCell::new(mapped)),
            element: element.map(|ty| ty.render()),
        }))
    }

    /// Clause 27.4.25: group consecutive struct items with the same key.
    fn call_list_split(
        &mut self,
        list: &ListValue,
        args: &[Expr],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let [expr] = args else {
            return Err(self.error("E0402", "split() expects one item expression", span));
        };
        let items = list.items.borrow().clone();
        let mut groups: Vec<Vec<Value>> = Vec::new();
        let mut previous_key = None;
        for (index, item) in items.into_iter().enumerate() {
            if !matches!(item, Value::Object(_)) {
                return Err(self.error("E0402", "split() requires a list of structs", span));
            }
            let key = self.eval_list_item(expr, &item, index, frame, me)?;
            if compare_values(&key, &key).is_none()
                && !matches!(key, Value::Bool(_) | Value::Enum { .. })
            {
                return Err(self.error("E0402", "split() requires a scalar key", expr.span()));
            }
            if previous_key
                .as_ref()
                .is_none_or(|previous| !values_equal(previous, &key))
            {
                groups.push(Vec::new());
            }
            groups
                .last_mut()
                .expect("each item belongs to a group")
                .push(item);
            previous_key = Some(key);
        }
        let holders = groups
            .into_iter()
            .map(|items| {
                let holder = self.instances.len();
                self.instances.push(ObjectInstance {
                    type_name: "struct-list-holder".to_owned(),
                    fields: vec![(
                        "value".to_owned(),
                        Value::List(ListValue {
                            items: Rc::new(RefCell::new(items)),
                            element: list.element.clone(),
                        }),
                    )],
                    subtype_fields: BTreeMap::new(),
                    ports: Vec::new(),
                    rgf: BTreeMap::new(),
                    subtype_rgf: BTreeMap::new(),
                });
                Value::Object(holder)
            })
            .collect();
        Ok(Value::List(ListValue {
            items: Rc::new(RefCell::new(holders)),
            element: None,
        }))
    }

    /// Keyed list extrema (27.4.15/16/18/19). Keys choose an item;
    /// unlike max_value/min_value the result is not the key itself.
    fn call_list_extreme(
        &mut self,
        list: &ListValue,
        name: &str,
        args: &[Expr],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        if args.len() > 1 {
            return Err(self.error(
                "E0402",
                format!("'{name}' expects at most one item expression"),
                span,
            ));
        }
        let items = list.items.borrow().clone();
        let Some(expr) = args.first() else {
            return self.list_extreme(&items, name, span);
        };
        if items.is_empty() {
            return Err(self.error("E0402", format!("{name} of an empty list"), span));
        }
        let mut keys = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            let key = self.eval_list_item(expr, item, index, frame, me)?;
            // Validate singleton keys too; comparing only subsequent
            // keys would silently accept a single object or boolean.
            if compare_values(&key, &key).is_none() {
                return Err(self.error(
                    "E0402",
                    format!("{name}() key is not orderable"),
                    expr.span(),
                ));
            }
            keys.push(key);
        }
        let best = self.list_extreme_index(&keys, name, span)?;
        Ok(if name.ends_with("_index") {
            Value::Int(best as i128)
        } else {
            items[best].clone()
        })
    }

    /// Predicate list queries and Boolean aggregates, with receiver snapshot.
    fn call_list_query(
        &mut self,
        list: &ListValue,
        name: &str,
        args: &[Expr],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let [predicate] = args else {
            return Err(self.error(
                "E0402",
                format!("'{name}' expects one boolean item expression"),
                span,
            ));
        };
        let items = list.items.borrow().clone();
        let item_count = items.len() as i128;
        let from_end = matches!(name, "last" | "last_index");
        let mut matches = Vec::new();
        let mut count = 0;
        let mut entries = items.into_iter().enumerate();
        while let Some((index, item)) = if from_end {
            entries.next_back()
        } else {
            entries.next()
        } {
            let saved_hint = self.expected_type.replace(TypeExpr::Scalar {
                base: ScalarBase::Bool,
                width: None,
                span: predicate.span(),
            });
            let result = self.eval_list_item(predicate, &item, index, frame, me);
            self.expected_type = saved_hint;
            let Value::Bool(selected) = result? else {
                return Err(self.error(
                    "E0402",
                    format!("{name}() expects a boolean item expression"),
                    predicate.span(),
                ));
            };
            if selected {
                match name {
                    "has" => return Ok(Value::Bool(true)),
                    "first" | "last" => return Ok(item),
                    "first_index" | "last_index" => return Ok(Value::Int(index as i128)),
                    "all" => matches.push(item),
                    "all_indices" => matches.push(Value::Int(index as i128)),
                    _ => count += 1,
                }
            }
        }
        Ok(match name {
            "has" => Value::Bool(false),
            "count" => Value::Int(count),
            "and_all" => Value::Bool(count == item_count),
            "or_all" => Value::Bool(count != 0),
            "first" | "last" | "first_index" | "last_index" => {
                return Err(self.error("E0402", format!("{name}() found no matching item"), span));
            }
            _ => Value::List(ListValue {
                items: Rc::new(RefCell::new(matches)),
                element: if name == "all_indices" {
                    Some("uint".to_owned())
                } else {
                    list.element.clone()
                },
            }),
        })
    }

    fn call_list_resize(
        &mut self,
        list: &ListValue,
        object: &Expr,
        args: &[Expr],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let (size, filler, keep_old) = match args {
            [size] => (size, None, None),
            [size, filler] => (size, Some(filler), None),
            [size, filler, keep_old] => (size, Some(filler), Some(keep_old)),
            _ => {
                return Err(self.error(
                    "E0402",
                    "resize() expects size, optional filler and optional keep_old",
                    span,
                ));
            }
        };
        let size_value = self.eval(size, frame, me)?;
        let Value::Int(size_value) = size_value else {
            return Err(self.error("E0402", "resize() expects an integer size", size.span()));
        };
        let size_value = usize::try_from(size_value).map_err(|_| {
            self.error(
                "E0402",
                "resize() size is outside the supported range",
                size.span(),
            )
        })?;
        let keep_old = match keep_old {
            Some(expr) => {
                let Value::Bool(keep) = self.eval(expr, frame, me)? else {
                    return Err(self.error(
                        "E0402",
                        "resize() keep_old expects a Boolean",
                        expr.span(),
                    ));
                };
                keep
            }
            None => true,
        };
        let old_size = if keep_old {
            list.items.borrow().len()
        } else {
            0
        };
        if size_value <= old_size {
            list.items.borrow_mut().truncate(size_value);
            return Ok(Value::Void);
        }
        if size_value - old_size > 65_536 {
            return Err(self.error(
                "E0402",
                "resize() can add at most 65536 items per call",
                size.span(),
            ));
        }
        let filler =
            filler.filter(|expr| !matches!(expr, Expr::Ident { name, .. } if name == "UNDEF"));
        let element_type = match self.contextual_type_of(object, frame, me) {
            Some(TypeExpr::List { element, .. }) => Some(*element),
            _ => list
                .element
                .as_deref()
                .and_then(crate::parser::parse_type_text),
        };
        if element_type.is_none() && filler.is_none() {
            return Err(self.error(
                "E0402",
                "resize() needs a known list element type to grow",
                span,
            ));
        }
        let mut resized = Vec::new();
        resized.try_reserve_exact(size_value).map_err(|_| {
            self.error(
                "E0402",
                "resize() could not allocate the new slots",
                size.span(),
            )
        })?;
        if keep_old {
            resized.extend_from_slice(&list.items.borrow());
        }
        for _ in old_size..size_value {
            let value = match filler {
                Some(expr) => self.eval_with_hint(element_type.clone(), expr, frame, me)?,
                None => self.default_for(
                    element_type
                        .as_ref()
                        .expect("default filler has an element type"),
                ),
            };
            resized.push(value);
        }
        *list.items.borrow_mut() = resized;
        Ok(Value::Void)
    }

    /// Check distinct raw or projected values, or keep the first
    /// original item for each distinct key.
    fn call_list_distinct(
        &mut self,
        list: &ListValue,
        name: &str,
        args: &[Expr],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let unique = name == "unique";
        if args.len() > 1 {
            return Err(self.error(
                "E0402",
                format!("{name}() expects at most one item expression"),
                span,
            ));
        }
        let items = list.items.borrow().clone();
        let mut distinct: Vec<(Value, Option<Value>)> = Vec::new();
        for (index, item) in items.into_iter().enumerate() {
            let (key, original) = match args.first() {
                Some(expr) => {
                    let key = self.eval_list_item(expr, &item, index, frame, me)?;
                    (key, unique.then_some(item))
                }
                None => (item, None),
            };
            if distinct.iter().any(|(seen, _)| values_equal(seen, &key)) {
                if !unique {
                    return Ok(Value::Bool(false));
                }
            } else {
                distinct.push((key, original));
            }
        }
        Ok(if unique {
            Value::List(ListValue {
                items: Rc::new(RefCell::new(
                    distinct
                        .into_iter()
                        .map(|(key, original)| original.unwrap_or(key))
                        .collect(),
                )),
                element: list.element.clone(),
            })
        } else {
            Value::Bool(true)
        })
    }

    /// Evaluate each key once in input order and keep the original values.
    fn call_list_sort(
        &mut self,
        list: &ListValue,
        routine: &str,
        args: &[Expr],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let field_access;
        let key_expr = if routine == "sort_by_field" {
            let [field] = args else {
                return Err(self.error("E0402", "sort_by_field() expects one field name", span));
            };
            let name = crate::builtins::sort_field_name(field).ok_or_else(|| {
                self.error(
                    "E0402",
                    "sort_by_field() expects a field name",
                    field.span(),
                )
            })?;
            let span = field.span();
            field_access = Expr::MemberAccess {
                object: Box::new(Expr::Ident {
                    name: "it".to_owned(),
                    span,
                }),
                name: name.to_owned(),
                name_span: span,
                span,
            };
            Some(&field_access)
        } else if args.len() > 1 {
            return Err(self.error("E0402", "sort() expects at most one item expression", span));
        } else {
            args.first()
        };
        let items = list.items.borrow().clone();
        let mut keyed = Vec::with_capacity(items.len());
        let mut key_kind = None;
        for (index, item) in items.into_iter().enumerate() {
            let key = match key_expr {
                Some(expr) => self.eval_list_item(expr, &item, index, frame, me)?,
                None => item.clone(),
            };
            let kind = std::mem::discriminant(&key);
            // Mixed int/real keys can compare inconsistently after f64
            // rounding. Require a single orderable representation.
            if compare_values(&key, &key).is_none() || key_kind.is_some_and(|first| first != kind) {
                return Err(self.error(
                    "E0402",
                    format!("{routine}() expects orderable keys of a single kind"),
                    key_expr.map_or(span, Expr::span),
                ));
            }
            key_kind = Some(kind);
            keyed.push((key, item));
        }
        keyed.sort_by(|(left, _), (right, _)| {
            compare_values(left, right).expect("validated homogeneous sort keys")
        });
        Ok(Value::List(ListValue {
            items: Rc::new(RefCell::new(
                keyed.into_iter().map(|(_, item)| item).collect(),
            )),
            element: list.element.clone(),
        }))
    }

    /// Resolve an item expression's type without running it or its callbacks.
    fn list_item_expression_type(
        &self,
        expr: &Expr,
        element: Option<TypeExpr>,
        frame: &Frame,
        me: Option<usize>,
    ) -> Option<TypeExpr> {
        let mut scope = frame.clone();
        scope.locals.remove("it");
        scope.locals.remove("index");
        scope.local_types.remove("it");
        if let Some(ty) = element {
            scope.local_types.insert("it".to_owned(), ty);
        }
        scope.local_types.insert(
            "index".to_owned(),
            TypeExpr::Scalar {
                base: ScalarBase::Int,
                width: None,
                span: expr.span(),
            },
        );
        self.aggregate_item_type(expr, &scope, me, 0)
    }

    fn aggregate_item_type(
        &self,
        expr: &Expr,
        scope: &Frame,
        me: Option<usize>,
        depth: usize,
    ) -> Option<TypeExpr> {
        if depth > MAX_VALUE_DEPTH {
            return None;
        }
        let base = match expr {
            Expr::IntLiteral { .. } => ScalarBase::Int,
            Expr::BitLiteral { .. } => ScalarBase::Uint,
            Expr::RealLiteral { .. } => ScalarBase::Real,
            Expr::CastAs { ty, .. } => return Some(ty.clone()),
            Expr::Paren { expr, .. }
            | Expr::Unary {
                op: UnaryOp::Plus | UnaryOp::Negate | UnaryOp::BitNot,
                expr,
                ..
            } => return self.aggregate_item_type(expr, scope, me, depth + 1),
            Expr::Binary {
                op:
                    BinaryOp::Add
                    | BinaryOp::Sub
                    | BinaryOp::Mul
                    | BinaryOp::Div
                    | BinaryOp::Mod
                    | BinaryOp::BitAnd
                    | BinaryOp::BitOr
                    | BinaryOp::BitXor
                    | BinaryOp::ShiftLeft
                    | BinaryOp::ShiftRight,
                lhs,
                rhs,
                ..
            } => {
                let lhs = self
                    .resolved_hint_type(&self.aggregate_item_type(lhs, scope, me, depth + 1)?, 0)?;
                let rhs = self
                    .resolved_hint_type(&self.aggregate_item_type(rhs, scope, me, depth + 1)?, 0)?;
                if matches!(operand_class(Some(&lhs)), OperandClass::Unknown)
                    || matches!(operand_class(Some(&rhs)), OperandClass::Unknown)
                {
                    return None;
                }
                match precision_context(Some(&lhs), Some(&rhs)) {
                    Precision::Bits32 { unsigned: false } => ScalarBase::Int,
                    Precision::Bits32 { unsigned: true } => ScalarBase::Uint,
                    Precision::Bits64 { unsigned: false } => ScalarBase::Longint,
                    Precision::Bits64 { unsigned: true } => ScalarBase::Longuint,
                    Precision::Real => ScalarBase::Real,
                    Precision::Unbounded => return None,
                }
            }
            _ => return self.contextual_type_of(expr, scope, me),
        };
        Some(TypeExpr::Scalar {
            base,
            width: None,
            span: expr.span(),
        })
    }

    /// The 27.4.17/27.4.20/27.5.4-27.5.6 aggregate pseudo-methods with
    /// a per-item expression: `l.sum(it)`, `l.product(it * it)`,
    /// `l.average(it)`, `l.max_value(it)`, `l.min_value(it)` — and
    /// their no-argument forms over the items themselves. The per-item
    /// expression evaluates with `it` bound to the item. Numeric items
    /// only; the result carries the item expression's type (Int over
    /// integers, Real over reals; `average` of integers truncates —
    /// integer division keeps the int type). Empty list: `sum` is 0
    /// and `product` is 1 (the prose's stated empty results);
    /// `average` is UNDEF. Signed integer extrema use the opposite int
    /// bound; unsigned integer extrema use zero. Other empty result
    /// kinds report E0402.
    fn call_list_aggregate(
        &mut self,
        list: &ListValue,
        name: &str,
        args: &[Expr],
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        if args.len() > 1 {
            return Err(self.error(
                "E0402",
                format!("'{name}' expects at most one item expression"),
                span,
            ));
        }
        let items = list.items.borrow().clone();
        if items.is_empty() && matches!(name, "max_value" | "min_value") {
            let element = list
                .element
                .as_deref()
                .and_then(crate::parser::parse_type_text);
            let kind = match args.first() {
                Some(expr) => self.list_item_expression_type(expr, element, frame, me),
                None => element,
            };
            match kind.and_then(|ty| self.resolved_hint_type(&ty, 0)) {
                Some(TypeExpr::Scalar {
                    base: ScalarBase::Int,
                    width,
                    ..
                }) if !is_star_width(&width) && width_bits(&width, 32) <= 32 => {
                    let bound = if name == "min_value" {
                        i32::MAX
                    } else {
                        i32::MIN
                    };
                    return Ok(Value::Int(i128::from(bound)));
                }
                Some(TypeExpr::Scalar {
                    base: ScalarBase::Uint,
                    width,
                    ..
                }) if !is_star_width(&width) && width_bits(&width, 32) <= 32 => {
                    return Ok(Value::Int(0));
                }
                Some(TypeExpr::Scalar {
                    base: ScalarBase::Bit | ScalarBase::Byte | ScalarBase::Nibble,
                    ..
                }) => {
                    return Ok(Value::Int(0));
                }
                Some(TypeExpr::Scalar {
                    base: ScalarBase::Longint | ScalarBase::Longuint,
                    ..
                }) => {
                    return Err(self.error(
                        "E0402",
                        format!("{name}() on an empty list has no long integer result"),
                        span,
                    ));
                }
                _ => {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "{name}() on an empty list requires a supported integer result type"
                        ),
                        span,
                    ));
                }
            }
        }
        let mut int_result: i128 = match name {
            "product" => 1,
            _ => 0,
        };
        let mut real_result = int_result as f64;
        let mut is_real = false;
        let mut count = 0usize;
        // The extreme trackers (max_value/min_value) start at nothing.
        let mut extreme: Option<Value> = None;
        for (index, item) in items.iter().enumerate() {
            let value = if args.is_empty() {
                item.clone()
            } else {
                self.eval_list_item(&args[0], item, index, frame, me)?
            };
            count += 1;
            if matches!(name, "max_value" | "min_value") {
                if !matches!(value, Value::Int(_) | Value::Real(_)) {
                    return Err(self.error(
                        "E0402",
                        format!("{name}() expects a numeric item expression"),
                        span,
                    ));
                }
                let takes_over = match &extreme {
                    None => true,
                    Some(best) => {
                        let ordering = compare_values(&value, best).ok_or_else(|| {
                            self.error("E0402", format!("{name}() items are not comparable"), span)
                        })?;
                        use std::cmp::Ordering::*;
                        if name == "max_value" {
                            ordering != Less
                        } else {
                            ordering != Greater
                        }
                    }
                };
                if takes_over {
                    extreme = Some(value);
                }
                continue;
            }
            match value {
                Value::Int(v) => {
                    if is_real {
                        return Err(self.error(
                            "E0402",
                            format!("{name}() items must all be of one numeric type (reals seen, integer found)"),
                            span,
                        ));
                    }
                    match name {
                        "sum" | "average" => int_result = int_result.wrapping_add(v),
                        "product" => int_result = int_result.wrapping_mul(v),
                        _ => {}
                    }
                }
                Value::Real(v) => {
                    if !is_real && count > 1 {
                        return Err(self.error(
                            "E0402",
                            format!("{name}() items must all be of one numeric type (integers seen, real found)"),
                            span,
                        ));
                    }
                    is_real = true;
                    match name {
                        "sum" | "average" => real_result += v,
                        "product" => real_result *= v,
                        _ => {}
                    }
                }
                _ => {
                    return Err(self.error(
                        "E0402",
                        format!("{name}() expects a numeric item expression"),
                        span,
                    ));
                }
            }
        }
        match name {
            "sum" => Ok(if is_real {
                Value::Real(real_result)
            } else {
                Value::Int(int_result)
            }),
            "product" => Ok(if is_real {
                Value::Real(real_result)
            } else {
                Value::Int(int_result)
            }),
            "average" => {
                if count == 0 {
                    return Ok(Value::Int(UNDEF));
                }
                Ok(if is_real {
                    Value::Real(real_result / count as f64)
                } else {
                    Value::Int(int_result / count as i128)
                })
            }
            "max_value" | "min_value" => {
                Ok(extreme.expect("empty extrema return before traversal"))
            }
            _ => Err(self.error("E0402", format!("unknown aggregate '{name}'"), span)),
        }
    }

    /// A set literal's value (5.2.12): the canonical interval set of
    /// its items. Enumeral items contribute their indices — the value
    /// model keeps intervals only (the `for each` path re-derives the
    /// enumerands from the literal's bounds, see
    /// [`Interp::set_literal_iteration_items`]).
    fn eval_set_literal(
        &mut self,
        items: &crate::ast::InSetExpr,
        span: crate::ast::Span,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Value, ExecError> {
        let mut intervals: Vec<(i128, i128)> = Vec::new();
        match items {
            crate::ast::InSetExpr::Items(exprs) => {
                for expr in exprs {
                    let value = self.eval(expr, frame, me)?;
                    let as_int = match &value {
                        Value::Int(v) => Some(*v),
                        Value::Bool(b) => Some(*b as i128),
                        Value::Enum { type_name, name } => self.enumeral_index(type_name, name),
                        _ => {
                            return Err(self.error(
                                "E0402",
                                "set literal items must be integers, booleans or enumerals",
                                span,
                            ));
                        }
                    };
                    match as_int {
                        Some(v) => intervals.push((v, v)),
                        None => {
                            return Err(self.error(
                                "E0402",
                                "set literal item is not an enumerand of a declared type",
                                span,
                            ));
                        }
                    }
                }
            }
            crate::ast::InSetExpr::Range(low, high) => {
                let low = self.set_literal_bound(low, frame, me, span)?;
                let high = self.set_literal_bound(high, frame, me, span)?;
                intervals.push((low, high));
            }
            // A general set expression (clause 4.11.6's set-exp) records
            // no literal bounds: it evaluates to a set value whose
            // canonical intervals are the result.
            crate::ast::InSetExpr::Expr(expr) => {
                let value = self.eval(expr, frame, me)?;
                let Value::Set(evaluated) = value else {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "set expression does not evaluate to a set, got {}",
                            self.value_kind(&value)
                        ),
                        span,
                    ));
                };
                intervals = evaluated;
            }
        }
        Ok(Value::Set(canonical_set(intervals)))
    }

    /// One set-literal bound: an integer, boolean or enumerand index.
    fn set_literal_bound(
        &mut self,
        expr: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<i128, ExecError> {
        let value = self.eval_with_hint(None, expr, frame, me)?;
        match &value {
            Value::Int(v) => Ok(*v),
            Value::Bool(b) => Ok(*b as i128),
            Value::Enum { type_name, name } => {
                self.enumeral_index(type_name, name).ok_or_else(|| {
                    self.error(
                        "E0402",
                        format!("'{name}' is not an enumerand of '{type_name}'"),
                        span,
                    )
                })
            }
            _ => Err(self.error(
                "E0402",
                "set literal bounds must be integers, booleans or enumerals",
                span,
            )),
        }
    }

    /// The `for each in <set literal>` iteration items (20.2.5): the
    /// values in order, with enumeral bounds iterating the enumerands
    /// of their type (`for each (c) in [red..blue]` runs red, green,
    /// blue) and integer bounds the integers.
    fn set_literal_iteration_items(
        &mut self,
        items: &crate::ast::InSetExpr,
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Vec<Value>, ExecError> {
        match items {
            crate::ast::InSetExpr::Items(exprs) => {
                let mut values = Vec::with_capacity(exprs.len());
                for expr in exprs {
                    values.push(self.eval(expr, frame, me)?);
                }
                Ok(values)
            }
            crate::ast::InSetExpr::Range(low, high) => {
                let low_value = self.eval(low, frame, me)?;
                let high_value = self.eval(high, frame, me)?;
                if let (
                    Value::Enum {
                        type_name: low_type,
                        name: low_name,
                    },
                    Value::Enum {
                        type_name: high_type,
                        name: high_name,
                    },
                ) = (&low_value, &high_value)
                {
                    if low_type == high_type
                        && let (Some(low_index), Some(high_index)) = (
                            self.enumeral_index(low_type, low_name),
                            self.enumeral_index(high_type, high_name),
                        )
                        && low_index <= high_index
                    {
                        let enumerals: Vec<String> = self
                            .enumeral_values(low_type)
                            .into_iter()
                            .skip(low_index as usize)
                            .take((high_index - low_index + 1) as usize)
                            .collect();
                        return Ok(enumerals
                            .into_iter()
                            .map(|name| Value::Enum {
                                type_name: low_type.clone(),
                                name,
                            })
                            .collect());
                    }
                    return Err(self.error(
                        "E0402",
                        "set range bounds must be enumerals of one type or integers",
                        span,
                    ));
                }
                let (Value::Int(low), Value::Int(high)) = (low_value, high_value) else {
                    return Err(self.error(
                        "E0402",
                        "set range bounds must be enumerals of one type or integers",
                        span,
                    ));
                };
                if low > high || high - low > 1_000_000 {
                    return Err(self.error(
                        "E0402",
                        "set range is empty or unreasonably large",
                        span,
                    ));
                }
                Ok((low..=high).map(Value::Int).collect())
            }
            // A general set expression: its set value's elements in order
            // (intervals expanded; the iteration cap of the range arm
            // does not apply — the set is already materialized).
            crate::ast::InSetExpr::Expr(expr) => {
                let value = self.eval(expr, frame, me)?;
                let Value::Set(intervals) = value else {
                    return Err(self.error(
                        "E0402",
                        "for-each expects a set expression to evaluate to a set",
                        span,
                    ));
                };
                Ok(intervals
                    .iter()
                    .flat_map(|(lo, hi)| (*lo..=*hi).map(Value::Int))
                    .collect())
            }
        }
    }

    /// The index of an enumerand within its declared type, by
    /// declaration order (the set model's enumerand numbering).
    fn enumeral_index(&self, type_name: &str, name: &str) -> Option<i128> {
        let types: &[crate::elab::ElaboratedType] = self.types;
        types
            .iter()
            .find(|t| t.name == type_name && t.kind == DeclarationKind::Type)?
            .enumerals
            .iter()
            .position(|enumeral| enumeral.name == name)
            .map(|position| position as i128)
    }

    /// The enumerand names of a declared type, in declaration order.
    fn enumeral_values(&self, type_name: &str) -> Vec<String> {
        let types: &[crate::elab::ElaboratedType] = self.types;
        types
            .iter()
            .find(|t| t.name == type_name && t.kind == DeclarationKind::Type)
            .map(|ty| ty.enumerals.iter().map(|e| e.name.clone()).collect())
            .unwrap_or_default()
    }

    /// `outf("format %x", args)` — printf-style output; specs `%x`/`%X`
    /// (hex), `%d` (decimal) and `%s` (value as text) consume arguments in
    /// order; `%%` is a literal percent.
    fn call_outf(
        &mut self,
        values: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let Some((format, arguments)) = values.split_first() else {
            return Err(self.error(
                "E0402",
                "'outf' expects a format string and arguments",
                span,
            ));
        };
        let Value::Str(format) = format else {
            return Err(self.error("E0402", "'outf' expects a format string first", span));
        };
        let mut argument_index = 0usize;
        let mut rendered = String::new();
        let mut chars = format.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '%' {
                rendered.push(c);
                continue;
            }
            match chars.next() {
                Some('%') => rendered.push('%'),
                Some(spec) => {
                    let Some(value) = arguments.get(argument_index) else {
                        return Err(self.error(
                            "E0402",
                            format!("'outf': no argument for '%{spec}'"),
                            span,
                        ));
                    };
                    argument_index += 1;
                    rendered.push_str(&match (spec, value) {
                        ('x', Value::Int(i)) => format!("{i:x}"),
                        ('X', Value::Int(i)) => format!("{i:X}"),
                        ('d', Value::Int(i)) => format!("{i}"),
                        // A custom numeric argument renders through
                        // numeric_to_string(dec) (T7.3).
                        (_, value) => self.format_value_checked(value, span)?,
                    });
                }
                None => rendered.push('%'),
            }
        }
        self.output.push_str(&rendered);
        Ok(Value::Void)
    }

    fn entry_event_key(
        &self,
        program: &crate::methods::Program<'_>,
        args: &[Value],
        owner: usize,
    ) -> Result<Option<String>, ExecError> {
        let prototype = if program.owner != Some(self.instances[owner].type_name.as_str()) {
            program
                .steps
                .iter()
                .find_map(|step| match step {
                    crate::methods::Step::Body {
                        method,
                        kind: crate::methods::BodyKind::Core,
                        ..
                    } if method.tcm_event.is_some() => Some(*method),
                    _ => None,
                })
                .unwrap_or(program.prototype)
        } else {
            program.prototype
        };
        let Some(event) = &prototype.tcm_event else {
            return Ok(None);
        };
        let path = self.event_path(event)?;
        // Entry synchronization precedes the body frame. Object parameters
        // already have evaluated values; binding their names here is pure.
        let mut frame = Frame {
            method_owner: program.owner.map(str::to_owned),
            ..Frame::default()
        };
        for (parameter, value) in prototype.params.iter().zip(args) {
            frame.locals.insert(parameter.name.clone(), value.clone());
        }
        Ok(Some(self.scoped_event_key(&path, &frame, Some(owner))))
    }

    fn scoped_event_key(&self, path: &str, frame: &Frame, me: Option<usize>) -> String {
        if path.starts_with('#') || is_every_cycle_event(path) {
            return path.to_owned();
        }
        let segments: Vec<_> = path.split('.').collect();
        let name = segments[segments.len() - 1];
        if segments.len() == 1 {
            if path.contains("::") {
                return path.to_owned();
            }
            return me.map_or_else(
                || path.to_owned(),
                |owner| self.registered_event_key(owner, name, frame.method_owner.as_deref()),
            );
        }
        let mut owner = match segments[0] {
            "sys" => self
                .instances
                .iter()
                .position(|instance| instance.type_name == "sys"),
            "me" | "self" => me,
            first => {
                if let Some((type_name, field)) = first.split_once("::") {
                    match self
                        .statics
                        .get(type_name)
                        .and_then(|fields| fields.get(field))
                    {
                        Some(Value::Object(owner)) => Some(*owner),
                        _ => None,
                    }
                } else if self.defines.contains_key(first) {
                    None
                } else {
                    match frame
                        .locals
                        .get(first)
                        .or_else(|| me.and_then(|owner| self.instances[owner].get(first)))
                    {
                        Some(Value::Object(owner)) => Some(*owner),
                        _ => None,
                    }
                }
            }
        };
        for field in &segments[1..segments.len() - 1] {
            owner = owner.and_then(|owner| match self.instances[owner].get(field) {
                Some(Value::Object(owner)) => Some(*owner),
                _ => None,
            });
        }
        owner.map_or_else(
            || path.to_owned(),
            |owner| {
                let view = frame.method_owner.as_deref().filter(|_| me == Some(owner));
                self.registered_event_key(owner, name, view)
            },
        )
    }

    fn bind_temporal_events(
        &mut self,
        te: &crate::ast::TemporalExpr,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<crate::ast::TemporalExpr, ExecError> {
        use crate::ast::TemporalExpr;
        let mut bound = te.clone();
        fn bind(
            interp: &mut Interp,
            te: &mut TemporalExpr,
            frame: &mut Frame,
            me: Option<usize>,
        ) -> Result<(), ExecError> {
            match te {
                TemporalExpr::EventRef { path } => {
                    let key = interp.scoped_event_key(&path.join("."), frame, me);
                    if is_every_cycle_event(&key) {
                        *te = TemporalExpr::Cycle;
                    } else {
                        *path = vec![key];
                    }
                }
                TemporalExpr::IndexedEventRef { target } => {
                    let (path, owner) = interp.resolve_emitted_event(target, frame, me)?;
                    let name = path.rsplit('.').next().unwrap_or(&path);
                    let key = owner.map_or(path.clone(), |owner| {
                        let view = frame.method_owner.as_deref().filter(|_| me == Some(owner));
                        interp.registered_event_key(owner, name, view)
                    });
                    *te = TemporalExpr::EventRef { path: vec![key] };
                }
                TemporalExpr::Sequence { items } => {
                    for item in items {
                        bind(interp, item, frame, me)?;
                    }
                }
                TemporalExpr::Yield { lhs, rhs }
                | TemporalExpr::And(lhs, rhs)
                | TemporalExpr::Or(lhs, rhs) => {
                    bind(interp, lhs, frame, me)?;
                    bind(interp, rhs, frame, me)?;
                }
                TemporalExpr::Not(te)
                | TemporalExpr::Fail(te)
                | TemporalExpr::Eventually(te)
                | TemporalExpr::Detach(te)
                | TemporalExpr::Repeat { te, .. }
                | TemporalExpr::Group(te) => bind(interp, te, frame, me)?,
                TemporalExpr::Sampled { te, event } => {
                    bind(interp, te, frame, me)?;
                    bind(interp, event, frame, me)?;
                }
                TemporalExpr::Cycle
                | TemporalExpr::True { .. }
                | TemporalExpr::EdgeSample { .. } => {}
            }
            Ok(())
        }
        self.atomic_value(|this| bind(this, &mut bound, frame, me))?;
        Ok(bound)
    }

    /// Render a target spelling before binding it to a physical event key.
    fn event_path(&self, target: &Expr) -> Result<String, ExecError> {
        match target {
            Expr::Ident { name, .. } => Ok(name.clone()),
            Expr::MemberAccess { object, name, .. } => {
                let mut prefix = self.event_path(object)?;
                prefix.push('.');
                prefix.push_str(name);
                Ok(prefix)
            }
            // `Type::event` — a static event's log path is its
            // type-qualified spelling (`bus::reset`), the form TCM
            // sampling events (`f() @bus::reset`) park on.
            Expr::StaticAccess {
                type_name, member, ..
            } => Ok(format!("{type_name}::{member}")),
            _ => Err(self.error("E0402", "unsupported event target", target.span())),
        }
    }

    /// The temporal log has one state per cycle up to the current one;
    /// cycles where nothing was emitted carry empty states.
    fn pad_log(&mut self) {
        while self.temporal_log.len() <= self.cycle as usize {
            self.temporal_log.push(crate::temporal::State::default());
        }
    }

    /// Freeze rule expressions before closing each global sampling
    /// period, including cycles advanced inside inline waits.
    fn advance_temporal_cycles(&mut self, cycles: u64) {
        for _ in 0..cycles {
            self.sample_rule_values();
            self.sample_wait_edge_values();
            self.cycle = self.cycle.saturating_add(1);
            self.pad_log();
        }
    }

    fn refresh_instance_rules(&mut self) {
        if !self.rules_enabled {
            return;
        }
        while self.next_rule_instance < self.instances.len() {
            let owner = self.next_rule_instance;
            self.next_rule_instance += 1;
            let Some(ty) = self
                .types
                .iter()
                .find(|ty| ty.name == self.instances[owner].type_name)
            else {
                continue;
            };
            for declaration in &ty.expects {
                self.register_instance_rule(owner, None, declaration);
            }
        }

        let types = self.types;
        let mut active = BTreeSet::new();
        for (type_index, ty) in types
            .iter()
            .enumerate()
            .filter(|(_, ty)| !ty.when_of.is_empty() && !ty.expects.is_empty())
        {
            let start = self
                .when_parent(ty)
                .map_or(0, |parent| parent.expects.len());
            if start == ty.expects.len() {
                continue;
            }
            for owner in 0..self.instances.len() {
                if !self.active_when_view(owner, ty) {
                    continue;
                }
                for (position, declaration) in ty.expects.iter().enumerate().skip(start) {
                    let key = (owner, type_index, position);
                    active.insert(key);
                    if !self.active_subtype_rules.contains_key(&key) {
                        let context = self.instance_rules.len();
                        self.register_instance_rule(owner, Some(ty.name.clone()), declaration);
                        self.active_subtype_rules.insert(key, context);
                    }
                }
            }
        }
        self.active_subtype_rules.retain(|key, context| {
            if active.contains(key) {
                return true;
            }
            let rule = &mut self.instance_rules[*context];
            let end = rule.last_sampled.map_or(self.cycle as usize, |last| {
                (self.cycle as usize).max(last + 1)
            });
            rule.end = Some(end);
            false
        });
    }

    fn register_instance_rule(
        &mut self,
        owner: usize,
        view: Option<String>,
        declaration: &crate::ast::ExpectDecl,
    ) {
        let mut frame = Frame {
            method_owner: view.clone(),
            ..Frame::default()
        };
        let (te, retired) =
            match self.bind_temporal_events(&declaration.te, &mut frame, Some(owner)) {
                Ok(te) => (te, false),
                Err(error) => {
                    self.pending_diagnostics.push(error);
                    (crate::ast::TemporalExpr::Cycle, true)
                }
            };
        self.instance_rules.push(InstanceRule {
            monitor: crate::temporal::RuleMonitor::new(&te),
            declaration: declaration.clone(),
            view,
            owner,
            te,
            start: self.cycle as usize,
            end: None,
            last_sampled: None,
            retired,
        });
    }

    fn sample_rule_values(&mut self) {
        self.sample_active_rules(false);
    }

    fn sample_active_rules(&mut self, subtype_only: bool) {
        if !self.rules_enabled || self.sampling_temporal {
            return;
        }
        if !subtype_only {
            self.refresh_instance_rules();
        }
        self.sampling_temporal = true;
        for context in 0..self.instance_rules.len() {
            let rule = &mut self.instance_rules[context];
            if rule.retired || rule.end.is_some() || (subtype_only && rule.view.is_none()) {
                continue;
            }
            rule.last_sampled = Some(self.cycle as usize);
            let (te, owner) = (rule.te.clone(), rule.owner);
            let mut frame = Frame {
                method_owner: rule.view.clone(),
                ..Frame::default()
            };
            self.sample_temporal_values(&te, &mut frame, Some(owner), context as u64);
        }
        self.sampling_temporal = false;
    }

    fn sample_temporal_values(
        &mut self,
        te: &crate::ast::TemporalExpr,
        frame: &mut Frame,
        me: Option<usize>,
        context: u64,
    ) {
        let (booleans, numerics) = self.evaluate_temporal_exprs(te, frame, me);
        self.pad_log();
        let state = &mut self.temporal_log[self.cycle as usize];
        for (expr, value) in booleans {
            state.record_boolean(context, expr, value);
        }
        for (expr, value) in numerics {
            state.record_numeric(context, expr, value);
        }
        self.sample_temporal_edges(te, frame, me, context, false);
    }

    fn sample_wait_edge_values(&mut self) {
        if self.sampling_temporal {
            return;
        }
        self.sampling_temporal = true;
        let waits: Vec<_> = self
            .temporal_wait_sampling
            .iter()
            .map(|(context, sampling)| {
                (
                    *context,
                    sampling.te.clone(),
                    sampling.frame.clone(),
                    sampling.me,
                )
            })
            .collect();
        for (context, te, mut frame, me) in waits {
            self.sample_temporal_edges(&te, &mut frame, me, context, true);
        }
        self.sampling_temporal = false;
    }

    fn sample_temporal_edges(
        &mut self,
        te: &crate::ast::TemporalExpr,
        frame: &mut Frame,
        me: Option<usize>,
        context: u64,
        event_clocks_only: bool,
    ) {
        let mut edges = Vec::new();
        crate::temporal::collect_edges(te, None, &mut edges);
        for (routine, expr, sampling) in edges {
            if event_clocks_only && temporal_sampling_is_global(sampling) {
                continue;
            }
            let active = self.temporal_sampling_occurs(sampling);
            let value = match active {
                Some(false) => Some(false),
                Some(true) => self.sample_temporal_edge(context, routine, expr, frame, me),
                None => None,
            };
            self.temporal_log[self.cycle as usize].record_edge(context, routine, expr, value);
        }
    }

    fn temporal_sampling_occurs(
        &self,
        sampling: Option<&crate::ast::TemporalExpr>,
    ) -> Option<bool> {
        match sampling {
            None | Some(crate::ast::TemporalExpr::Cycle) => Some(true),
            Some(crate::ast::TemporalExpr::Group(te)) => self.temporal_sampling_occurs(Some(te)),
            Some(crate::ast::TemporalExpr::EventRef { path }) => Some(
                is_every_cycle_event(&path.join("."))
                    || self.temporal_log[self.cycle as usize].occurs(path),
            ),
            _ => None,
        }
    }

    fn sample_temporal_edge(
        &mut self,
        context: u64,
        routine: crate::ast::EdgeRoutine,
        expr: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Option<bool> {
        let value = self.eval(expr, frame, me).ok()?;
        let current = match value {
            Value::Int(value) => TemporalEdgeValue::Integer(value),
            Value::Bool(value) => TemporalEdgeValue::Integer(i128::from(value)),
            Value::Enum { type_name, name } => {
                TemporalEdgeValue::Integer(self.enumeral_index(&type_name, &name)?)
            }
            Value::Real(value) if value.is_finite() => TemporalEdgeValue::Real(value),
            _ => return None,
        };
        let previous = if let Some(history) = self.temporal_edges.iter_mut().find(|history| {
            history.context == context && history.routine == routine && history.expr == *expr
        }) {
            // Rechecking in the same virtual cycle updates the current
            // sample, without changing which prior sample it compares to.
            if history.cycle != self.cycle {
                history.previous = Some(history.current);
                history.cycle = self.cycle;
            }
            history.current = current;
            history.previous
        } else {
            self.temporal_edges.push(TemporalEdgeHistory {
                context,
                routine,
                expr: expr.clone(),
                cycle: self.cycle,
                previous: None,
                current,
            });
            None
        };
        let ordering = match (previous, current) {
            (Some(TemporalEdgeValue::Integer(previous)), TemporalEdgeValue::Integer(current)) => {
                Some(current.cmp(&previous))
            }
            (Some(TemporalEdgeValue::Real(previous)), TemporalEdgeValue::Real(current)) => {
                current.partial_cmp(&previous)
            }
            _ => None,
        };
        Some(crate::temporal::edge_from_ordering(routine, ordering))
    }

    /// Fire one event occurrence — the shared path of `emit` (11.2) and
    /// the simulator-side triggers: record it in the current cycle's
    /// state of the temporal log (clause 12), wake TCMs parked for the
    /// event (13.2.2's implicit entry sync — 17.1.2), execute the
    /// event's `on` action blocks immediately and in composition order
    /// (11.2 — an on action block runs before TCMs waiting for the same
    /// event), and sample the coverage groups (14.2).
    fn fire_event(
        &mut self,
        path: &str,
        owner: Option<usize>,
        span: crate::ast::Span,
        view: Option<&str>,
    ) -> Result<(), ExecError> {
        let key = if is_every_cycle_event(path) {
            path.to_owned()
        } else {
            owner.map_or_else(
                || path.to_owned(),
                |owner| {
                    self.registered_event_key(owner, path.rsplit('.').next().unwrap_or(path), view)
                },
            )
        };
        self.refresh_instance_rules();
        self.emitted.insert(key.clone());
        self.pad_log();
        self.temporal_log[self.cycle as usize].record(&key);
        let occurrence = crate::timeline::OccurrenceId(self.shadow_occurrences);
        self.shadow_occurrences += 1;
        let shadow_values = || {
            vec![
                (
                    "event".to_owned(),
                    crate::timeline::SampleValue::Text(key.clone()),
                ),
                (
                    "occurrence".to_owned(),
                    crate::timeline::SampleValue::Int(i128::from(occurrence.0)),
                ),
            ]
        };
        self.shadow_timelines
            .append(crate::timeline::TimelineId(0), self.cycle, shadow_values());
        let event_timeline = match self.shadow_event_timelines.get(&key) {
            Some(id) => *id,
            None => {
                let id =
                    self.shadow_timelines
                        .create(crate::timeline::TimelineKind::InstanceEvent {
                            instance: owner.unwrap_or(usize::MAX) as u64,
                            event: occurrence,
                        });
                self.shadow_event_timelines.insert(key.clone(), id);
                id
            }
        };
        self.shadow_timelines
            .append(event_timeline, self.cycle, shadow_values());
        if !self.active_subtype_rules.is_empty() {
            self.sample_active_rules(true);
        }
        self.wake_tcm_listeners(&key);
        let coverage = owner.map(|owner| self.event_cover_groups(owner, &key));
        self.run_on_blocks(path, owner, span)?;
        if let (Some(owner), Some(groups)) = (owner, coverage) {
            for (entry, group) in groups {
                self.sample_group_on_instance(entry, group, owner, span);
            }
        }
        Ok(())
    }

    /// Wake every coroutine parked for `path`'s occurrence: a TCM
    /// declared `@path` implicitly synchronizes on its sampling event
    /// upon entry (17.1.2), so it commences when the event occurs
    /// (17.2.1). The woken TCM becomes eligible for the current cycle —
    /// it still only runs once the current turn yields, since a started
    /// TCM is scheduled only after its starter has been suspended
    /// (17.2.2).
    fn wake_tcm_listeners(&mut self, path: &str) {
        let cycle = self.cycle;
        for co in &mut self.coroutines {
            if co.wake_event.as_deref() == Some(path) {
                co.wake_event = None;
                co.eligible_at_cycle = cycle;
            }
        }
    }

    /// Whether `path` occurred in the current cycle's state of the
    /// temporal log (17.2.1's "already been emitted for the current
    /// tick").
    fn event_occurred_this_cycle(&self, path: &str) -> bool {
        self.temporal_log
            .get(self.cycle as usize)
            .is_some_and(|state| {
                state.occurs(&path.split('.').map(str::to_owned).collect::<Vec<_>>())
            })
    }

    /// The simulator-side sampling point (11.1.4.2): every virtual
    /// cycle, sample each `rise/fall/change(HDL expression) @sim` event
    /// trigger and each bound event port's HDL object, and fire the ones
    /// whose monitored value crossed their edge. A fire uses the same
    /// machinery as `emit` — the temporal log, the `on` blocks, coverage,
    /// and the wake of TCMs parked on the event.
    ///
    /// Approximations, documented: without an HDL source there is nothing
    /// to sample (the events never fire — HDL signals without a
    /// simulator); the first sample only establishes the baseline (no X
    /// initial state, so no edge on it); values are plain integers (the
    /// MVL transitions of 9.7.3 are not modeled — `any_change`
    /// degrades to `change`); sampling happens at the scheduler's cycle
    /// boundaries only (the inline spins of atomic contexts do not
    /// advance the HDL, the existing v1 limitation); a firing's on-block
    /// errors surface in the output like a TCM's, since no turn owns the
    /// firing.
    fn sample_sim_events(&mut self) {
        if self.hdl.is_none() {
            return;
        }
        let cycle = self.cycle;
        let triggers = self.sim_triggers.clone();
        for trigger in &triggers {
            // Every instance of the declaring type owns the event
            // (11.1.2), and each samples the monitored expression in its
            // own context (a port read resolves through that instance's
            // binding).
            let Some(view) = self.types.iter().find(|ty| ty.name == trigger.type_name) else {
                continue;
            };
            let owners: Vec<usize> = self
                .instances
                .iter()
                .enumerate()
                .filter(|(owner, instance)| {
                    instance.type_name == trigger.type_name
                        || (trigger.subtype_local && self.active_when_view(*owner, view))
                })
                .map(|(index, _)| index)
                .collect();
            self.sim_trigger_prev.retain(|(owner, ty, event), _| {
                ty != &trigger.type_name || event != &trigger.event_name || owners.contains(owner)
            });
            for owner in owners {
                let sampled = self
                    .eval(
                        &trigger.condition,
                        &mut Frame {
                            method_owner: Some(trigger.type_name.clone()),
                            ..Frame::default()
                        },
                        Some(owner),
                    )
                    .ok()
                    .and_then(|value| match value {
                        Value::Int(value) => Some(value),
                        Value::Bool(value) => Some(i128::from(value)),
                        _ => None,
                    });
                // An unsampleable expression never produces an edge.
                let Some(value) = sampled else {
                    continue;
                };
                let key = (owner, trigger.type_name.clone(), trigger.event_name.clone());
                let previous = self.sim_trigger_prev.insert(key, value);
                if edge_fires(&trigger.routine, previous, value)
                    && let Err(diagnostic) = self.fire_event(
                        &trigger.event_name,
                        Some(owner),
                        trigger.span,
                        Some(&trigger.type_name),
                    )
                {
                    self.output.push_str(&format!(
                        "@sim event {}: {}\n",
                        trigger.event_name,
                        diagnostic.render()
                    ));
                }
            }
        }
        // Bound event ports (9.5): an external event port's `hdl_path()`
        // attribute names the simulated object it is connected to, and
        // its `edge()` attribute (9.7.3, default `change`) specifies
        // the edge on which the port's event is generated. The port's
        // name already carries the `$` access operator (the lexer folds
        // `p$` into one identifier), which is the event path `emit p$`
        // and `on p$` use.
        let port_samples = self.collect_bound_event_ports();
        let active: BTreeSet<_> = port_samples.iter().map(|port| port.key.clone()).collect();
        self.sim_prev.retain(|key, _| active.contains(key));
        for port in port_samples {
            let value = match self.hdl.as_mut().unwrap().get(&port.path, cycle) {
                Ok(value) => value,
                Err(_) => continue,
            };
            let previous = self.sim_prev.insert(port.key, value);
            if edge_fires(&port.edge, previous, value)
                && let Err(diagnostic) = self.fire_event(
                    &port.name,
                    Some(port.owner),
                    origin_span(),
                    Some(&port.view),
                )
            {
                self.output.push_str(&format!(
                    "event port {}: {}\n",
                    port.name,
                    diagnostic.render()
                ));
            }
        }
    }

    /// The (instance, port, bound HDL path, edge) tuples of every event
    /// port with an `hdl_path()` binding — the sampling worklist of
    /// [`Interp::sample_sim_events`]. The edge attribute comes from the
    /// type's `keep <port>.edge() == <value>` constraint (9.7.3) and
    /// defaults to `change`.
    fn collect_bound_event_ports(&self) -> Vec<BoundEventPort> {
        let mut samples = Vec::new();
        for (owner, _) in self.instances.iter().enumerate() {
            for (view, port) in self.instance_port_declarations(owner) {
                if !port.is_event {
                    continue;
                }
                let Some(path) = port.hdl_path.as_ref() else {
                    continue;
                };
                if path.is_empty() {
                    continue;
                }
                let edge = self
                    .port_edges
                    .get(&(view.name.clone(), port.name.clone()))
                    .cloned()
                    .unwrap_or_else(|| "change".to_owned());
                samples.push(BoundEventPort {
                    owner,
                    key: self.registered_event_key(owner, &port.name, Some(&view.name)),
                    view: view.name.clone(),
                    name: port.name.clone(),
                    path: path.clone(),
                    edge,
                });
            }
        }
        samples
    }

    /// Record the child the walk descends into on the context stack's
    /// top entry (the enclosing block walk pushed the statement's
    /// level; the compound marks its descent so a suspension inside
    /// builds the matching resume path).
    fn set_ctx_child(&mut self, child: Child) {
        if let Some(level) = self.exec_context.last_mut() {
            level.child = Some(child);
        }
    }

    /// The active schemas for a physical event occurrence. Inherited groups
    /// stay with the nominal type unless an active view contributes to them.
    fn event_cover_groups(&self, owner: usize, key: &str) -> Vec<(usize, usize)> {
        let mut samples = Vec::new();
        for (entry, coverage) in self.coverage.iter().enumerate() {
            let Some(ty) = self.types.iter().find(|ty| ty.name == coverage.type_name) else {
                continue;
            };
            if !self.instance_carries_type(owner, ty) {
                continue;
            }
            let nominal = self.instances[owner].type_name == ty.name;
            let start = if nominal {
                0
            } else {
                self.when_parent(ty).map_or(0, |parent| parent.covers.len())
            };
            for (position, group) in coverage.groups.iter().enumerate() {
                if group.unit_owner.is_some()
                    || !ty.covers[start..]
                        .iter()
                        .any(|decl| decl.name == group.name)
                    || !group.event_path.as_deref().is_some_and(|event| {
                        let frame = Frame {
                            method_owner: Some(ty.name.clone()),
                            ..Frame::default()
                        };
                        self.scoped_event_key(event, &frame, Some(owner)) == key
                    })
                {
                    continue;
                }
                // A deeper schema carries the inherited group's items as well.
                samples.retain(|&(entry, group_index): &(usize, usize)| {
                    let ancestor = &self.coverage[entry];
                    let previous = &ancestor.groups[group_index];
                    previous.name != group.name
                        || previous.event_path != group.event_path
                        || !self.type_is_a(&ty.name, &ancestor.type_name)
                });
                samples.push((entry, position));
            }
        }
        samples
    }

    /// One sampling event of one group on one instance: the group's
    /// sample count advances once, each item's recorded expression (or
    /// field) evaluates against the instance, the buckets record, and
    /// the cross items read the round's labels afterwards (14.4). The
    /// shared path of the emit-driven sampling (14.2) and the
    /// procedural `covers.sample_cg()` sampling (14.8.2.10).
    fn coverage_unit_for(&self, owner: usize, scope: &str) -> Option<(usize, String)> {
        let root = self
            .instances
            .iter()
            .position(|instance| instance.type_name == "sys")?;
        let paths = self.walk_instance_tree(root);
        let path = paths
            .iter()
            .find(|path| path.last().is_some_and(|item| item.instance == owner))?;
        self.coverage_unit_on_path(path, scope)
    }

    fn coverage_unit_on_path(
        &self,
        path: &[InstancePathItem],
        scope: &str,
    ) -> Option<(usize, String)> {
        for position in (0..path.len()).rev() {
            let unit = path[position].instance;
            let name = &self.instances[unit].type_name;
            if self
                .types
                .iter()
                .any(|ty| ty.name == *name && ty.kind == DeclarationKind::Unit)
                && (self.type_is_a(name, scope)
                    || self
                        .types
                        .iter()
                        .any(|ty| ty.name == scope && self.active_when_view(unit, ty)))
            {
                return Some((unit, render_iterator_path(&path[..=position], "sys")));
            }
        }
        None
    }

    fn coverage_boolean(
        &mut self,
        expr: &Expr,
        owner: usize,
        unit: Option<usize>,
        entry: usize,
    ) -> Result<bool, ExecError> {
        // Coverage options use their declaring struct context, never
        // the locals of the method that happened to emit the event.
        let mut frame = Frame {
            method_owner: Some(self.coverage[entry].type_name.clone()),
            ..Frame::default()
        };
        if let Some(unit) = unit {
            frame.locals.insert("inst".to_owned(), Value::Object(unit));
        }
        match self.eval_coverage_expression(expr, &mut frame, Some(owner))? {
            Value::Bool(value) => Ok(value),
            _ => Err(self.error(
                "E0402",
                "coverage option expects a Boolean value (clause 14)",
                expr.span(),
            )),
        }
    }

    fn coverage_effect_value(
        &mut self,
        expr: &Expr,
        item: &str,
        value: &Value,
        candidate: Option<i128>,
        unit: Option<usize>,
    ) -> Result<Value, ExecError> {
        let mut frame = Frame::default();
        let value = match (value, candidate) {
            (Value::Int(_), Some(value)) => Value::Int(value),
            (Value::Bool(_), Some(value)) => Value::Bool(value != 0),
            (Value::Real(_), Some(value)) => Value::Real(crate::coverage::real_from_ordinal(value)),
            (_, None) => value.clone(),
            _ => {
                return Err(self.error(
                    "E0402",
                    "unsupported coverage predicate scalar domain (14.3)",
                    expr.span(),
                ));
            }
        };
        frame.locals.insert(item.to_owned(), value);
        if let Some(unit) = unit {
            frame.locals.insert("inst".to_owned(), Value::Object(unit));
        }
        self.eval_coverage_expression(expr, &mut frame, None)
    }

    fn coverage_effect_matches(
        &mut self,
        expressions: &[Option<Expr>],
        item: &str,
        value: &Value,
        unit: Option<usize>,
    ) -> Result<bool, ExecError> {
        for expr in expressions.iter().flatten() {
            match self.coverage_effect_value(expr, item, value, None, unit)? {
                Value::Bool(true) => return Ok(true),
                Value::Bool(false) => {}
                _ => {
                    return Err(self.error(
                        "E0402",
                        "coverage ignore/illegal predicate expects a Boolean value (14.3)",
                        expr.span(),
                    ));
                }
            }
        }
        Ok(false)
    }

    fn coverage_prototype(&self, ty: &TypeExpr, depth: u32) -> Option<Value> {
        if depth > 32 {
            return None;
        }
        match ty {
            TypeExpr::Scalar {
                base: crate::ast::ScalarBase::Bool,
                ..
            } => Some(Value::Bool(false)),
            TypeExpr::Scalar {
                base: crate::ast::ScalarBase::Real | crate::ast::ScalarBase::String,
                ..
            } => None,
            TypeExpr::Scalar { .. } => Some(Value::Int(0)),
            TypeExpr::Named { name, .. } => self
                .types
                .iter()
                .find(|ty| ty.name == *name)
                .and_then(|ty| ty.underlying.as_ref())
                .and_then(|ty| self.coverage_prototype(ty, depth + 1)),
            _ => None,
        }
    }

    fn coverage_multi_matches(
        &mut self,
        expressions: &[Option<Expr>],
        bindings: &[(String, Value)],
        unit: Option<usize>,
    ) -> Result<bool, ExecError> {
        for expr in expressions.iter().flatten() {
            let mut frame = Frame::default();
            frame.locals.extend(bindings.iter().cloned());
            if let Some(unit) = unit {
                frame.locals.insert("inst".to_owned(), Value::Object(unit));
            }
            match self.eval_coverage_expression(expr, &mut frame, None)? {
                Value::Bool(true) => return Ok(true),
                Value::Bool(false) => {}
                _ => {
                    return Err(self.error(
                        "E0402",
                        "derived coverage predicate expects a Boolean value (14.4-14.5)",
                        expr.span(),
                    ));
                }
            }
        }
        Ok(false)
    }

    fn coverage_basic_declaration(
        &self,
        entry: usize,
        group: usize,
        name: &str,
    ) -> Option<&crate::ast::CoverItemDecl> {
        self.types
            .iter()
            .find(|ty| ty.name == self.coverage[entry].type_name)?
            .covers
            .iter()
            .filter(|decl| decl.name == self.coverage[entry].groups[group].name)
            .flat_map(|decl| &decl.items)
            .find(|item| {
                item.kind == crate::ast::CoverItemKind::Item
                    && item.names.first().is_some_and(|(source, _)| source == name)
            })
    }

    fn coverage_basic_prototype(&self, entry: usize, group: usize, name: &str) -> Option<Value> {
        let ty = self
            .types
            .iter()
            .find(|ty| ty.name == self.coverage[entry].type_name)?;
        let item = self.coverage_basic_declaration(entry, group, name);
        let ty = item.and_then(|item| item.ty.as_ref()).or_else(|| {
            ty.fields
                .iter()
                .find(|field| field.name == name)
                .map(|field| &field.ty)
        })?;
        self.coverage_prototype(ty, 0)
    }

    fn coverage_domain_variable(&self, name: &str, unit: Option<usize>) -> bool {
        let predefined = matches!(name, "me" | "self" | "NULL" | "TEST_DONE")
            || name.ends_with('$')
            || self.defines.contains_key(name)
            || predefined_constant(name).is_some();
        let unit_inst = name == "inst" && unit.is_some();
        !predefined && !unit_inst
    }

    fn coverage_region_proof(
        &mut self,
        axes: &[CoverageAxis],
        ranges: &[(i128, i128)],
        expressions: &[Option<Expr>],
        unit: Option<usize>,
    ) -> Result<Option<bool>, ExecError> {
        for (axis, bounds) in axes.iter().zip(ranges) {
            let domains = if self.coverage_domain_variable(&axis.source, unit) {
                BTreeMap::from([(
                    axis.source.clone(),
                    crate::coverage::ScalarDomain::new(&axis.prototype, *bounds),
                )])
            } else {
                BTreeMap::new()
            };
            let value = axis.value_at(bounds.0);
            for expr in [
                &axis.options.ignore,
                &axis.options.instance_ignore,
                &axis.options.illegal,
                &axis.options.instance_illegal,
            ]
            .into_iter()
            .flatten()
            {
                let mut evaluate = |expr: &Expr| {
                    self.coverage_effect_value(expr, &axis.source, &value, None, unit)
                        .map_err(ExecError::into_diagnostic)
                };
                match crate::coverage::prove_predicate(expr, &domains, &mut evaluate)? {
                    Some(true) => return Ok(Some(false)),
                    Some(false) => {}
                    None => return Ok(None),
                }
            }
        }
        let domains = axes
            .iter()
            .zip(ranges)
            .filter(|(axis, _)| self.coverage_domain_variable(&axis.binding, unit))
            .map(|(axis, bounds)| {
                (
                    axis.binding.clone(),
                    crate::coverage::ScalarDomain::new(&axis.prototype, *bounds),
                )
            })
            .collect();
        let bindings = coverage_point_bindings(axes, ranges);
        for expr in expressions.iter().flatten() {
            let mut evaluate = |expr: &Expr| {
                let mut frame = Frame::default();
                frame.locals.extend(bindings.iter().cloned());
                if let Some(unit) = unit {
                    frame.locals.insert("inst".to_owned(), Value::Object(unit));
                }
                self.eval_coverage_expression(expr, &mut frame, None)
                    .map_err(ExecError::into_diagnostic)
            };
            match crate::coverage::prove_predicate(expr, &domains, &mut evaluate)? {
                Some(true) => return Ok(Some(false)),
                Some(false) => {}
                None => return Ok(None),
            }
        }
        Ok(Some(true))
    }

    fn spend_coverage_domain_work(
        &self,
        budget: &mut usize,
        amount: usize,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        if *budget < amount {
            return Err(self.error("E0402", "derived predicate classification exceeds the 65536 scalar-domain work limit (14.4-14.5)", span));
        }
        *budget -= amount;
        Ok(())
    }

    fn coverage_region_witness(
        &mut self,
        axes: &[CoverageAxis],
        ranges: Vec<(i128, i128)>,
        expressions: &[Option<Expr>],
        unit: Option<usize>,
        budget: &mut usize,
        span: crate::ast::Span,
    ) -> Result<bool, ExecError> {
        let varying: Vec<_> = axes
            .iter()
            .map(|axis| {
                expressions
                    .iter()
                    .flatten()
                    .any(|expr| crate::coverage::uses_item(expr, &axis.binding))
                    || [
                        &axis.options.ignore,
                        &axis.options.instance_ignore,
                        &axis.options.illegal,
                        &axis.options.instance_illegal,
                    ]
                    .into_iter()
                    .flatten()
                    .any(|expr| crate::coverage::uses_item(expr, &axis.source))
            })
            .collect();
        let mut pending = vec![ranges];
        while let Some(ranges) = pending.pop() {
            self.spend_coverage_domain_work(budget, axes.len(), span)?;
            match self.coverage_region_proof(axes, &ranges, expressions, unit)? {
                Some(true) => return Ok(true),
                Some(false) => continue,
                None => {}
            }
            self.spend_coverage_domain_work(budget, axes.len(), span)?;
            let bindings = coverage_point_bindings(axes, &ranges);
            let mut legal = true;
            for (axis, (_, value)) in axes.iter().zip(&bindings) {
                if self.coverage_effect_matches(
                    &[
                        axis.options.ignore.clone(),
                        axis.options.instance_ignore.clone(),
                        axis.options.illegal.clone(),
                        axis.options.instance_illegal.clone(),
                    ],
                    &axis.source,
                    value,
                    unit,
                )? {
                    legal = false;
                    break;
                }
            }
            if legal && !self.coverage_multi_matches(expressions, &bindings, unit)? {
                return Ok(true);
            }
            if let Some(axis) = ranges
                .iter()
                .zip(&varying)
                .position(|((lo, hi), used)| *used && lo < hi)
            {
                let mid = coverage_midpoint(ranges[axis].0, ranges[axis].1);
                let mut higher = ranges.clone();
                higher[axis].0 = mid + 1; // mid is strictly below hi
                let mut lower = ranges;
                lower[axis].1 = mid;
                pending.push(higher);
                pending.push(lower);
            }
        }
        Ok(false)
    }

    fn classify_derived_effects(
        &mut self,
        entry: usize,
        group: usize,
        index: usize,
        masks: &BTreeMap<(usize, usize), bool>,
    ) -> Result<Option<BTreeSet<Vec<usize>>>, ExecError> {
        let item = &self.coverage[entry].groups[group].derived[index];
        let options = item.options.clone();
        let sources = item.sources.clone();
        let transition = item.kind == crate::ast::CoverItemKind::Transition;
        let expressions = [
            options.ignore,
            options.instance_ignore,
            options.illegal,
            options.instance_illegal,
        ];
        let unit = self.coverage[entry].groups[group].unit_owner;
        let mut names = sources.clone();
        if transition {
            names.extend(sources.iter().map(|source| format!("prev_{source}")));
        }
        let mut dependent = false;
        let mut span = origin_span();
        // Only fold a constant prefix: later expressions may be guarded by
        // a source-dependent ignore predicate and must retain short circuit.
        for expr in expressions.iter().flatten() {
            span = expr.span();
            if names
                .iter()
                .any(|name| crate::coverage::uses_item(expr, name))
            {
                dependent = true;
                break;
            }
            if self.coverage_multi_matches(&[Some(expr.clone())], &[], unit)? {
                return Ok(Some(BTreeSet::new()));
            }
        }
        if !dependent {
            return Ok(None);
        }
        let basics: Vec<_> = self.coverage[entry].groups[group]
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| (index, item.clone()))
            .collect();
        let mut axes = Vec::new();
        let inputs: Vec<_> = if transition {
            vec![
                (format!("prev_{}", sources[0]), sources[0].clone()),
                (sources[0].clone(), sources[0].clone()),
            ]
        } else {
            sources
                .iter()
                .map(|source| (source.clone(), source.clone()))
                .collect()
        };
        if inputs
            .iter()
            .any(|(_, source)| !basics.iter().any(|(_, item)| item.name == *source))
        {
            return Err(self.error(
                "E0402",
                "derived predicate classification over composite sources is not implemented (14.4-14.5)",
                span,
            ));
        }
        for (binding, source) in inputs {
            let Some((item_index, item)) = basics.iter().find(|(_, item)| item.name == source)
            else {
                return Err(self.error("E0402", "derived predicate classification over composite sources is not implemented (14.4-14.5)", span));
            };
            if item.buckets.is_empty() {
                return Ok(None);
            } // ungradeable: point filtering only
            let prototype = match &item.enum_domain {
                Some(domain) => domain.value_at(0),
                None if item.buckets[0].real_bounds().is_some() => Some(Value::Real(0.0)),
                None => self.coverage_basic_prototype(entry, group, &source),
            };
            let Some(prototype) = prototype else {
                return Err(self.error(
                    "E0402",
                    "derived predicate buckets require known scalar source types (14.4-14.5)",
                    span,
                ));
            };
            let buckets = item
                .buckets
                .iter()
                .enumerate()
                .filter(|(bucket, data)| {
                    !masks
                        .get(&(*item_index, *bucket))
                        .copied()
                        .unwrap_or(data.excluded)
                })
                .map(|(bucket, data)| {
                    let (lo, hi) = data.effect_bounds();
                    (bucket, lo, hi)
                })
                .collect();
            axes.push(CoverageAxis {
                binding,
                source,
                prototype,
                enum_domain: item.enum_domain.clone(),
                options: item.options.clone(),
                buckets,
            });
        }
        if axes.iter().any(|axis| axis.buckets.is_empty()) {
            return Ok(Some(BTreeSet::new()));
        }
        let mut budget = 65_536usize;
        let envelope: Vec<_> = axes
            .iter()
            .map(|axis| {
                (
                    axis.buckets
                        .iter()
                        .map(|(_, lo, _)| *lo)
                        .min()
                        .expect("nonempty source buckets"),
                    axis.buckets
                        .iter()
                        .map(|(_, _, hi)| *hi)
                        .max()
                        .expect("nonempty source buckets"),
                )
            })
            .collect();
        self.spend_coverage_domain_work(&mut budget, axes.len(), span)?;
        match self.coverage_region_proof(&axes, &envelope, &expressions, unit)? {
            Some(true) => return Ok(None),
            Some(false) => return Ok(Some(BTreeSet::new())),
            None => {}
        }
        let limits: Vec<_> = axes.iter().map(|axis| axis.buckets.len()).collect();
        let mut coordinates = vec![0; axes.len()];
        let mut allowed = BTreeSet::new();
        loop {
            let ranges = axes
                .iter()
                .zip(&coordinates)
                .map(|(axis, index)| {
                    let (_, lo, hi) = axis.buckets[*index];
                    (lo, hi)
                })
                .collect();
            if self.coverage_region_witness(&axes, ranges, &expressions, unit, &mut budget, span)? {
                allowed.insert(
                    axes.iter()
                        .zip(&coordinates)
                        .map(|(axis, index)| axis.buckets[*index].0)
                        .collect(),
                );
            }
            if !next_coverage_indices(&mut coordinates, &limits) {
                break;
            }
        }
        Ok(Some(allowed))
    }

    fn refresh_coverage_group_effects(
        &mut self,
        entry: usize,
        group: usize,
    ) -> Result<(), ExecError> {
        let unit = self.coverage[entry].groups[group].unit_owner;
        let items: Vec<_> = self.coverage[entry].groups[group]
            .items
            .iter()
            .map(|item| {
                (
                    item.name.clone(),
                    item.options.clone(),
                    item.buckets
                        .iter()
                        .map(crate::coverage::CoverBucket::effect_bounds)
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        // Commit masks only after the entire group has been classified. A
        // failing predicate must not leave a partially updated denominator.
        let mut masks = Vec::new();
        for (item_index, (name, options, domains)) in items.into_iter().enumerate() {
            let effects = [
                options.ignore,
                options.instance_ignore,
                options.illegal,
                options.instance_illegal,
            ];
            if effects.iter().all(Option::is_none) || domains.is_empty() {
                continue;
            }
            let span = self
                .coverage_basic_declaration(entry, group, &name)
                .map_or(origin_span(), |item| item.span);
            let mut budget = 65_536usize;
            if let Some(enum_domain) = self.coverage[entry].groups[group].items[item_index]
                .enum_domain
                .clone()
            {
                for (bucket, (low, high)) in domains.into_iter().enumerate() {
                    let mut excluded = true;
                    for ordinal in low..=high {
                        budget = budget.checked_sub(1).ok_or_else(|| {
                            self.error(
                            "E0402",
                            "enumeral coverage classification exceeds the 65536 value limit (14.3)",
                            span,
                        )
                        })?;
                        let value = enum_domain.value_at(ordinal).ok_or_else(|| {
                            self.error(
                                "E0402",
                                "enumeral coverage ordinal out of range (14.3)",
                                span,
                            )
                        })?;
                        excluded &= self.coverage_effect_matches(&effects, &name, &value, unit)?;
                    }
                    masks.push((item_index, bucket, excluded));
                }
                continue;
            }
            let is_real = self.coverage[entry].groups[group].items[item_index].buckets[0]
                .real_bounds()
                .is_some();
            let prototype = if is_real {
                Some(Value::Real(0.0))
            } else {
                self.coverage_basic_prototype(entry, group, &name)
            };
            let Some(prototype) = prototype else {
                return Err(self.error(
                    "E0402",
                    "coverage bucket effects require a known integral or Boolean item type (14.3)",
                    span,
                ));
            };
            for (bucket, domain) in domains.into_iter().enumerate() {
                let mut excluded = Vec::new();
                for expr in effects.iter().flatten() {
                    // Match the observation path's short circuit: later
                    // predicates are irrelevant for already excluded values.
                    for remaining in complement_interval_set(&excluded, domain) {
                        let mut evaluate = |expr: &Expr, candidate| {
                            self.coverage_effect_value(expr, &name, &prototype, candidate, unit)
                                .map_err(ExecError::into_diagnostic)
                        };
                        let matching = crate::coverage::effect_intervals(
                            expr,
                            &name,
                            remaining,
                            &prototype,
                            &mut budget,
                            &mut evaluate,
                        )?;
                        excluded = union_interval_sets(&excluded, &matching);
                    }
                }
                masks.push((
                    item_index,
                    bucket,
                    complement_interval_set(&excluded, domain).is_empty(),
                ));
            }
        }
        let prospective: BTreeMap<_, _> = masks
            .iter()
            .map(|(item, bucket, excluded)| ((*item, *bucket), *excluded))
            .collect();
        let mut derived_masks = Vec::new();
        for index in 0..self.coverage[entry].groups[group].derived.len() {
            derived_masks.push(self.classify_derived_effects(entry, group, index, &prospective)?);
        }
        for (item, bucket, excluded) in masks {
            self.coverage[entry].groups[group].items[item].buckets[bucket].excluded = excluded;
        }
        for (item, allowed) in self.coverage[entry].groups[group]
            .derived
            .iter_mut()
            .zip(derived_masks)
        {
            item.allowed = allowed;
        }
        self.coverage[entry].groups[group].refresh_derived();
        Ok(())
    }

    fn refresh_coverage_effects(&mut self) {
        if !self.coverage_was_enabled {
            return;
        }
        let groups: Vec<_> = self
            .coverage
            .iter()
            .enumerate()
            .flat_map(|(entry, data)| {
                data.groups
                    .iter()
                    .enumerate()
                    .filter(|(_, group)| group.is_reported())
                    .map(move |(group, _)| (entry, group))
            })
            .collect();
        for (entry, group) in groups {
            if let Err(diagnostic) = self.refresh_coverage_group_effects(entry, group)
                && !self.pending_diagnostics.contains(&diagnostic)
            {
                self.pending_diagnostics.push(diagnostic);
            }
        }
    }

    fn report_coverage_illegal(&mut self, message: String) {
        if self.coverage_config.check_illegal_immediately {
            self.dut_errors += 1;
            self.output.push_str(&format!("dut_error: {message}\n"));
        } else {
            self.coverage_illegal_pending.push(message);
        }
    }

    fn flush_coverage_illegal(&mut self) {
        for message in std::mem::take(&mut self.coverage_illegal_pending) {
            self.dut_errors += 1;
            self.output.push_str(&format!("dut_error: {message}\n"));
        }
    }

    fn prepare_coverage_instances(&mut self, refresh_visibility: bool) {
        if !self.coverage_was_enabled {
            return;
        }
        let Some(root) = self
            .instances
            .iter()
            .position(|instance| instance.type_name == "sys")
        else {
            return;
        };
        let paths = self.walk_instance_tree(root);
        let mut plans = Vec::new();
        for (entry_index, entry) in self.coverage.iter().enumerate() {
            for (group_index, group) in entry.groups.iter().enumerate() {
                if group.unit_owner.is_some() {
                    continue;
                }
                let Some(scope) = &group.options.unit_scope else {
                    continue;
                };
                for path in &paths {
                    let owner = path
                        .last()
                        .expect("instance walk path is nonempty")
                        .instance;
                    if self
                        .types
                        .iter()
                        .find(|ty| ty.name == entry.type_name)
                        .is_some_and(|ty| self.instance_carries_type(owner, ty))
                        && let Some((unit, label)) = self.coverage_unit_on_path(path, scope)
                    {
                        plans.push((entry_index, group_index, owner, unit, label));
                    }
                }
            }
        }
        let mut refreshed = BTreeSet::new();
        for (entry, base, owner, unit, path) in plans {
            if !refreshed.insert((entry, base, unit)) {
                continue;
            }
            let index = self.ensure_coverage_instance(entry, base, unit, path);
            if !refresh_visibility {
                continue;
            }
            let options = self.coverage[entry].groups[base].options.clone();
            let items: Vec<_> = self.coverage[entry].groups[base]
                .items
                .iter()
                .map(|item| item.options.clone())
                .collect();
            let hidden = match &options.instance_no_collect {
                Some(expr) => match self.coverage_boolean(expr, owner, Some(unit), entry) {
                    Ok(value) => value,
                    Err(diagnostic) => {
                        self.pending_diagnostics.push(diagnostic);
                        true
                    }
                },
                None => false,
            };
            self.coverage[entry].groups[index].options.hidden = options.hidden || hidden;
            let derived: Vec<_> = self.coverage[entry].groups[base]
                .derived
                .iter()
                .map(|item| item.options.clone())
                .collect();
            for (item_index, item) in derived.iter().enumerate() {
                let hidden = match &item.instance_no_collect {
                    Some(expr) => match self.coverage_boolean(expr, owner, Some(unit), entry) {
                        Ok(value) => value,
                        Err(diagnostic) => {
                            self.pending_diagnostics.push(diagnostic);
                            true
                        }
                    },
                    None => false,
                };
                self.coverage[entry].groups[index].derived[item_index]
                    .options
                    .hidden = item.hidden || hidden;
            }
            for (item_index, item) in items.iter().enumerate() {
                let hidden = match &item.instance_no_collect {
                    Some(expr) => match self.coverage_boolean(expr, owner, Some(unit), entry) {
                        Ok(value) => value,
                        Err(diagnostic) => {
                            self.pending_diagnostics.push(diagnostic);
                            true
                        }
                    },
                    None => false,
                };
                self.coverage[entry].groups[index].items[item_index]
                    .options
                    .hidden = item.hidden || hidden;
            }
        }
    }

    fn ensure_coverage_instance(
        &mut self,
        entry: usize,
        base: usize,
        unit: usize,
        path: String,
    ) -> usize {
        let name = self.coverage[entry].groups[base].name.clone();
        let index = if let Some(index) = self.coverage[entry]
            .groups
            .iter()
            .position(|group| group.name == name && group.unit_owner == Some(unit))
        {
            index
        } else {
            let mut group = self.coverage[entry].groups[base].clone();
            group.unit_owner = Some(unit);
            self.coverage[entry].groups.push(group);
            self.coverage[entry].groups.len() - 1
        };
        // Counts follow the physical unit. The path is its current
        // display label and may change after rebinding an alias.
        self.coverage[entry].groups[index].unit_instance = Some(path);
        index
    }

    fn prepare_derived_item(&mut self, entry: usize, group: usize, owner: usize, index: usize) {
        let options = self.coverage[entry].groups[group].derived[index]
            .options
            .clone();
        let mut collect = match options.when {
            Some(expr) => match self.coverage_boolean(&expr, owner, None, entry) {
                Ok(value) => value,
                Err(diagnostic) => {
                    self.pending_diagnostics.push(diagnostic);
                    false
                }
            },
            None => true,
        };
        if collect
            && let Some(bindings) = self.coverage[entry].groups[group].derived_bindings(index)
        {
            let unit = self.coverage[entry].groups[group].unit_owner;
            match self.coverage_multi_matches(
                &[options.ignore, options.instance_ignore],
                &bindings,
                unit,
            ) {
                Ok(true) => collect = false,
                Err(diagnostic) => {
                    self.pending_diagnostics.push(diagnostic);
                    collect = false;
                }
                Ok(false) => match self.coverage_multi_matches(
                    &[options.illegal, options.instance_illegal],
                    &bindings,
                    unit,
                ) {
                    Ok(true) => {
                        let data = &self.coverage[entry];
                        let group = &data.groups[group];
                        let suffix = group
                            .unit_instance
                            .as_ref()
                            .map_or(String::new(), |path| format!("@{path}"));
                        let values = bindings
                            .iter()
                            .map(|(name, value)| format!("{name}={}", self.format_value(value)))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let message = format!(
                            "illegal derived coverage value ({values}) in '{}.{}.{}{suffix}'",
                            data.type_name, group.name, group.derived[index].name
                        );
                        self.report_coverage_illegal(message);
                        collect = false;
                    }
                    Ok(false) => {}
                    Err(diagnostic) => {
                        self.pending_diagnostics.push(diagnostic);
                        collect = false;
                    }
                },
            }
        }
        self.coverage[entry].groups[group].derived[index].collect = collect;
    }

    fn sample_transition_graph(&mut self, entry: usize, group: usize, owner: usize, source: &str) {
        let mut pending: BTreeSet<_> = self.coverage[entry].groups[group]
            .transitions_from(source)
            .into_iter()
            .collect();
        let mut seen = BTreeSet::new();
        while let Some(index) = pending.pop_first() {
            if !seen.insert(index) {
                continue;
            }
            self.prepare_derived_item(entry, group, owner, index);
            if let Some(name) = self.coverage[entry].groups[group].record_transition(index) {
                pending.extend(self.coverage[entry].groups[group].transitions_from(&name));
            }
        }
    }

    fn sample_group_on_instance(
        &mut self,
        entry_index: usize,
        mut group_index: usize,
        owner: usize,
        span: crate::ast::Span,
    ) {
        if !self.coverage_config.mode {
            return;
        }
        let settings = self.coverage[entry_index].groups[group_index]
            .options
            .clone();
        if let Some(scope) = &settings.unit_scope {
            let Some((unit, path)) = self.coverage_unit_for(owner, scope) else {
                self.pending_diagnostics.push(self.error(
                    "E0402",
                    format!("coverage owner has no containing unit of type '{scope}' (14.2)"),
                    span,
                ));
                return;
            };
            group_index = self.ensure_coverage_instance(entry_index, group_index, unit, path);
        }
        if let Some(expr) = &settings.when {
            match self.coverage_boolean(expr, owner, None, entry_index) {
                Ok(true) => {}
                Ok(false) => return,
                Err(diagnostic) => {
                    self.pending_diagnostics.push(diagnostic);
                    return;
                }
            }
        }
        if let Err(diagnostic) = self.refresh_coverage_group_effects(entry_index, group_index) {
            if !self.pending_diagnostics.contains(&diagnostic) {
                self.pending_diagnostics.push(diagnostic);
            }
            return;
        }
        let unit = self.coverage[entry_index].groups[group_index].unit_owner;
        let type_name = self.coverage[entry_index].type_name.clone();
        let group_name = self.coverage[entry_index].groups[group_index].name.clone();
        let sources: Vec<_> = self
            .types
            .iter()
            .find(|ty| ty.name == type_name)
            .into_iter()
            .flat_map(|ty| &ty.covers)
            .filter(|group| group.name == group_name)
            .flat_map(|group| &group.items)
            .filter(|item| item.kind == crate::ast::CoverItemKind::Item)
            .map(|item| (item.names[0].0.clone(), item.expr.clone()))
            .collect();
        let items: Vec<_> = self.coverage[entry_index].groups[group_index]
            .items
            .iter()
            .map(|item| {
                let real = item
                    .buckets
                    .first()
                    .is_some_and(|bucket| bucket.real_bounds().is_some());
                (item.name.clone(), item.options.clone(), real)
            })
            .collect();
        self.coverage[entry_index].groups[group_index].begin_sample();
        let mut frame = Frame {
            method_owner: Some(type_name.clone()),
            ..Frame::default()
        };
        for (name, options, real) in items {
            if let Some(expr) = &options.when {
                match self.coverage_boolean(expr, owner, None, entry_index) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(diagnostic) => {
                        self.pending_diagnostics.push(diagnostic);
                        continue;
                    }
                }
            }
            let Some((_, expr)) = sources.iter().find(|(source, _)| *source == name) else {
                continue;
            };
            let value = match expr {
                Some(expr) => self.eval_coverage_expression(expr, &mut frame, Some(owner)),
                None => self
                    .read_instance_field(owner, Some(&type_name), &name)
                    .and_then(|value| {
                        value.ok_or_else(|| {
                            self.error("E0401", format!("unknown coverage field '{name}'"), span)
                        })
                    }),
            };
            match value {
                Ok(value) => {
                    let value = match value {
                        Value::Int(number) if real => Value::Real(number as f64),
                        value => value,
                    };
                    match self.coverage_effect_matches(
                        &[options.ignore, options.instance_ignore],
                        &name,
                        &value,
                        unit,
                    ) {
                        Ok(true) => continue,
                        Ok(false) => {}
                        Err(diagnostic) => {
                            self.pending_diagnostics.push(diagnostic);
                            continue;
                        }
                    }
                    match self.coverage_effect_matches(
                        &[options.illegal, options.instance_illegal],
                        &name,
                        &value,
                        unit,
                    ) {
                        Ok(true) => {
                            let path = self.coverage[entry_index].groups[group_index]
                                .unit_instance
                                .as_ref()
                                .map_or(String::new(), |path| format!("@{path}"));
                            self.report_coverage_illegal(format!("illegal coverage value {} in '{type_name}.{group_name}.{name}{path}'", self.format_value(&value)));
                            continue;
                        }
                        Ok(false) => {
                            self.coverage[entry_index].groups[group_index]
                                .sample_basic(&name, &value);
                            self.sample_transition_graph(entry_index, group_index, owner, &name);
                        }
                        Err(diagnostic) => self.pending_diagnostics.push(diagnostic),
                    }
                }
                Err(diagnostic) => self.pending_diagnostics.push(diagnostic),
            }
        }
        for index in 0..self.coverage[entry_index].groups[group_index].derived.len() {
            if self.coverage[entry_index].groups[group_index].derived[index].kind
                != crate::ast::CoverItemKind::Cross
            {
                continue;
            }
            self.prepare_derived_item(entry_index, group_index, owner, index);
            if let Some(name) = self.coverage[entry_index].groups[group_index].record_cross(index) {
                self.sample_transition_graph(entry_index, group_index, owner, &name);
            }
        }
        self.coverage[entry_index].groups[group_index].refresh_derived();
    }

    /// Whether the running statement may suspend to the scheduler: a
    /// coroutine turn, not inside an atomic callback/observation region
    /// (`on` blocks and check failure actions included; the
    /// [`AtomicBoundary`] regions reject waits outright with `E0425` — 13.2.2
    /// delimits atomic fragments at the synchronization actions, and
    /// these regions keep the conservative run-to-completion model of
    /// v1; `on` bodies may not contain time-consuming actions at all,
    /// 11.3). Every compound the walk descends into records its child
    /// on the context stack, so outside those regions the resume path
    /// reaches any statement.
    fn suspend_eligible(&self) -> bool {
        self.tracing && self.atomic_depth == 0
    }

    /// Raise a suspension for the scheduler (13.2.2): the turn's walk
    /// stack becomes the resume path. `skip_resume` resumes after this
    /// statement (a consumed numeric wait or bare sync — the first
    /// action following the synchronization action); otherwise the
    /// statement re-executes next turn (a temporal wait, re-evaluated
    /// against the grown log).
    fn suspend_here(
        &mut self,
        frame: &Frame,
        span: crate::ast::Span,
        skip_resume: bool,
        eligible_at_cycle: u64,
        temporal: bool,
        wait_start: Option<usize>,
    ) -> Result<Flow, ExecError> {
        let mut path = self.exec_context.clone();
        if skip_resume && let Some(last) = path.last_mut() {
            last.index += 1;
            // The continuation belongs to the following statement, even if
            // this synchronization action first resumed a value call.
            last.child = None;
        }
        self.pending_suspension = Some(PendingSuspension {
            path,
            frame: frame.clone(),
            eligible_at_cycle,
            wake_event: None,
            temporal,
            span,
            wait_start,
            wake_sync: self.pending_wake_sync.take(),
        });
        Ok(Flow::Suspend)
    }

    /// A temporal wait (13.2.4): in a coroutine turn, 13.2.2(b) —
    /// evaluate the TE once; on success resume immediately, otherwise
    /// suspend until the next sampling occurrence, when the statement
    /// re-executes against the grown log. Propositions and repeat
    /// bounds are sampled at each check and stored in that wait's
    /// context; earlier states retain their earlier values. In atomic
    /// regions and non-scheduled contexts the wait spins inline,
    /// advancing one cycle at a time under the budget; a wait
    /// unsatisfied for TEMPORAL_WAIT_CYCLES cycles there reports
    /// `E0409` (the scheduler applies the same guard to suspends).
    fn temporal_wait(
        &mut self,
        te: &crate::ast::TemporalExpr,
        span: crate::ast::Span,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Flow, ExecError> {
        self.reject_boundary_suspension("a temporal 'wait'/'sync'", span)?;
        let start = self.resume_wait_start.take().unwrap_or(self.cycle as usize);
        let key = (self.current_coroutine_id, span.0.byte, start, me);
        let context = *self.temporal_wait_contexts.entry(key).or_insert_with(|| {
            let context = self.next_temporal_context;
            self.next_temporal_context += 1;
            context
        });
        let bound = if let Some(sampling) = self.temporal_wait_sampling.get(&context) {
            sampling.te.clone()
        } else {
            match self.bind_temporal_events(te, frame, me) {
                Ok(te) => te,
                Err(error) => {
                    self.temporal_wait_contexts.remove(&key);
                    return Err(error);
                }
            }
        };
        self.temporal_wait_sampling
            .entry(context)
            .and_modify(|sampling| {
                sampling.frame = frame.clone();
            })
            .or_insert_with(|| TemporalWaitSampling {
                te: bound.clone(),
                frame: frame.clone(),
                me,
                observed: 0,
            });
        let result = self.temporal_wait_in_context(&bound, span, frame, me, (start, context));
        if !matches!(result, Ok(Flow::Suspend)) {
            self.temporal_wait_contexts.remove(&key);
            self.temporal_wait_sampling.remove(&context);
            self.temporal_edges
                .retain(|history| history.context != context);
        }
        result
    }

    /// Only the previous in-progress state and newly appended states
    /// can have gained a match since the last check. Preserve a match
    /// that occurred after the waiter's turn, without rescanning every
    /// old prefix on every scheduler turn.
    fn temporal_wait_succeeded(
        &mut self,
        te: &crate::ast::TemporalExpr,
        start: usize,
        context: u64,
    ) -> Result<bool, crate::temporal::EvalError> {
        let observed = self
            .temporal_wait_sampling
            .get(&context)
            .map_or(0, |sampling| sampling.observed);
        let states = &self.temporal_log[start..];
        let callbacks = historical_temporal_callbacks(context);
        for end in observed.saturating_sub(1)..states.len() {
            if crate::temporal::succeeds(te, &states[..=end], &callbacks)? {
                return Ok(true);
            }
        }
        if let Some(sampling) = self.temporal_wait_sampling.get_mut(&context) {
            sampling.observed = states.len();
        }
        Ok(false)
    }

    fn retire_temporal_waits(&mut self, coroutine: u64) {
        let contexts: Vec<_> = self
            .temporal_wait_contexts
            .iter()
            .filter(|(key, _)| key.0 == Some(coroutine))
            .map(|(_, context)| *context)
            .collect();
        self.temporal_wait_contexts
            .retain(|key, _| key.0 != Some(coroutine));
        for context in contexts {
            self.temporal_wait_sampling.remove(&context);
            self.temporal_edges
                .retain(|history| history.context != context);
        }
    }

    fn temporal_wait_in_context(
        &mut self,
        te: &crate::ast::TemporalExpr,
        span: crate::ast::Span,
        frame: &mut Frame,
        me: Option<usize>,
        sampling: (usize, u64),
    ) -> Result<Flow, ExecError> {
        let (start, context) = sampling;
        self.pad_log();
        if self.suspend_eligible() {
            self.sample_temporal_values(te, frame, me, context);
            match self.temporal_wait_succeeded(te, start, context) {
                Ok(true) => return Ok(Flow::Normal),
                Ok(false) => {
                    return self.suspend_here(
                        frame,
                        span,
                        false,
                        self.cycle + 1,
                        true,
                        Some(start),
                    );
                }
                Err(err) => {
                    return Err(self.error(
                        "E0402",
                        format!("temporal wait cannot be evaluated: {err:?}"),
                        span,
                    ));
                }
            }
        }
        let mut waited = 0u64;
        loop {
            self.sample_temporal_values(te, frame, me, context);
            match self.temporal_wait_succeeded(te, start, context) {
                Ok(true) => return Ok(Flow::Normal),
                Ok(false) => {}
                Err(err) => {
                    return Err(self.error(
                        "E0402",
                        format!("temporal wait cannot be evaluated: {err:?}"),
                        span,
                    ));
                }
            }
            if self.wait_budget == 0 || waited >= TEMPORAL_WAIT_CYCLES {
                return Err(self.error(
                    "E0409",
                    format!(
                        "cycle budget exceeded at cycle {} (temporal wait unsatisfied after {waited} cycles)",
                        self.cycle
                    ),
                    span,
                ));
            }
            self.wait_budget -= 1;
            waited += 1;
            self.advance_temporal_cycles(1);
        }
    }

    /// 5.10.5 and 5.10.6 reflect the legal interval or the complete
    /// interval of the underlying representation, respectively.
    fn reflected_type_range(&self, ty: &TypeExpr, full: bool) -> Result<(i128, i128), ExecError> {
        self.type_value_range_at(ty, full, 0).ok_or_else(|| {
            self.error(
                "E0402",
                format!(
                    "set_of_values cannot reflect the value range of '{}'",
                    ty.render()
                ),
                ty.span(),
            )
        })
    }

    fn type_value_range_at(&self, ty: &TypeExpr, full: bool, depth: usize) -> Option<(i128, i128)> {
        if depth > 64 {
            return None;
        }
        match ty {
            TypeExpr::Scalar { base, width, .. } => scalar_range(*base, width),
            TypeExpr::Named { name, .. } => {
                let types: &[crate::elab::ElaboratedType] = self.types;
                let declared = types.iter().find(|t| t.name == *name)?;
                if !declared.enumerals.is_empty() {
                    // An enumeral type's legal values are the
                    // enumerands' indices.
                    return Some((0, declared.enumerals.len() as i128 - 1));
                }
                let range =
                    self.type_value_range_at(declared.underlying.as_ref()?, full, depth + 1)?;
                if !full && let Some(bounds) = self.subtype_ranges.get(name) {
                    let (low, high) = (*bounds)?;
                    return (range.0 <= low && low <= high && high <= range.1)
                        .then_some((low, high));
                }
                Some(range)
            }
            TypeExpr::InlineEnum { names, .. } => {
                if names.is_empty() {
                    None
                } else {
                    Some((0, names.len() as i128 - 1))
                }
            }
            _ => None,
        }
    }

    /// The set pseudo-methods (28.5) on a set value: queries
    /// (`size`/`uint_size`/`min`/`uint_min`/`int_min`/`max`/`uint_max`/
    /// `int_max` and their `_is_*` guards), the algebra
    /// (`union`/`intersect`/`diff`), and `to_string`. `None` when the
    /// name is not a set pseudo-method (the caller reports its own
    /// error).
    fn call_set_pseudo_method(
        &mut self,
        intervals: &[(i128, i128)],
        name: &str,
        args: &[Value],
        span: crate::ast::Span,
    ) -> Option<Result<Value, ExecError>> {
        let set = Value::Set(intervals.to_vec());
        let result = match name {
            "size" | "uint_size" => {
                // 28.5.4/28.5.5: the number of elements in the set.
                let size: i128 = intervals.iter().map(|(lo, hi)| hi - lo + 1).sum();
                Ok(Value::Int(size))
            }
            "size_is_uint" => {
                let size: i128 = intervals.iter().map(|(lo, hi)| hi - lo + 1).sum();
                Ok(Value::Bool((0..=MAX_UINT_VALUE).contains(&size)))
            }
            "min" | "uint_min" | "int_min" => {
                // 28.5.7-28.5.10: the bottom boundary; empty is an
                // error (the prose's exception).
                match intervals.first() {
                    Some((lo, _)) => Ok(Value::Int(*lo)),
                    None => Err(self.error("E0402", "min of an empty set", span)),
                }
            }
            "max" | "uint_max" | "int_max" => match intervals.last() {
                Some((_, hi)) => Ok(Value::Int(*hi)),
                None => Err(self.error("E0402", "max of an empty set", span)),
            },
            "min_is_uint" => match intervals.first() {
                Some((lo, _)) => Ok(Value::Bool((0..=MAX_UINT_VALUE).contains(lo))),
                None => Err(self.error("E0402", "min of an empty set", span)),
            },
            "union" => {
                let Some(Value::Set(other)) = args.first() else {
                    return Some(Err(self.error(
                        "E0402",
                        "union expects a set argument",
                        span,
                    )));
                };
                Ok(union_sets(intervals, other))
            }
            "intersect" => {
                let Some(Value::Set(other)) = args.first() else {
                    return Some(Err(self.error(
                        "E0402",
                        "intersect expects a set argument",
                        span,
                    )));
                };
                Ok(intersect_sets(intervals, other))
            }
            "diff" => {
                let Some(Value::Set(other)) = args.first() else {
                    return Some(Err(self.error(
                        "E0402",
                        "diff expects a set argument",
                        span,
                    )));
                };
                Ok(diff_sets(intervals, other))
            }
            "to_string" => Ok(Value::Str(self.format_value(&set))),
            _ => return None,
        };
        Some(result)
    }

    /// Clause 27.7 queries for scalar keys and non-null struct references.
    fn query_keyed_list(
        &mut self,
        name: &str,
        receiver_type: Option<TypeExpr>,
        items: &[Value],
        args: &[Value],
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let [searched] = args else {
            return Err(self.error("E0402", format!("{name}() expects one key"), span));
        };
        let Some(TypeExpr::List {
            element,
            key: Some(key),
            ..
        }) = receiver_type.and_then(|ty| self.resolved_hint_type(&ty, 0))
        else {
            return Err(self.error(
                "E0402",
                format!("{name}() requires a declared keyed list"),
                span,
            ));
        };

        let mut fields = Vec::new();
        let mut part = key.as_ref();
        loop {
            match part {
                Expr::Paren { expr, .. } => part = expr,
                Expr::MemberAccess { object, name, .. } => {
                    fields.push(name.as_str());
                    part = object;
                }
                Expr::Ident { name, .. } => {
                    if name != "it" {
                        fields.push(name);
                    }
                    break;
                }
                _ => {
                    return Err(self.error(
                        "E0402",
                        format!("{name}() requires an item or field key"),
                        key.span(),
                    ));
                }
            }
        }

        let is_supported_key = |value: &Value| {
            matches!(
                value,
                Value::Bool(_)
                    | Value::Int(_)
                    | Value::Real(_)
                    | Value::Str(_)
                    | Value::Enum { .. }
                    | Value::Object(_)
            )
        };
        if !is_supported_key(searched) {
            return Err(self.error(
                "E0402",
                format!("{name}() expects a scalar key or struct reference"),
                span,
            ));
        }
        // Duplicate keys resolve to the item with the highest current index.
        for (position, item) in items.iter().enumerate().rev() {
            let mut candidate = item;
            for field in fields.iter().rev() {
                let Value::Object(index) = candidate else {
                    return Err(self.error(
                        "E0402",
                        "key field requires a struct item",
                        key.span(),
                    ));
                };
                candidate = self.instances[*index].get(field).ok_or_else(|| {
                    self.error("E0401", format!("unknown key field '{field}'"), key.span())
                })?;
            }
            if !is_supported_key(candidate) {
                return Err(self.error(
                    "E0402",
                    format!("{name}() requires scalar or struct reference keys"),
                    key.span(),
                ));
            }
            if values_equal(candidate, searched) {
                return Ok(match name {
                    "key_exists" => Value::Bool(true),
                    "key_index" => Value::Int(position as i128),
                    _ => item.clone(),
                });
            }
        }
        Ok(match name {
            "key_exists" => Value::Bool(false),
            "key_index" => Value::Int(UNDEF),
            _ => self.method_result_default(Some(&element)),
        })
    }

    /// Clause 27.6.1: compute the raw CRC-8 over a window measured in bytes.
    fn list_crc8(
        &self,
        list: &ListValue,
        receiver_type: Option<TypeExpr>,
        args: &[Value],
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let [Value::Int(from), Value::Int(count)] = args else {
            return Err(self.error("E0402", "crc_8() expects a byte offset and count", span));
        };
        let element = receiver_type
            .and_then(|ty| match self.resolved_hint_type(&ty, 0)? {
                TypeExpr::List { element, .. } => Some(*element),
                _ => None,
            })
            .or_else(|| {
                list.element
                    .as_deref()
                    .and_then(crate::parser::parse_type_text)
            })
            .and_then(|ty| self.resolved_hint_type(&ty, 0));
        let encoding = match element {
            Some(TypeExpr::Scalar {
                base: ScalarBase::Bit,
                ..
            }) => Some(crate::crc::Encoding::Bits),
            Some(TypeExpr::Scalar {
                base: ScalarBase::Byte,
                ..
            }) => Some(crate::crc::Encoding::Bytes),
            Some(TypeExpr::Scalar {
                base: ScalarBase::Uint,
                width,
                ..
            }) => match width_bits(&width, 32) {
                1 => Some(crate::crc::Encoding::Bits),
                8 => Some(crate::crc::Encoding::Bytes),
                _ => None,
            },
            _ => None,
        }
        .ok_or_else(|| self.error("E0402", "crc_8() requires a list of bits or bytes", span))?;

        crate::crc::checksum_window(
            &list.items.borrow(),
            encoding,
            *from,
            *count,
            |item| match item {
                Value::Int(value) => u8::try_from(*value).ok(),
                _ => None,
            },
            crate::crc::CRC8,
        )
        .map(Value::Int)
        .map_err(|error| match error {
            crate::crc::WindowError::OutOfRange { byte_len } => self.error(
                "E0404",
                format!("crc_8() byte window is out of range (size {byte_len})"),
                span,
            ),
            crate::crc::WindowError::InvalidItem => {
                self.error("E0402", "crc_8() encountered an invalid bit or byte", span)
            }
        })
    }

    fn list_argument_is_row(&self, receiver: &ListValue, argument: &ListValue) -> bool {
        let depth = |list: &ListValue| {
            let mut element = list
                .element
                .as_deref()
                .and_then(crate::parser::parse_type_text);
            let mut depth = 0;
            for _ in 0..MAX_VALUE_DEPTH {
                let Some(TypeExpr::List { element: inner, .. }) = element
                    .as_ref()
                    .and_then(|ty| self.resolved_hint_type(ty, 0))
                else {
                    break;
                };
                depth += 1;
                element = Some(*inner);
            }
            depth
        };
        let outer_rows = depth(receiver);
        outer_rows != 0 && (depth(argument) + 1 == outer_rows || argument.element.is_none())
    }

    /// The clause 27 list pseudo-methods, dispatched on a `Value::List`
    /// receiver. Pseudo-methods are macros, not struct methods (27.1) —
    /// they attach to any list expression. A modifying one mutates the
    /// receiver's shared list object in place through its handle
    /// ([`ListValue::items`]), so every alias of the object sees the
    /// change; `items` is a snapshot the caller took for the read-only
    /// arithmetic. `None` when the name is not one of this subset (the
    /// caller reports `E0405`).
    ///
    /// The methods taking a per-item expression (`apply`, `sort`, `all`,
    /// `has`, ...) cannot pass through this value-only dispatch — see the
    /// documented gaps in the module docs.
    fn call_list_pseudo_method(
        &mut self,
        list: &ListValue,
        items: &[Value],
        name: &str,
        args: &[Value],
        span: crate::ast::Span,
    ) -> Option<Result<Value, ExecError>> {
        let result = match (name, args) {
            // 27.4.22 size(): the number of items in the list.
            ("size", []) => Ok(Value::Int(items.len() as i128)),
            // 27.4.12 is_empty(): TRUE when the list has no items.
            ("is_empty", []) => Ok(Value::Bool(items.is_empty())),
            // 27.4.5 exists(): TRUE when an item with the given index
            // number exists in the list, FALSE when the index does not.
            ("exists", [Value::Int(index)]) => {
                Ok(Value::Bool((0..items.len() as i128).contains(index)))
            }
            ("exists", _) => Err(self.error("E0402", "exists() expects an integer index", span)),
            // 27.4.9: select each requested index in argument order.
            ("get_indices", [Value::List(indexes)]) => indexes
                .items
                .borrow()
                .iter()
                .map(|index| {
                    let Value::Int(index) = index else {
                        return Err(self.error(
                            "E0402",
                            "get_indices() expects integer indexes",
                            span,
                        ));
                    };
                    self.list_index_position(items, *index, span)
                        .map(|position| items[position].clone())
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|selected| {
                    Value::List(ListValue {
                        items: Rc::new(RefCell::new(selected)),
                        element: list.element.clone(),
                    })
                }),
            ("get_indices", _) => {
                Err(self.error("E0402", "get_indices() expects one list of indexes", span))
            }
            // 27.4.3 copy(): a copy of the list — the list case of
            // exp.copy() (28.5.1). A fresh list object mints a new handle
            // (a `list_ptr==` mismatch, 4.11.4); struct items stay shared
            // by instance index.
            ("copy", []) => Ok(Value::List(ListValue {
                items: Rc::new(RefCell::new(items.to_vec())),
                element: list.element.clone(),
            })),
            ("flatten", []) => {
                fn append_leaves(items: &[Value], output: &mut Vec<Value>, depth: usize) -> bool {
                    if depth > MAX_VALUE_DEPTH {
                        return false;
                    }
                    for item in items {
                        if let Value::List(inner) = item {
                            if !append_leaves(&inner.items.borrow(), output, depth + 1) {
                                return false;
                            }
                        } else {
                            output.push(item.clone());
                        }
                    }
                    true
                }
                let mut values = Vec::new();
                if !append_leaves(items, &mut values, 0) {
                    return Some(Err(self.error(
                        "E0402",
                        "flatten() exceeded the list nesting limit",
                        span,
                    )));
                }
                let mut element = list
                    .element
                    .as_deref()
                    .and_then(crate::parser::parse_type_text);
                for _ in 0..MAX_VALUE_DEPTH {
                    let Some(TypeExpr::List { element: inner, .. }) = element
                        .as_ref()
                        .and_then(|ty| self.resolved_hint_type(ty, 0))
                    else {
                        break;
                    };
                    element = Some(*inner);
                }
                Ok(Value::List(ListValue {
                    items: Rc::new(RefCell::new(values)),
                    element: element.map(|ty| ty.render()),
                }))
            }
            ("flatten", _) => Err(self.error("E0402", "flatten() takes no arguments", span)),
            // 27.4.21 reverse(): a new list of all the items in reverse
            // order (the receiver is unchanged).
            ("reverse", []) => {
                let mut reversed = items.to_vec();
                reversed.reverse();
                Ok(Value::List(ListValue {
                    items: Rc::new(RefCell::new(reversed)),
                    element: list.element.clone(),
                }))
            }
            // 27.4.26 top(): the last item, not removed; empty is an
            // error (the prose's exception).
            ("top", []) => match items.last() {
                Some(item) => Ok(item.clone()),
                None => Err(self.error("E0402", "top of an empty list", span)),
            },
            // 27.4.27 top0(): the first item, not removed; empty is an
            // error (the prose's exception; pairs with pop0 for queues).
            ("top0", []) => match items.first() {
                Some(item) => Ok(item.clone()),
                None => Err(self.error("E0402", "top0 of an empty list", span)),
            },
            // 27.3.10 pop(): removes and returns the last item; empty is
            // an error (the prose's exception).
            ("pop", []) => match items.split_last() {
                Some((last, rest)) => {
                    let popped = last.clone();
                    return Some(self.store_list(list, rest.to_vec(), popped));
                }
                None => Err(self.error("E0402", "pop of an empty list", span)),
            },
            // 27.3.11 pop0(): removes and returns the first item; empty
            // is an error (the prose's exception).
            ("pop0", []) => match items.split_first() {
                Some((first, rest)) => {
                    let popped = first.clone();
                    return Some(self.store_list(list, rest.to_vec(), popped));
                }
                None => Err(self.error("E0402", "pop0 of an empty list", span)),
            },
            // 27.3.1 add(item) / 27.3.12 push(item): the same function —
            // the item goes to the end of the list.
            // Same-level lists splice their elements. A row for a
            // typed nested list takes the single-item form instead.
            ("push" | "add", [Value::List(added)]) if !self.list_argument_is_row(list, added) => {
                // Read the argument's items before the mutating borrow:
                // the argument may be the receiver itself, and a
                // simultaneous mutable borrow of the same cell would
                // panic.
                let added_items = added.items.borrow().clone();
                list.items.borrow_mut().extend(added_items);
                Ok(Value::Void)
            }
            ("push" | "add", [item]) => {
                list.items.borrow_mut().push(item.clone());
                Ok(Value::Void)
            }
            // 27.3.3 add0(item) / 27.3.13 push0(item): the item becomes
            // the first position (index 0); later items reindex by +1.
            // 27.3.4 add0(list) / 27.3.15 push0(list): the argument list
            // is placed at the head (same list-form reading as above).
            ("push0" | "add0", [Value::List(added)]) if !self.list_argument_is_row(list, added) => {
                let added_items = added.items.borrow().clone();
                let mut grown = added_items;
                grown.extend(items.iter().cloned());
                return Some(self.store_list(list, grown, Value::Void));
            }
            ("push0" | "add0", [item]) => {
                let mut grown = Vec::with_capacity(items.len() + 1);
                grown.push(item.clone());
                grown.extend(items.iter().cloned());
                return Some(self.store_list(list, grown, Value::Void));
            }
            ("push" | "add" | "push0" | "add0", _) => {
                Err(self.error("E0402", "push/add expects exactly one argument", span))
            }
            // 27.3.8 insert(index, item): the item goes at the index
            // location; index == size appends; a size smaller than index
            // is an error (the prose's exception; indexes count from 0,
            // 27.3.6).
            // 27.3.9 insert(index, list): all items of the argument list
            // go in starting at index (a list-valued second argument is
            // the list form; the prose's "positive integer" index is read
            // with the 0-based numbering of 27.3.6).
            ("insert", [Value::Int(index), Value::List(inserted)])
                if !self.list_argument_is_row(list, inserted) =>
            {
                let at = match self.list_insert_position(items, *index, span) {
                    Ok(at) => at,
                    Err(diagnostic) => return Some(Err(diagnostic)),
                };
                let inserted_items = inserted.items.borrow().clone();
                let mut grown = Vec::with_capacity(items.len() + inserted_items.len());
                grown.extend_from_slice(&items[..at]);
                grown.extend(inserted_items);
                grown.extend_from_slice(&items[at..]);
                return Some(self.store_list(list, grown, Value::Void));
            }
            ("insert", [Value::Int(index), item]) => {
                let at = match self.list_insert_position(items, *index, span) {
                    Ok(at) => at,
                    Err(diagnostic) => return Some(Err(diagnostic)),
                };
                let mut grown = items.to_vec();
                grown.insert(at, item.clone());
                return Some(self.store_list(list, grown, Value::Void));
            }
            ("insert", _) => {
                Err(self.error("E0402", "insert expects an integer index and an item", span))
            }
            // 27.3.6 delete(index): removes item number index (indexes
            // start counting from 0) and renumbers sequentially; an index
            // that does not exist is an error (the prose's exception).
            ("delete", [Value::Int(index)]) => {
                let at = match self.list_index_position(items, *index, span) {
                    Ok(at) => at,
                    Err(diagnostic) => return Some(Err(diagnostic)),
                };
                let mut shrunk = items.to_vec();
                shrunk.remove(at);
                return Some(self.store_list(list, shrunk, Value::Void));
            }
            ("delete", _) => Err(self.error("E0402", "delete expects an integer index", span)),
            // 27.3.7 fast_delete(index): the last item's value moves into
            // the deleted slot, so every other item keeps its index; an
            // index that does not exist is an error (the prose's
            // exception).
            ("fast_delete", [Value::Int(index)]) => {
                let at = match self.list_index_position(items, *index, span) {
                    Ok(at) => at,
                    Err(diagnostic) => return Some(Err(diagnostic)),
                };
                let mut shrunk = items.to_vec();
                let last = shrunk.pop().expect("index in range implies a last item");
                if at < shrunk.len() {
                    shrunk[at] = last;
                }
                return Some(self.store_list(list, shrunk, Value::Void));
            }
            ("fast_delete", _) => {
                Err(self.error("E0402", "fast_delete expects an integer index", span))
            }
            // 27.3.5 clear(): deletes all items in the list.
            ("clear", []) => {
                return Some(self.store_list(list, Vec::new(), Value::Void));
            }
            // 27.5.1 and_all(): TRUE when every item is TRUE; empty is
            // TRUE (the prose's stated empty result). With no argument,
            // read the items themselves.
            ("and_all", []) => {
                let mut all = true;
                for item in items {
                    match item {
                        Value::Bool(value) => all &= *value,
                        _ => {
                            return Some(Err(self.error(
                                "E0402",
                                "and_all() expects a list of booleans",
                                span,
                            )));
                        }
                    }
                }
                Ok(Value::Bool(all))
            }
            // 27.5.2 or_all(): TRUE when any item is TRUE; empty is
            // FALSE (the prose's stated empty result).
            ("or_all", []) => {
                let mut any = false;
                for item in items {
                    match item {
                        Value::Bool(value) => any |= *value,
                        _ => {
                            return Some(Err(self.error(
                                "E0402",
                                "or_all() expects a list of booleans",
                                span,
                            )));
                        }
                    }
                }
                Ok(Value::Bool(any))
            }
            // 27.5.4 product(): the integer product over the items; 1
            // when empty (the prose's stated empty result).
            ("product", []) => {
                let mut product: i128 = 1;
                for item in items {
                    match item {
                        Value::Int(value) => product = product.wrapping_mul(*value),
                        _ => {
                            return Some(Err(self.error(
                                "E0402",
                                "product() expects a list of integers",
                                span,
                            )));
                        }
                    }
                }
                Ok(Value::Int(product))
            }
            // 27.5.5 sum(): the integer sum over the items; 0 when empty
            // (the prose's stated empty result).
            ("sum", []) => {
                let mut sum: i128 = 0;
                for item in items {
                    match item {
                        Value::Int(value) => sum = sum.wrapping_add(*value),
                        _ => {
                            return Some(Err(self.error(
                                "E0402",
                                "sum() expects a list of integers",
                                span,
                            )));
                        }
                    }
                }
                Ok(Value::Int(sum))
            }
            // 27.4.15 max() / 27.4.18 min(): the item with the largest /
            // smallest value — on ties the item latest in the list; empty
            // is an error (the prose's exception).
            // 27.4.16 max_index() / 27.4.19 min_index(): the same scan,
            // returning the winning index.
            ("max" | "min" | "max_index" | "min_index", []) => self.list_extreme(items, name, span),
            // 27.4.11 is_a_permutation(): TRUE when the argument holds
            // the same items with the same multiplicities (order
            // irrelevant); struct items compare by instance index — the
            // prose's "compares the addresses of the struct items".
            ("is_a_permutation", [Value::List(other)]) => {
                let other_items = other.items.borrow().clone();
                let mut remaining: Vec<&Value> = other_items.iter().collect();
                let mut permutation = true;
                for item in items {
                    match remaining
                        .iter()
                        .position(|candidate| values_equal(candidate, item))
                    {
                        Some(position) => {
                            remaining.remove(position);
                        }
                        None => {
                            permutation = false;
                            break;
                        }
                    }
                }
                Ok(Value::Bool(permutation && remaining.is_empty()))
            }
            ("is_a_permutation", _) => {
                Err(self.error("E0402", "is_a_permutation expects a list argument", span))
            }
            _ => return None,
        };
        Some(result)
    }

    /// Replace the shared list object's storage with `items` (the
    /// modifying pseudo-methods' in-place write: the object keeps its
    /// identity, so aliases see the change) and return the pseudo-method's
    /// own result.
    fn store_list(
        &mut self,
        list: &ListValue,
        items: Vec<Value>,
        result: Value,
    ) -> Result<Value, ExecError> {
        *list.items.borrow_mut() = items;
        Ok(result)
    }

    /// The valid index positions for the 27.3.6 `delete` / 27.3.7
    /// `fast_delete` family: an index that does not exist in the list is
    /// an error (the prose's exception; `E0404` matches the `[i]` index
    /// expression's out-of-range code).
    fn list_index_position(
        &self,
        items: &[Value],
        index: i128,
        span: crate::ast::Span,
    ) -> Result<usize, ExecError> {
        let len = items.len() as i128;
        if index < 0 || index >= len {
            Err(self.error(
                "E0404",
                format!("list index {index} out of range (size {len})"),
                span,
            ))
        } else {
            Ok(index as usize)
        }
    }

    /// The valid insertion positions for 27.3.8/27.3.9 `insert`: index ==
    /// size appends (the prose's stated case), a size smaller than index
    /// is an error (the prose's exception).
    fn list_insert_position(
        &self,
        items: &[Value],
        index: i128,
        span: crate::ast::Span,
    ) -> Result<usize, ExecError> {
        let len = items.len() as i128;
        if index < 0 || index > len {
            Err(self.error(
                "E0404",
                format!("insert index {index} out of range (size {len})"),
                span,
            ))
        } else {
            Ok(index as usize)
        }
    }

    /// 27.4.15/27.4.16/27.4.18/27.4.19: the extreme item or its index.
    /// On ties the item latest in the list wins (the prose's rule); empty
    /// is an error (the prose's exception, reported like the set
    /// pseudo-methods' empty-set errors), and items the relational
    /// operators do not order are a type error.
    fn list_extreme(
        &self,
        items: &[Value],
        name: &str,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let best = self.list_extreme_index(items, name, span)?;
        Ok(if name.ends_with("_index") {
            Value::Int(best as i128)
        } else {
            items[best].clone()
        })
    }

    fn list_extreme_index(
        &self,
        items: &[Value],
        name: &str,
        span: crate::ast::Span,
    ) -> Result<usize, ExecError> {
        if items.is_empty() {
            return Err(self.error("E0402", format!("{name} of an empty list"), span));
        }
        let want_max = name.starts_with("max");
        let mut best = 0usize;
        for (i, item) in items.iter().enumerate().skip(1) {
            let ordering = compare_values(item, &items[best]).ok_or_else(|| {
                self.error("E0402", format!("{name}() items are not comparable"), span)
            })?;
            use std::cmp::Ordering::*;
            // Equal takes over, so the latest of a tie wins.
            let takes_over = if want_max {
                ordering != Less
            } else {
                ordering != Greater
            };
            if takes_over {
                best = i;
            }
        }
        Ok(best)
    }

    /// Evaluate a temporal expression's propositions (`true(exp)` —
    /// `TRUE` or non-zero numeric, 12.1.1.1) and numeric repeat bounds
    /// once at this sampling point. The results are stored in the
    /// current state before the temporal engine matches the path.
    fn evaluate_temporal_exprs<'te>(
        &mut self,
        te: &'te crate::ast::TemporalExpr,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> TemporalValues<'te> {
        let mut propositions = Vec::new();
        let mut bounds = Vec::new();
        crate::temporal::collect_exprs(te, &mut propositions, &mut bounds);
        let booleans = propositions
            .into_iter()
            .map(|expr| {
                let value = match self.eval(expr, frame, me) {
                    Ok(Value::Bool(value)) => Some(value),
                    Ok(Value::Int(value)) => Some(value != 0),
                    _ => None,
                };
                (expr, value)
            })
            .collect();
        let numerics = bounds
            .into_iter()
            .map(|expr| {
                let value = match self.eval(expr, frame, me) {
                    Ok(Value::Int(value)) => Some(value),
                    _ => None,
                };
                (expr, value)
            })
            .collect();
        (booleans, numerics)
    }

    /// Resolve an emitted event's receiver once (11.2). Receiver calls and
    /// indexes may have effects; their textual spelling is only a label.
    fn resolve_emitted_event(
        &mut self,
        target: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<(String, Option<usize>), ExecError> {
        match target {
            Expr::Ident { name, .. } => Ok((name.clone(), me)),
            Expr::MemberAccess {
                object, name, span, ..
            } => {
                let value = self.eval(object, frame, me)?;
                let Value::Object(owner) = value else {
                    return Err(self.error(
                        "E0402",
                        "event target requires an object receiver",
                        *span,
                    ));
                };
                Ok((
                    self.event_path(target).unwrap_or_else(|_| name.clone()),
                    Some(owner),
                ))
            }
            Expr::Paren { expr, .. } => self.resolve_emitted_event(expr, frame, me),
            _ => Err(self.error("E0402", "unsupported event target", target.span())),
        }
    }

    /// Execute the `on` action blocks (clause 11.2) registered for an
    /// emitted event path, in composition order — base types first, then
    /// extends as written. The event is local to the owner's struct, so
    /// the match is on the event name (last path segment) within the
    /// owner's type; each block runs with a fresh locals frame on the
    /// owning instance, and `return`/`break`/`continue` end that block
    /// only. The depth guard bounds `emit`-inside-`on` recursion.
    fn run_on_blocks(
        &mut self,
        path: &str,
        owner: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let Some(owner) = owner else {
            return Ok(());
        };
        let event_name = path.rsplit('.').next().unwrap_or(path);
        let nominal = &self.instances[owner].type_name;
        let mut blocks = Vec::new();
        for ty in self.types {
            let start = if &ty.name == nominal {
                0
            } else if self.active_when_view(owner, ty) {
                self.when_parent(ty).map_or(0, |parent| parent.ons.len())
            } else {
                continue;
            };
            blocks.extend(
                ty.ons[start..]
                    .iter()
                    .filter(|on| on.path.last().map(String::as_str) == Some(event_name))
                    .map(|on| (&ty.name, on)),
            );
        }
        if blocks.is_empty() {
            return Ok(());
        }
        if self.depth > 200 {
            return Err(self.error("E0406", "recursion too deep", span));
        }
        self.depth += 1;
        // `on` blocks are atomic regions: waits inside keep the inline
        // spin (the v1 limitation — a suspending on-block would strand
        // the emitter's continuation).
        self.atomic_depth += 1;
        let result = (|| {
            for (view, block) in blocks {
                let mut frame = Frame {
                    method_owner: Some(view.clone()),
                    ..Frame::default()
                };
                match self.exec_block(&block.body, &mut frame, Some(owner))? {
                    Flow::Normal | Flow::Break | Flow::Continue | Flow::Return(_) => {}
                    Flow::Stop => self.stop_requested = true,
                    // Suspension is disabled in atomic regions.
                    Flow::Suspend => {}
                }
            }
            Ok(())
        })();
        self.atomic_depth -= 1;
        self.depth -= 1;
        result
    }

    /// Fire the static event `Type::event` (clause 11.1.4.1/11.2): one
    /// occurrence of the type itself, no instance. The occurrence is
    /// recorded in the temporal log under the type-qualified path
    /// (`bus::reset`) — the same log every event shares — TCMs parked
    /// on the path (`f() @bus::reset`) wake, and the static `on` blocks
    /// run: the declaring type's `static on <event>` blocks (composed
    /// per type, base-most first, then extends) and every
    /// type-qualified `on Type::event` block, all with no `me` (the
    /// same restrictions the static methods have, E0215/E0216 at the
    /// well-formedness pass). Coverage groups are sampled by path with
    /// no owner — an instance-dependent item evaluation has no `me` and
    /// keeps its previous behavior of not sampling.
    fn fire_static_event(
        &mut self,
        type_name: &str,
        event_name: &str,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        // The well-formedness pass validated the spelling; the runtime
        // check is the backstop for the documented gaps (statics inside
        // template bodies).
        let declared = self
            .static_events
            .get(type_name)
            .is_some_and(|events| events.iter().any(|event| event.name == event_name));
        if !declared {
            return Err(self.error(
                "E0401",
                format!("unknown static event '{type_name}::{event_name}'"),
                span,
            ));
        }
        let path = format!("{type_name}::{event_name}");
        self.emitted.insert(path.clone());
        self.pad_log();
        self.temporal_log[self.cycle as usize].record(&path);
        self.wake_tcm_listeners(&path);
        // The static on blocks: `static on <event>` of the declaring
        // type, plus every `on Type::event` block regardless of its
        // declaring type — both are static context (clause 11.2's
        // static forms), composed per type, not per instance.
        let mut blocks: Vec<(String, OnDecl)> = Vec::new();
        for (owner, ons) in self.static_ons {
            for on in ons {
                let matches_static = owner == type_name
                    && on.type_qualified.is_none()
                    && on.is_static
                    && on.path.last().map(String::as_str) == Some(event_name);
                let matches_qualified = on.type_qualified.as_deref() == Some(type_name)
                    && on.path.last().map(String::as_str) == Some(event_name);
                if matches_static || matches_qualified {
                    blocks.push((owner.clone(), on.clone()));
                }
            }
        }
        if !blocks.is_empty() {
            if self.depth > 200 {
                return Err(self.error("E0406", "recursion too deep", span));
            }
            self.depth += 1;
            // Static on blocks are atomic regions like instance ones.
            self.atomic_depth += 1;
            let previous_context = self.static_context.take();
            for (owner, block) in &blocks {
                // The block is static context of its declaring type: a
                // bare static-field reference inside resolves against
                // that type's store (no `me` exists here).
                self.static_context = Some(owner.clone());
                let mut on_frame = Frame::default();
                match self.exec_block(&block.body, &mut on_frame, None)? {
                    Flow::Normal | Flow::Break | Flow::Continue | Flow::Return(_) => {}
                    Flow::Stop => {
                        self.stop_requested = true;
                    }
                    Flow::Suspend => {}
                }
            }
            self.static_context = previous_context;
            self.atomic_depth -= 1;
            self.depth -= 1;
        }
        Ok(())
    }

    /// The `hdl_*` routines: drive the external SystemVerilog simulator
    /// through [`crate::hdl`]. See examples/mixed_counter.e.
    fn call_hdl(
        &mut self,
        name: &str,
        values: Vec<Value>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        // Diagnostics are built inline (no closure holds a borrow of
        // `self` across the mutable session accesses).
        let not_loaded = || {
            ExecError::new(
                "E0408",
                "no simulator loaded — call hdl_load first",
                span.0,
                span.1,
            )
        };
        match name {
            "hdl_load" => {
                let (file, top, backend) = match values.as_slice() {
                    [file, top] => (file, top, None),
                    [file, top, backend] => (file, top, Some(backend)),
                    _ => {
                        return Err(self.error(
                            "E0402",
                            format!("'hdl_load' expects 2 or 3 arguments, got {}", values.len()),
                            span,
                        ));
                    }
                };
                let Value::Str(file) = file else {
                    return Err(self.error("E0402", "hdl_load expects a design file string", span));
                };
                let Value::Str(top) = top else {
                    return Err(self.error(
                        "E0402",
                        "hdl_load expects a top module name string",
                        span,
                    ));
                };
                let session = match backend {
                    None => crate::hdl::load(file, top),
                    Some(Value::Str(backend)) => crate::hdl::load_backend(backend, file, top),
                    Some(_) => {
                        return Err(self.error(
                            "E0402",
                            "hdl_load expects a simulator backend name string",
                            span,
                        ));
                    }
                };
                match session {
                    Ok(session) => {
                        self.hdl = Some(crate::hdl::SignalSource::Real(session));
                        Ok(Value::Void)
                    }
                    Err(msg) => Err(self.error("E0408", msg, span)),
                }
            }
            "hdl_set" => {
                if values.len() != 2 {
                    return Err(self.error(
                        "E0402",
                        format!("'hdl_set' expects 2 arguments, got {}", values.len()),
                        span,
                    ));
                }
                let [path, value] = values.as_slice() else {
                    unreachable!("checked the count");
                };
                let Value::Str(path) = path else {
                    return Err(self.error("E0402", "hdl_set expects a signal path string", span));
                };
                let Some(value) = as_i64(value) else {
                    return Err(self.error(
                        "E0402",
                        "hdl_set expects an integer (or boolean) value",
                        span,
                    ));
                };
                if self.hdl.is_none() {
                    return Err(not_loaded());
                }
                let cycle = self.cycle;
                match self.hdl.as_mut().unwrap().set(path, value, cycle) {
                    Ok(()) => Ok(Value::Void),
                    Err(msg) => Err(self.error("E0408", msg, span)),
                }
            }
            "hdl_get" => {
                if values.len() != 1 {
                    return Err(self.error(
                        "E0402",
                        format!("'hdl_get' expects 1 argument, got {}", values.len()),
                        span,
                    ));
                }
                let [path] = values.as_slice() else {
                    unreachable!("checked the count");
                };
                let Value::Str(path) = path else {
                    return Err(self.error("E0402", "hdl_get expects a signal path string", span));
                };
                if self.hdl.is_none() {
                    return Err(not_loaded());
                }
                let cycle = self.cycle;
                match self.hdl.as_mut().unwrap().get(path, cycle) {
                    Ok(value) => Ok(Value::Int(value)),
                    Err(msg) => Err(self.error("E0408", msg, span)),
                }
            }
            "hdl_run" => {
                if values.len() != 1 {
                    return Err(self.error(
                        "E0402",
                        format!("'hdl_run' expects 1 argument, got {}", values.len()),
                        span,
                    ));
                }
                let [delay] = values.as_slice() else {
                    unreachable!("checked the count");
                };
                let Some(delay) = as_i64(delay) else {
                    return Err(self.error("E0402", "hdl_run expects an integer delay", span));
                };
                if delay < 0 {
                    return Err(self.error("E0402", "hdl_run expects a non-negative delay", span));
                }
                if self.hdl.is_none() {
                    return Err(not_loaded());
                }
                match self.hdl.as_mut().unwrap().run(delay as u64) {
                    Ok(()) => Ok(Value::Void),
                    Err(msg) => Err(self.error("E0408", msg, span)),
                }
            }
            "hdl_finish" => {
                if !values.is_empty() {
                    return Err(self.error(
                        "E0402",
                        format!("'hdl_finish' expects no arguments, got {}", values.len()),
                        span,
                    ));
                }
                if let Some(mut session) = self.hdl.take() {
                    session
                        .finish_checked()
                        .map_err(|message| self.error("E0408", message, span))?;
                }
                Ok(Value::Void)
            }
            _ => Err(self.error("E0405", format!("routine '{name}' is not supported"), span)),
        }
    }

    fn eval_action(
        &mut self,
        execute: impl FnOnce(&mut Self) -> Result<Value, ExecError>,
    ) -> Result<Value, ExecError> {
        let active = self.suspend_eligible()
            && !self.sampling_temporal
            && self
                .evaluations
                .last()
                .is_some_and(|state| state.level + 1 == self.exec_context.len());
        if !active {
            return execute(self);
        }
        let state = self.evaluations.last_mut().expect("active evaluation");
        let (parent, ordinal) = *state.cursor.last().expect("evaluation cursor");
        state.cursor.last_mut().unwrap().1 += 1;
        let node = if let Some(node) = state.nodes[parent].children.get(ordinal) {
            *node
        } else {
            let node = state.nodes.len();
            state.nodes.push(EvalNode::default());
            state.nodes[parent].children.push(node);
            node
        };
        if let Some(value) = &state.nodes[node].value {
            return Ok(value.clone());
        }
        state.cursor.push((node, 0));
        let result = execute(self);
        let state = self.evaluations.last_mut().expect("active evaluation");
        state.cursor.pop();
        if let Ok(value) = &result {
            state.nodes[node].value = Some(value.clone());
        }
        result
    }

    /// Coverage callbacks can run while the caller retains schema indexes.
    fn eval_coverage_expression(
        &mut self,
        expr: &Expr,
        frame: &mut Frame,
        owner: Option<usize>,
    ) -> Result<Value, ExecError> {
        let previous = std::mem::replace(&mut self.evaluating_coverage, true);
        let result = self.within_boundary(AtomicBoundary::CoverageObservation, |this| {
            this.eval(expr, frame, owner)
        });
        self.evaluating_coverage = previous;
        result
    }

    fn atomic_value<T>(
        &mut self,
        execute: impl FnOnce(&mut Self) -> Result<T, ExecError>,
    ) -> Result<T, ExecError> {
        self.atomic_depth += 1;
        let result = execute(self);
        self.atomic_depth -= 1;
        result
    }

    /// Run `execute` inside a permanently atomic boundary (EX-04): the
    /// region is atomic and any synchronization action reached inside it
    /// reports `E0425`.
    fn within_boundary<T>(
        &mut self,
        boundary: AtomicBoundary,
        execute: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.atomic_depth += 1;
        self.atomic_boundaries.push(boundary);
        let result = execute(self);
        self.atomic_boundaries.pop();
        self.atomic_depth -= 1;
        result
    }

    /// `E0421` for a clause 33 blocking call that cannot suspend here.
    /// Inside a permanently atomic boundary the message names it.
    fn blocking_call_error(&self, span: crate::ast::Span) -> ExecError {
        let message = match self.atomic_boundaries.last() {
            Some(boundary) => format!(
                "the blocking call suspends this coroutine until the resource is available, which {} cannot do: the region is atomic (clause 33)",
                boundary.describe()
            ),
            None => "the blocking call suspends this coroutine until the resource is available — it needs a TCM context (clause 33)".to_owned(),
        };
        self.error("E0421", message, span)
    }

    /// `E0425` when a synchronization action (`action` names it) runs
    /// inside a permanently atomic boundary. The innermost boundary is
    /// the one that could not yield.
    fn reject_boundary_suspension(
        &self,
        action: &str,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let Some(boundary) = self.atomic_boundaries.last() else {
            return Ok(());
        };
        Err(self.error(
            "E0425",
            format!(
                "{action} cannot run inside {}: the region is atomic and has no continuation, so it cannot suspend or advance time",
                boundary.describe()
            ),
            span,
        ))
    }

    fn eval(
        &mut self,
        expr: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Value, ExecError> {
        self.eval_action(|this| {
            // These action scopes have their own local lifetime and remain
            // atomic until they gain explicit scope continuations.
            if matches!(expr, Expr::Evaluate { .. } | Expr::New { .. }) {
                this.atomic_value(|this| this.eval_inner(expr, frame, me))
            } else {
                this.eval_inner(expr, frame, me)
            }
        })
    }

    fn call_value_method(
        &mut self,
        receiver: usize,
        name: &str,
        args: Vec<Value>,
        span: crate::ast::Span,
        caller: &Frame,
    ) -> Result<Value, ExecError> {
        let active = self.suspend_eligible()
            && !self.sampling_temporal
            && self
                .evaluations
                .last()
                .is_some_and(|state| state.level + 1 == self.exec_context.len());
        if !active {
            let owner = self.explicit_method_owner(receiver, name, span)?.to_owned();
            return self.call_method_on_type(receiver, &owner, name, args, span);
        }
        let state = self.evaluations.last_mut().expect("active evaluation");
        let node = state.cursor.last().expect("call evaluation cursor").0;
        let resume = if state.waiting == Some(node) {
            state.resume.take()
        } else {
            None
        };
        let (call, path) = match resume {
            Some(path) => {
                let Some(PathLevel {
                    child: Some(Child::Call(call)),
                    ..
                }) = path.first()
                else {
                    return Err(self.error(
                        "E0402",
                        "internal: value call resume lacks call state",
                        span,
                    ));
                };
                (call.as_ref().clone(), Some(path[1..].to_vec()))
            }
            None => {
                let method_owner = self.explicit_method_owner(receiver, name, span)?.to_owned();
                if !resolve_method_blocks(self.types, &method_owner, name, span)
                    .is_ok_and(|blocks| blocks.iter().any(|block| !block.is_static))
                {
                    return self.call_method_on_type(receiver, &method_owner, name, args, span);
                }
                (
                    StatementCall {
                        receiver,
                        method_owner,
                        name: name.to_owned(),
                        progress: crate::methods::Progress::new(args),
                        entry_complete: false,
                        frame: Frame::default(),
                        span,
                    },
                    None,
                )
            }
        };
        self.exec_context.push(PathLevel {
            index: 0,
            child: None,
        });
        let result = self.exec_statement_call(call, caller, path.as_deref());
        self.exec_context.pop();
        match result? {
            Flow::Return(value) => {
                self.evaluations.last_mut().unwrap().waiting = None;
                Ok(value)
            }
            Flow::Suspend => {
                self.evaluations.last_mut().unwrap().waiting = Some(node);
                Err(ExecError::Suspend)
            }
            Flow::Stop => Err(ExecError::Stop),
            _ => Ok(Value::Void),
        }
    }

    fn eval_inner(
        &mut self,
        expr: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Value, ExecError> {
        match expr {
            Expr::IntLiteral { text, .. } => {
                parse_int_literal(text).map(Value::Int).ok_or_else(|| {
                    self.error(
                        "E0402",
                        format!("invalid integer literal '{text}'"),
                        expr.span(),
                    )
                })
            }
            Expr::RealLiteral { text, .. } => text
                .replace('_', "")
                .parse::<f64>()
                .map(Value::Real)
                .map_err(|_| {
                    self.error(
                        "E0402",
                        format!("invalid real literal '{text}'"),
                        expr.span(),
                    )
                }),
            Expr::BitLiteral { text, .. } => {
                if based_value_is_mvl(text) {
                    return Err(self.error(
                        "E0402",
                        format!("MVL literal '{text}' is not evaluated yet"),
                        expr.span(),
                    ));
                }
                parse_int_literal(text).map(Value::Int).ok_or_else(|| {
                    self.error(
                        "E0402",
                        format!("invalid based literal '{text}'"),
                        expr.span(),
                    )
                })
            }
            Expr::BoolLiteral { value, .. } => Ok(Value::Bool(*value)),
            Expr::StringLiteral { value, .. } => Ok(Value::Str(unescape(value))),
            // A template value formal substitutes to a constant at
            // instantiation (8.5.2); reaching the evaluator with one
            // means the substitution never bound it — no value.
            Expr::Formal { name, span } => Err(self.error(
                "E0402",
                format!("template value parameter <{name}> is not substituted"),
                *span,
            )),
            Expr::Ident { name, span } => {
                if name == "me" || name == "self" {
                    return match me {
                        Some(index) => Ok(Value::Object(index)),
                        None => Err(self.error("E0402", "no enclosing instance for 'me'", *span)),
                    };
                }
                // `port$` — simple_port value access through the bridge.
                if let Some(port) = name.strip_suffix('$') {
                    return self.read_port_value(port, me, *span);
                }
                // `$0`-`$N` — the last successful string match's captures
                // (clause 4.12); see `match_captures`.
                if let Some(index) = crate::string_match::capture_variable(name) {
                    let text = self.match_captures.get(index).cloned();
                    return Ok(Value::Str(text.unwrap_or_default()));
                }
                // `define` constants.
                if let Some(value) = self.defines.get(name) {
                    return Ok(value.clone());
                }
                // The null reference.
                if name == "NULL" {
                    return Ok(Value::Void);
                }
                // The objection kind raise/drop_objection count.
                if name == "TEST_DONE" {
                    return Ok(Value::Enum {
                        type_name: OBJECTION_KIND.to_owned(),
                        name: name.clone(),
                    });
                }
                // The predefined named numeric constants are also
                // available to the select-choice evaluator.
                if let Some(value) = predefined_constant(name) {
                    return Ok(Value::Int(value));
                }
                if let Some(value) = frame.locals.get(name) {
                    return Ok(value.clone());
                }
                if let Some(index) = me
                    && let Some(value) = self.read_instance_field(index, frame.method_owner.as_deref(), name)?
                {
                    return Ok(value);
                }
                // A static field named bare (T2.1): inside the type (or
                // its children — the shared occurrence), or inside a
                // static method of the type. The resolution walks the
                // instance's (or the static context's) base chain to the
                // declaring type's store entry.
                if let Some(owner) = self.bare_static_field_owner(me, name)
                    && let Some(value) =
                        self.statics.get(&owner).and_then(|fields| fields.get(name))
                {
                    return Ok(value.clone());
                }
                // A simple_port/event_port member read is the port
                // handle (clause 9): the 9.13 binding methods dispatch on
                // it; the port's *value* is the `name$` bridge access,
                // not this handle.
                if let Some(index) = me
                    && self.instance_has_port(index, name)
                {
                    return Ok(Value::Port {
                        owner: index,
                        name: name.clone(),
                    });
                }
                // The root unit instance is addressable by name from any
                // method (`for each in sys.ops`).
                if name == "sys" {
                    let sys_index = self
                        .instances
                        .iter()
                        .position(|instance| instance.type_name == "sys");
                    if let Some(index) = sys_index {
                        return Ok(Value::Object(index));
                    }
                }
                let types: &[crate::elab::ElaboratedType] = self.types;
                for t in types.iter().filter(|t| t.kind == DeclarationKind::Type) {
                    if t.enumerals.iter().any(|e| e.name == *name) {
                        return Ok(Value::Enum {
                            type_name: t.name.clone(),
                            name: name.clone(),
                        });
                    }
                }
                // Inline enumeral lists on fields: `[imm, reg]` etc.
                for t in types {
                    for field in &t.fields {
                        if let TypeExpr::InlineEnum { names, .. } = &field.ty
                            && names.iter().any(|n| n == name)
                        {
                            return Ok(Value::Enum {
                                type_name: inline_enum_key(names),
                                name: name.clone(),
                            });
                        }
                    }
                }
                // Message-verbosity levels — the fallback when nothing in
                // the program declares a same-named enumerand (a declared
                // `LOW`/`MEDIUM`/`HIGH` enumerand above shadows the
                // predefined message levels, as scoping requires).
                if matches!(name.as_str(), "LOW" | "MEDIUM" | "HIGH") {
                    let level = match name.as_str() {
                        "LOW" => 0,
                        "MEDIUM" => 1,
                        _ => 2,
                    };
                    return Ok(Value::Int(level));
                }
                // The predefined check effects (16.3.6), shadowed the
                // same way by a declared enumerand of the same name.
                if CHECK_EFFECT_NAMES.contains(&name.as_str()) {
                    return Ok(Value::Enum {
                        type_name: CHECK_EFFECT.to_owned(),
                        name: name.clone(),
                    });
                }
                // Clause 4.4.5.3 name resolution: for a path-less name,
                // the resolver checks the literal name `global` (which
                // denotes the global struct itself) BEFORE checking
                // whether the name is a member of `global`. The global
                // struct is not modelled in this interpreter — user
                // `extend global` is reserved for the implementation
                // (clause 4.4.2.2, rejected by the parser as E0116), and
                // the parser's file-level `define`/`import`
                // pseudo-declaration carries no runtime members — so
                // there is no global-struct value to produce and no
                // member-of-`global` namespace to fall back to. A bare
                // `global` therefore reaches the unknown-identifier
                // error below; the literal-`global`-first ordering is
                // recorded here for the stage that models the global
                // struct.
                Err(self.error("E0401", format!("unknown identifier '{name}'"), *span))
            }
            Expr::MemberAccess {
                object, name, span, ..
            } => {
                // `@T.member` — the annotation API's static methods on
                // the annotation type (clause 35.4): dispatched on the
                // name, with no receiver value behind `@T`. A call
                // through this shape dispatches in the `Expr::Call` arm
                // with its arguments; this path is the argument-less
                // member read.
                if let Expr::AnnotationTypeRef {
                    name: type_name, ..
                } = object.as_ref()
                {
                    return self.call_annotation_type_method(type_name, name, &[], *span);
                }
                let object_value = self.eval(object, frame, me)?;
                match object_value {
                    Value::Object(index) => {
                        // `unit.port$` — simple_port value access.
                        if let Some(port) = name.strip_suffix('$') {
                            let port = port.to_owned();
                            return self.read_port_value(&port, Some(index), *span);
                        }
                        let view = frame.method_owner.as_deref().filter(|_| me == Some(index));
                        if let Some(value) = self.read_instance_field(index, view, name)? {
                            return Ok(value);
                        }
                        // `unit.port` — the port handle (clause 9).
                        if self.instance_has_port(index, name) {
                            return Ok(Value::Port {
                                owner: index,
                                name: name.clone(),
                            });
                        }
                        Err(self.error("E0401", format!("unknown field '{name}'"), *span))
                    }
                    other => Err(self.error(
                        "E0402",
                        format!(
                            "cannot access member '{name}' of {}",
                            self.value_kind(&other)
                        ),
                        *span,
                    )),
                }
            }
            Expr::QualifiedField {
                base,
                qualifiers,
                field,
                field_span,
                span,
            } => {
                // 4.17.3: the field is present iff the instance currently
                // matches the qualifiers' subtype.
                let object_value = self.eval(base, frame, me)?;
                let Value::Object(index) = object_value else {
                    return Err(self.error(
                        "E0402",
                        "subtype-qualified access requires an object",
                        *span,
                    ));
                };
                self.read_qualified_field(index, qualifiers, field, *field_span, *span)
            }
            Expr::Call { callee, args, span } => {
                let saved_hint = self.expected_type.take();
                let result = (|| {
                if let Expr::Ident { name, .. } = callee.as_ref()
                    && matches!(name.as_str(), "set_config" | "set_config_max")
                {
                    return self.set_runtime_config(name, args, *span, frame, me);
                }
                // The clause 29.13 rgf routines read their field argument
                // as a path (its instance and field name), not as a
                // value: the interception runs before the generic
                // argument evaluation.
                if let Expr::Ident { name, .. } = callee.as_ref()
                    && let Some(result) = self.call_rgf_routine(name, args, frame, me, *span)?
                {
                    return Ok(result);
                }
                // Key expressions need a per-item `it` binding, before
                // ordinary value-only argument evaluation. Preserve a
                // non-list receiver for same-named struct methods.
                let mut extreme_receiver = None;
                if let Expr::MemberAccess { object, name, .. } = callee.as_ref()
                    && matches!(name.as_str(), "apply" | "split")
                {
                    let receiver = self.eval(object, frame, me)?;
                    if let Value::List(list) = receiver {
                        return self.atomic_value(|this| {
                            if name == "apply" {
                                this.call_list_apply(&list, args, frame, me, *span)
                            } else {
                                this.call_list_split(&list, args, frame, me, *span)
                            }
                        });
                    }
                    extreme_receiver = Some(receiver);
                }
                if let Expr::MemberAccess { object, name, .. } = callee.as_ref()
                    && name == "resize"
                {
                    let receiver = self.eval(object, frame, me)?;
                    if let Value::List(list) = receiver {
                        return self.atomic_value(|this| this.call_list_resize(&list, object, args, frame, me, *span));
                    }
                    extreme_receiver = Some(receiver);
                }
                if let Expr::MemberAccess { object, name, .. } = callee.as_ref()
                    && crate::builtins::is_list_predicate(name)
                    && (!args.is_empty() || !matches!(name.as_str(), "and_all" | "or_all"))
                {
                    let receiver = self.eval(object, frame, me)?;
                    if let Value::List(list) = receiver {
                        return self.atomic_value(|this| this.call_list_query(&list, name, args, frame, me, *span));
                    }
                    extreme_receiver = Some(receiver);
                }
                if let Expr::MemberAccess { object, name, .. } = callee.as_ref()
                    && matches!(name.as_str(), "min" | "max" | "min_index" | "max_index" | "all_different" | "unique" | "sort" | "sort_by_field")
                {
                    let receiver = self.eval(object, frame, me)?;
                    if let Value::List(list) = receiver {
                        if matches!(name.as_str(), "all_different" | "unique") {
                            return self.atomic_value(|this| this.call_list_distinct(&list, name, args, frame, me, *span));
                        }
                        if matches!(name.as_str(), "sort" | "sort_by_field") {
                            return self.atomic_value(|this| this.call_list_sort(&list, name, args, frame, me, *span));
                        }
                        return self.atomic_value(|this| this.call_list_extreme(&list, name, args, frame, me, *span));
                    }
                    extreme_receiver = Some(receiver);
                }
                // Numeric aggregates evaluate per-item expressions. A non-list
                // with the same method name still uses ordinary dispatch.
                if let Expr::MemberAccess { object, name, .. } = callee.as_ref()
                    && matches!(
                        name.as_str(),
                        "sum" | "product" | "average" | "max_value" | "min_value"
                    )
                {
                    let receiver = self.eval(object, frame, me)?;
                    if let Value::List(list) = receiver {
                        return self.atomic_value(|this| this.call_list_aggregate(&list, name, args, frame, me, *span));
                    }
                    extreme_receiver = Some(receiver);
                }
                // A call argument's parameter type is the inference
                // context for an untyped `evaluate { ... }` in the
                // argument (4.17.7). Looked up only when an argument can
                // use it, and best-effort: a builtin or unknown callee
                // contributes no hints (the call itself reports its own
                // error).
                let hints = if args.iter().any(expr_needs_context) {
                    self.call_arg_hints(callee, args.len(), frame, me)
                } else { Vec::new() };
                let mut values = Vec::with_capacity(args.len());
                for (position, arg) in args.iter().enumerate() {
                    let hint = hints.get(position).cloned().unwrap_or(None);
                    values.push(self.eval_with_hint(hint, arg, frame, me)?);
                }
                match callee.as_ref() {
                    Expr::Ident { name, .. } => {
                        if crate::builtins::is_builtin_routine(name)
                            && !self.bare_annotation_api_name_is_user_method(name, me)
                        {
                            return self.call_builtin(name, values, *span, me);
                        }
                        if me.is_none()
                            && let Some(owner) = self.bare_static_method_owner(name).map(str::to_owned)
                        {
                            return self.call_static_method(&owner, name, values, *span);
                        }
                        let Some(index) = me else {
                            return Err(self.error(
                                "E0402",
                                format!("call to '{name}' without an enclosing instance"),
                                *span,
                            ));
                        };
                        self.call_value_method(index, name, values, *span, frame)
                    }
                    Expr::MemberAccess { object, name, .. } => {
                        // `@T.method(args)` — the clause 35.4
                        // annotation API on the annotation type:
                        // dispatched on the name, no receiver value.
                        // Ahead of the builtin table: the API names are
                        // builtins too (for their bare-call diagnostics).
                        if let Expr::AnnotationTypeRef {
                            name: type_name, ..
                        } = object.as_ref()
                        {
                            return self
                                .call_annotation_type_method(type_name, name, &values, *span);
                        }
                        // Objection/other builtins called through an
                        // instance (`driver.raise_objection(...)`) route
                        // to the builtin table first. The clause 35.4
                        // API names are builtins only for their bare
                        // spelling: on an ordinary receiver they are
                        // ordinary method calls.
                        if crate::builtins::is_builtin_routine(name) && !is_annotation_api_name(name) {
                            return self.call_builtin(name, values, *span, me);
                        }
                        // The predefined `covers` (14.9), `files` (30.5)
                        // and `table_manager` (32.3) singletons are
                        // method receivers only: their member calls
                        // dispatch here without an instance value behind
                        // the receiver. A local or field of the same
                        // name wins.
                        if let Expr::Ident {
                            name: singleton, ..
                        } = object.as_ref()
                            && (singleton == "covers"
                                || singleton == "files"
                                || singleton == "table_manager")
                            && !frame.locals.contains_key(singleton)
                            && me
                                .is_none_or(|index| self.instances[index].get(singleton).is_none())
                        {
                            return match singleton.as_str() {
                                "covers" => self.call_covers_method(name, values, *span),
                                "files" => self.call_files_method(name, values, *span),
                                _ => self.call_table_manager_method(name, values, *span),
                            };
                        }
                        // The 27.4.17/27.4.20/27.5.4-27.5.6 aggregates
                        // dispatched before the argument evaluation
                        // above; every other member call evaluates its
                        // arguments to values first.
                        let object_value = match extreme_receiver {
                            Some(value) => value,
                            None => self.eval(object, frame, me)?,
                        };
                        match object_value {
                            Value::Object(index) => {
                                // Clause 6.13 dynamic dispatch: a call
                                // through an interface-typed expression
                                // invokes the object's actual type's
                                // method (call_method resolves on the
                                // instance). When the interface declares
                                // the method but the actual type does
                                // not provide it, the missing
                                // implementation is the error (E0414) —
                                // not the plain not-found one.
                                let interface_name = self
                                    .static_type_of(object, frame, me)
                                    .and_then(|declared| match declared {
                                        TypeExpr::Named { name: ty_name, .. }
                                            if self.is_interface(&ty_name) =>
                                        {
                                            Some(ty_name)
                                        }
                                        _ => None,
                                    });
                                if let Some(interface_name) = interface_name {
                                    let declares = self
                                        .types
                                        .iter()
                                        .find(|t| {
                                            t.name == interface_name
                                                && t.kind == DeclarationKind::Interface
                                        })
                                        .is_some_and(|t| t.methods.iter().any(|m| m.name == *name));
                                    if declares {
                                        let type_name = self.instances[index].type_name.clone();
                                        let types: &[crate::elab::ElaboratedType] = self.types;
                                        let provides =
                                            types.iter().find(|t| t.name == type_name).is_some_and(
                                                |t| t.methods.iter().any(|m| m.name == *name),
                                            );
                                        if !provides {
                                            return Err(self.error(
                                                "E0414",
                                                format!(
                                                    "struct '{type_name}' does not implement interface method '{name}'"
                                                ),
                                                *span,
                                            ));
                                        }
                                    }
                                }
                                self.call_value_method(index, name, values, *span, frame)
                            }
                            Value::Port {
                                owner,
                                name: port_name,
                            } => self.call_port_method(owner, &port_name, name, values, *span),
                            Value::List(list) => {
                                if name == "crc_8" {
                                    return self.list_crc8(
                                        &list, self.contextual_type_of(object, frame, me), &values, *span,
                                    );
                                }
                                if matches!(name.as_str(), "key" | "key_exists" | "key_index") {
                                    let receiver_type = self.contextual_type_of(object, frame, me);
                                    let items = list.items.borrow().clone();
                                    return self.query_keyed_list(name, receiver_type, &items, &values, *span);
                                }
                                // The modifying pseudo-methods mutate the
                                // shared storage through the handle; the
                                // dispatch reads a snapshot of the items.
                                let items = list.items.borrow().clone();
                                match self
                                    .call_list_pseudo_method(&list, &items, name, &values, *span)
                                {
                                    Some(result) => result,
                                    None => Err(self.error(
                                        "E0405",
                                        format!("list method '{name}' is not supported"),
                                        *span,
                                    )),
                                }
                            }
                            Value::Set(intervals) => {
                                match self.call_set_pseudo_method(&intervals, name, &values, *span)
                                {
                                    Some(result) => result,
                                    None => Err(self.error(
                                        "E0405",
                                        format!("set method '{name}' is not supported"),
                                        *span,
                                    )),
                                }
                            }
                            // The 32.3 table API (T9.3): methods on a
                            // table value and on a table_row value.
                            Value::Table(table) => {
                                self.call_table_value_method(table, name, values, *span)
                            }
                            Value::TableRow { table, row } => {
                                self.call_table_row_value_method(table, row, name, values, *span)
                            }
                            // The 32.2 instance iterator (T11.2) and
                            // the path items it hands out.
                            Value::InstanceIterator(handle) => {
                                self.call_instance_iterator_method(handle, name, values, *span)
                            }
                            Value::InstancePathItem(item) => {
                                self.call_instance_path_item_method(item, name, values, *span)
                            }
                            // The clause 33 resource-sharing structs:
                            // up()/down()/try_up()/try_down()/set_value()/
                            // get_value()/set_max_value()/get_max_value()
                            // on a semaphore or rdv_semaphore; lock()/
                            // release() on a locker.
                            Value::Sync(sync) => self.call_sync_method(sync, name, values, *span, frame),
                            // `to_string()` on scalars (the DAC macro
                            // shapes: `set.min().to_string()`).
                            value @ (Value::Int(_)
                            | Value::Bool(_)
                            | Value::Enum { .. }
                            | Value::Str(_))
                                if name == "to_string" && values.is_empty() =>
                            {
                                Ok(Value::Str(self.format_value(&value)))
                            }
                            // A custom numeric value has no directly
                            // callable methods (T7.1): operators,
                            // conversions and message rendering
                            // dispatch to its struct's numeric_i
                            // methods internally; struct-field access
                            // goes through as_a to the struct.
                            Value::Custom { type_name, .. } => Err(self.error(
                                "E0402",
                                format!(
                                    "cannot call method '{name}' on a '{type_name}' value (operators and as_a dispatch to the implementing struct)"
                                ),
                                *span,
                            )),
                            _ => Err(self.error(
                                "E0402",
                                format!("cannot call method '{name}' on this value"),
                                *span,
                            )),
                        }
                    }
                    // A method named through a subtype-qualified access
                    // (`p.red'f()`) resolves on the qualified base object
                    // — the field dispatch is the plain one (4.17.3
                    // qualifies field presence, not method lookup).
                    Expr::QualifiedField { base, field, .. } => {
                        let object_value = self.eval(base, frame, me)?;
                        let Value::Object(index) = object_value else {
                            return Err(self.error(
                                "E0402",
                                "subtype-qualified call requires an object",
                                *span,
                            ));
                        };
                        self.call_value_method(index, field, values, *span, frame)
                    }
                    // `Type::method(args)` — the static method call
                    // (clause 17.2.2): dispatched without a receiver.
                    Expr::StaticAccess {
                        type_name, member, ..
                    } => self.call_static_method(type_name, member, values, *span),
                    _ => Err(self.error("E0402", "call target not supported", *span)),
                }
                })();
                self.expected_type = saved_hint;
                result
            }
            Expr::Index { base, index, span } => {
                let base_value = self.eval_with_hint(None, base, frame, me)?;
                let index_value = self.eval_with_hint(
                            Some(TypeExpr::Scalar { base: ScalarBase::Int, width: None, span: index.span() }),
                            index, frame, me,
                        )?;
                let (Value::List(list), Value::Int(i)) = (&base_value, &index_value) else {
                    return Err(self.error(
                        "E0402",
                        "indexing requires a list and an integer",
                        *span,
                    ));
                };
                let items = list.items.borrow();
                let len = items.len() as i128;
                if *i < 0 || *i >= len {
                    return Err(self.error(
                        "E0404",
                        format!("list index {i} out of range (size {len})"),
                        *span,
                    ));
                }
                Ok(items[*i as usize].clone())
            }
            Expr::ListConcat { items, span } => {
                let element = match self.expected_type.as_ref().and_then(|ty| self.resolved_hint_type(ty, 0)) {
                    Some(TypeExpr::List { element, .. }) => Some(*element),
                    _ => None,
                };
                let nested = element.as_ref().and_then(|ty| self.resolved_hint_type(ty, 0))
                    .is_some_and(|ty| matches!(ty, TypeExpr::List { .. }));
                let mut values = Vec::new();
                for item in items {
                    let value = if nested {
                        self.eval_with_hint(element.clone(), item, frame, me)?
                    } else {
                        self.eval(item, frame, me)?
                    };
                    match (nested, value) {
                        (true, value @ Value::List(_)) => values.push(value),
                        (true, _) => return Err(self.error("E0402", "a nested list requires list elements", *span)),
                        (false, Value::List(list)) => values.extend(list.items.borrow().iter().cloned()),
                        (false, value) => values.push(value),
                    }
                }
                Ok(Value::List(ListValue {
                    items: Rc::new(RefCell::new(values)),
                    element: element.map(|ty| ty.render()),
                }))
            }
            Expr::Binary { op, lhs, rhs, span } => match op {
                BinaryOp::LogicalAnd => {
                    let Value::Bool(l) = self.eval(lhs, frame, me)? else {
                        return Err(self.error("E0402", "operand of && is not a boolean", *span));
                    };
                    if !l {
                        return Ok(Value::Bool(false));
                    }
                    let Value::Bool(r) = self.eval(rhs, frame, me)? else {
                        return Err(self.error("E0402", "operand of && is not a boolean", *span));
                    };
                    Ok(Value::Bool(r))
                }
                BinaryOp::LogicalOr => {
                    let Value::Bool(l) = self.eval(lhs, frame, me)? else {
                        return Err(self.error("E0402", "operand of || is not a boolean", *span));
                    };
                    if l {
                        return Ok(Value::Bool(true));
                    }
                    let Value::Bool(r) = self.eval(rhs, frame, me)? else {
                        return Err(self.error("E0402", "operand of || is not a boolean", *span));
                    };
                    Ok(Value::Bool(r))
                }
                // `a => b` is `!a || b`, short-circuiting on a false lhs.
                BinaryOp::Imply => {
                    let Value::Bool(l) = self.eval(lhs, frame, me)? else {
                        return Err(self.error("E0402", "operand of => is not a boolean", *span));
                    };
                    if !l {
                        return Ok(Value::Bool(true));
                    }
                    let Value::Bool(r) = self.eval(rhs, frame, me)? else {
                        return Err(self.error("E0402", "operand of => is not a boolean", *span));
                    };
                    Ok(Value::Bool(r))
                }
                _ => {
                    // The 5.6.3 precision context reads the operands'
                    // *static* types before evaluation; the values then
                    // compute inside it (apply_binary).
                    let lhs_ty = self.static_type_of(lhs, frame, me);
                    let rhs_ty = self.static_type_of(rhs, frame, me);
                    let precision = precision_context(lhs_ty.as_ref(), rhs_ty.as_ref());
                    let l = self.eval(lhs, frame, me)?;
                    let r = self.eval(rhs, frame, me)?;
                    self.apply_binary(*op, l, r, *span, &precision)
                }
            },
            Expr::Unary {
                op,
                expr: inner,
                span,
            } => {
                let value = self.eval(inner, frame, me)?;
                match (op, value) {
                    (UnaryOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                    (UnaryOp::Negate, Value::Int(i)) => i.checked_neg().map(Value::Int).ok_or_else(|| self.error("E0402", "integer negation overflow", *span)),
                    (UnaryOp::Negate, Value::Real(r)) => Ok(Value::Real(-r)),
                    (UnaryOp::Plus, value @ (Value::Int(_) | Value::Real(_))) => Ok(value),
                    (UnaryOp::BitNot, Value::Int(i)) => Ok(Value::Int(!i)),
                    // The clause 31 unary shapes on a custom numeric
                    // value (T7.3): numeric_unary_minus/plus/bit_not
                    // write into a fresh result instance. A logical
                    // `!` has no numeric_i method — the operand error.
                    (
                        unary @ (UnaryOp::Negate | UnaryOp::Plus | UnaryOp::BitNot),
                        Value::Custom { type_name, instance },
                    ) => self.custom_unary(*unary, &type_name, instance, *span),
                    _ => Err(self.error("E0402", "invalid operand for unary operator", *span)),
                }
            }
            Expr::Paren { expr, .. } => self.eval(expr, frame, me),
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
                span,
            } => {
                let Value::Bool(cond_value) = self.eval(cond, frame, me)? else {
                    return Err(self.error("E0402", "ternary condition is not a boolean", *span));
                };
                if cond_value {
                    self.eval(then_expr, frame, me)
                } else {
                    self.eval(else_expr, frame, me)
                }
            }
            Expr::CastAs { expr, ty, span } => {
                // Casts are value-preserving in this subset: integers,
                // enumerals and booleans flow through unchanged — an
                // integer cast to an enumeral type maps its value to
                // the enumerand at that index (5.10.2).
                let value = self.eval(expr, frame, me)?;
                // A custom numeric source converts through the clause
                // 31 pairs (T7.3) before the value-preserving fallback
                // below.
                if matches!(value, Value::Custom { .. }) {
                    return self.custom_numeric_as_a(value, ty, *span);
                }
                if let (Value::Int(index), TypeExpr::Named { name, .. }) = (&value, ty) {
                    let types: &[crate::elab::ElaboratedType] = self.types;
                    if let Ok(index) = usize::try_from(*index)
                        && let Some(declared) = types.iter().find(|t| t.name == *name)
                        && let Some(enumeral) = declared.enumerals.get(index)
                    {
                        return Ok(Value::Enum {
                            type_name: name.clone(),
                            name: enumeral.name.clone(),
                        });
                    }
                }
                if let (Value::Int(index), TypeExpr::InlineEnum { names, .. }) = (&value, ty)
                    && let Ok(index) = usize::try_from(*index)
                    && let Some(name) = names.get(index)
                {
                    return Ok(Value::Enum {
                        type_name: inline_enum_key(names),
                        name: name.clone(),
                    });
                }
                // Interface casts (5.10.2.4): no object is of an
                // interface type, so an `as_a` to an interface is a
                // checked reference cast — the same pointer when the
                // object's type implements the interface, NULL
                // otherwise. The same NULL-on-mismatch applies when an
                // INTERFACE-typed expression casts to a struct or
                // another interface: the pointer is kept when the object
                // satisfies the target, and NULL when it does not (a
                // subtype might implement the target later, so the cast
                // itself is legal). Struct-to-struct casts keep their
                // value-preserving behavior below.
                if let TypeExpr::Named { name, .. } = ty {
                    if self.is_interface(name) {
                        return Ok(match value {
                            Value::Object(index)
                                if self.implements_interface(
                                    &self.instances[index].type_name.clone(),
                                    name,
                                ) =>
                            {
                                Value::Object(index)
                            }
                            _ => Value::Void,
                        });
                    }
                    if let Value::Object(index) = value {
                        let operand_is_interface = self
                            .static_type_of(expr, frame, me)
                            .is_some_and(|operand| match &operand {
                                TypeExpr::Named {
                                    name: operand_name, ..
                                } => self.is_interface(operand_name),
                                _ => false,
                            });
                        if operand_is_interface {
                            return Ok(
                                if self.type_is_a(&self.instances[index].type_name.clone(), name) {
                                    Value::Object(index)
                                } else {
                                    Value::Void
                                },
                            );
                        }
                    }
                }
                Ok(value)
            }
            Expr::SetOfValues { ty, full, .. } => {
                Ok(Value::Set(vec![self.reflected_type_range(ty, *full)?]))
            }
            Expr::BitSlice {
                base,
                high,
                low,
                span,
            } => {
                let Value::Int(value) = self.eval(base, frame, me)? else {
                    return Err(self.error("E0402", "bit slice expects an integer", *span));
                };
                let Value::Int(h) = self.eval(high, frame, me)? else {
                    return Err(self.error("E0402", "slice bound must be an integer", *span));
                };
                let Value::Int(l) = self.eval(low, frame, me)? else {
                    return Err(self.error("E0402", "slice bound must be an integer", *span));
                };
                if l < 0 || h < l || h >= 127 {
                    return Err(self.error("E0402", "bit slice range invalid", *span));
                }
                let width = (h - l + 1) as u32;
                let mask: i128 = if width >= 127 {
                    -1
                } else {
                    (1i128 << width) - 1
                };
                Ok(Value::Int((value >> l) & mask))
            }
            Expr::InSet { element, set, span } => {
                let value = self.eval_with_hint(None, element, frame, me)?;
                let contained = match set {
                    crate::ast::InSetExpr::Items(items) => {
                        if let Value::List(list) = &value {
                            // A bracket literal denotes a set: repetition on
                            // the left does not consume a distinct set member.
                            let mut candidates = Vec::with_capacity(items.len());
                            for item in items {
                                candidates.push(self.eval_with_hint(None, item, frame, me)?);
                            }
                            let values = list.items.borrow().clone();
                            self.list_membership(&values, &candidates, false, *span)?
                        } else {
                            let mut found = false;
                            for item in items {
                                let item_value = self.eval_with_hint(None, item, frame, me)?;
                                if self.membership_equal(&value, &item_value, *span)? {
                                    found = true;
                                    break;
                                }
                            }
                            found
                        }
                    }
                    crate::ast::InSetExpr::Range(low, high) => {
                        let low = self.set_literal_bound(low, frame, me, *span)?;
                        let high = self.set_literal_bound(high, frame, me, *span)?;
                        self.set_membership(&value, &[(low, high)], *span)?
                    }
                    crate::ast::InSetExpr::Expr(set_expr) => {
                        let container = self.eval_with_hint(None, set_expr, frame, me)?;
                        match container {
                            Value::Set(intervals) => self.set_membership(&value, &intervals, *span)?,
                            Value::List(list) => {
                                let items = list.items.borrow().clone();
                                if let Value::List(left) = &value {
                                    let values = left.items.borrow().clone();
                                    self.list_membership(&values, &items, true, *span)?
                                } else {
                                    self.list_membership(&[value], &items, false, *span)?
                                }
                            }
                            other => return Err(self.error(
                                "E0402",
                                format!("'in' expects a set or list, got {}", self.value_kind(&other)),
                                *span,
                            )),
                        }
                    }
                };
                Ok(Value::Bool(contained))
            }
            Expr::SetLiteral { items, span } => self.eval_set_literal(items, *span, frame, me),
            Expr::IsA {
                expr,
                ty,
                binding,
                negated,
                span,
            } => {
                let value = self.eval(expr, frame, me)?;
                let is_a = self.value_is_a(&value, ty, *span)?;
                // A true `is a T (v)` binds the matched value to `v` for
                // the surrounding statement's body — the `if` condition
                // evaluates before its block, so the binding is in place
                // when the branch runs.
                if is_a
                    && !*negated
                    && let Some(name) = binding
                {
                    frame.locals.insert(name.clone(), value);
                }
                Ok(Value::Bool(is_a != *negated))
            }
            Expr::InTable {
                tuple,
                rows,
                negated,
                span,
            } => {
                // 4.11.8: the tuple matches a row when every element
                // matches — a scalar row element by `==`, a set row
                // element by membership. The first matching row decides;
                // `not` negates the result.
                let mut values = Vec::with_capacity(tuple.len());
                for element in tuple {
                    values.push(self.eval(element, frame, me)?);
                }
                let mut matched = false;
                'rows: for row in rows {
                    for (element, value) in row.iter().zip(values.iter()) {
                        if !self.row_element_matches(element, value, frame, me, *span)? {
                            continue 'rows;
                        }
                    }
                    matched = true;
                    break;
                }
                Ok(Value::Bool(matched != *negated))
            }
            Expr::Evaluate {
                ty,
                var,
                body,
                span,
            } => {
                // 4.17.7: the actions run; the named variable's value
                // after the block is the expression's value. The variable
                // is visible only inside the block (it shadows an outer
                // name of the same spelling and is removed afterwards)
                // and starts at its type's default. `wait`/`sync`/`return`
                // are rejected at parse time (E0123).
                let result_ty = match ty {
                    Some(ty) => ty.clone(),
                    // Type inference v1: the declared type of the
                    // assignment/`var` target or of the call's parameter,
                    // threaded through `expected_type` by those eval
                    // sites. E0122 is raised here — where the inference
                    // contexts actually resolve — not at parse time; the
                    // parser accepts the untyped form because it cannot
                    // know the surrounding declaration's type.
                    None => match self.expected_type.clone() {
                        Some(ty) => ty,
                        None => {
                            return Err(self.error(
                                "E0122",
                                "evaluate: result type cannot be inferred; write `evaluate <type> { ... }`",
                                *span,
                            ));
                        }
                    },
                };
                let var_name = var.clone().unwrap_or_else(|| "value".to_owned());
                let saved_local = frame
                    .locals
                    .insert(var_name.clone(), self.default_for(&result_ty));
                let saved_type = frame.local_types.insert(var_name.clone(), result_ty);
                // The hint does not flow into the block: the body's own
                // evaluates infer from their own contexts.
                let saved_hint = self.expected_type.take();
                let flow = self.exec_block(body, frame, me);
                self.expected_type = saved_hint;
                match saved_type {
                    Some(ty) => {
                        frame.local_types.insert(var_name.clone(), ty);
                    }
                    None => {
                        frame.local_types.remove(&var_name);
                    }
                }
                let value = frame.locals.get(&var_name).cloned();
                match saved_local {
                    Some(value) => {
                        frame.locals.insert(var_name.clone(), value);
                    }
                    None => {
                        frame.locals.remove(&var_name);
                    }
                }
                flow?;
                Ok(value.unwrap_or(Value::Void))
            }
            Expr::Select { arms, span } => self.eval_action_select(arms, frame, me, *span),
            Expr::AnnotationTypeRef { name, span } => {
                // A bare `@name` has no value (clause 35.4): the
                // annotation type exists as the receiver of its API
                // methods, which the member-access arm dispatches
                // before evaluating its object.
                Err(self.error(
                    "E0402",
                    format!("annotation type '@{name}' has no value — call one of its methods (@{name}.get_all_annotations(), clause 35.4)"),
                    *span,
                ))
            }
            Expr::New { ty, inits, span } => {
                // `new [<type>] [with { .. }]` (clause 6.3): a typed
                // creation instantiates the named type — the
                // monomorphized template instance's canonical name for a
                // template reference — and runs the `with` assignments
                // against the fresh instance. An untyped `new` creates
                // with a named contextual type supplied by a declaration,
                // assignment, parameter, return or list element. Missing
                // instance contexts retain the explicit runtime diagnostic.
                let context = self.expected_type.as_ref().and_then(|hint| self.resolved_hint_type(hint, 0));
                let context = match context {
                    Some(TypeExpr::List { element, .. }) if ty.is_none() => Some(*element),
                    other => other,
                };
                let inferred = ty.as_ref().or(context.as_ref());
                let new_name = inferred.and_then(|ty| self.creation_type_name(ty)).ok_or_else(|| {
                    self.error("E0402", if ty.is_none() { "untyped 'new' requires a named instance type context" } else { "'new' supports named and template-instance types only" }, *span)
                })?;
                if self.depth > 100 {
                    return Ok(Value::Void);
                }
                // The 32.2 instance iterator (T11.2): `new
                // instance_iterator` mints an unstarted iterator — the
                // one reflection surface constructed for real. `start()`
                // / `start_all()` root it afterwards.
                if new_name == "instance_iterator" {
                    return Ok(Value::InstanceIterator(Rc::new(RefCell::new(
                        InstanceIteratorState {
                            visits: Vec::new(),
                            root_label: String::new(),
                            started: false,
                            cursor: None,
                        },
                    ))));
                }
                // The clause 33 resource-sharing structs: `new
                // semaphore` / `new rdv_semaphore` / `new locker` mint
                // the sync object — a semaphore carries 0 available
                // resources under a MAX_INT maximum, an rdv_semaphore
                // stays at 0/0, a locker starts free. They have no
                // members to initialize.
                let sync_kind = match new_name.as_str() {
                    "semaphore" => Some(SyncKind::Semaphore),
                    "rdv_semaphore" => Some(SyncKind::RdvSemaphore),
                    "locker" => Some(SyncKind::Locker),
                    _ => None,
                };
                if let Some(kind) = sync_kind {
                    if !inits.is_empty() {
                        return Err(self.error(
                            "E0402",
                            format!("'{new_name}' has no members to initialize"),
                            *span,
                        ));
                    }
                    return Ok(Value::Sync(Rc::new(RefCell::new(SyncState::new(kind)))));
                }
                // The recognised clause 32.1/32.2 reflection types
                // (T11.1): the construction stub — recognised, with the
                // clause in the message, instead of an unknown-type
                // error. Only the base instance_iterator above is
                // constructed for real.
                if let Some(clause) = crate::builtins::reflection_type_clause(&new_name) {
                    return Err(self.error(
                        "E0419",
                        format!("'{new_name}' is recognised (clause {clause}) but not implemented in this stage"),
                        *span,
                    ));
                }
                // Clause 5.2.9: no object is *of* an interface type — an
                // interface-typed value points at an instance of a
                // struct that implements it, so `new <interface>` has no
                // instance to create.
                if self.is_interface(&new_name) {
                    return Err(self.error(
                        "E0402",
                        format!("cannot instantiate interface '{new_name}' (clause 5.2.9)"),
                        *span,
                    ));
                }
                // Clause 35.2: `new` is not allowed for an annotation
                // type — the annotation exists as metadata recorded on
                // declarations and members, not as an instance.
                if self.annotation_types.contains_key(&new_name) {
                    return Err(self.error(
                        "E0402",
                        format!(
                            "cannot instantiate annotation type '{new_name}' — 'new' is not allowed for annotations (clause 35.2)"
                        ),
                        *span,
                    ));
                }
                self.depth += 1;
                let saved_hint = self.expected_type.take();
                let index = self.instantiate(&new_name);
                let mut frame = Frame::default();
                let flow = self.exec_block(inits, &mut frame, Some(index));
                self.expected_type = saved_hint;
                self.depth -= 1;
                let flow = flow?;
                // The `with` block is an assignment list; a `stop_run`
                // inside it unwinds the run like any other statement.
                if matches!(flow, Flow::Stop) {
                    self.stop_requested = true;
                }
                Ok(Value::Object(index))
            }
            Expr::HdlPath { path, span } => {
                if self.hdl.is_none() {
                    return Err(self.error(
                        "E0408",
                        "no simulator loaded — call hdl_load first",
                        *span,
                    ));
                }
                let cycle = self.cycle;
                match self.hdl.as_mut().unwrap().get(path, cycle) {
                    Ok(value) => Ok(Value::Int(value)),
                    Err(msg) => Err(self.error("E0408", msg, *span)),
                }
            }
            Expr::StaticAccess {
                type_name,
                member,
                span,
                ..
            } => {
                // `Type::field` (clause 4.17.4): the shared per-type
                // occurrence from the static store. The well-formedness
                // pass has validated that the member is a static member
                // declared in exactly `Type`; a missing store entry here
                // means the store was never initialized for it (a static
                // inside a template body — a documented gap) or the
                // member is a static method used as a value.
                self.read_static_field(type_name, member, *span)
            }
            // A 10.5.8 chosen_from constraint is not an evaluatable
            // expression: it is applied by `gen` when its target is
            // generated. Reaching evaluation means it fired outside that
            // protocol (an unsupported shape, or outside a keep).
            Expr::ChosenFrom { span, .. } => Err(self.error(
                "E0402",
                "chosen_from is only a keep-constraint form (10.5.8); it is applied when its target is generated",
                *span,
            )),
        }
    }

    fn membership_equal(
        &mut self,
        left: &Value,
        right: &Value,
        span: crate::ast::Span,
    ) -> Result<bool, ExecError> {
        Ok(matches!(
            self.apply_binary(
                BinaryOp::Eq,
                left.clone(),
                right.clone(),
                span,
                &Precision::unbounded()
            )?,
            Value::Bool(true)
        ))
    }

    /// List containment is order-independent and respects multiplicity
    /// (4.11.6). Snapshot inputs before comparisons, which can dispatch
    /// custom numeric methods and mutate their original lists.
    fn list_membership(
        &mut self,
        values: &[Value],
        candidates: &[Value],
        consume: bool,
        span: crate::ast::Span,
    ) -> Result<bool, ExecError> {
        if !consume {
            for value in values {
                let mut found = false;
                for candidate in candidates {
                    if self.membership_equal(value, candidate, span)? {
                        found = true;
                        break;
                    }
                }
                if !found {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        // Find a distinct match for every left item. A greedy first match
        // is insufficient: mixed int/real comparisons can round two distinct
        // integers to one real. Iterative augmenting paths can move an earlier
        // match without recursion or mutating either input list.
        let mut left_matches = vec![None; values.len()];
        let mut right_matches: Vec<Option<usize>> = vec![None; candidates.len()];
        for root in 0..values.len() {
            let mut parents: Vec<Option<usize>> = vec![None; candidates.len()];
            let mut queue = std::collections::VecDeque::from([root]);
            let mut free = None;
            'search: while let Some(left) = queue.pop_front() {
                for (right, candidate) in candidates.iter().enumerate() {
                    if parents[right].is_some()
                        || !self.membership_equal(&values[left], candidate, span)?
                    {
                        continue;
                    }
                    parents[right] = Some(left);
                    if let Some(owner) = right_matches[right] {
                        queue.push_back(owner);
                    } else {
                        free = Some(right);
                        break 'search;
                    }
                }
            }
            let Some(mut right) = free else {
                return Ok(false);
            };
            loop {
                let left = parents[right].expect("the augmenting path visited this candidate");
                let previous = left_matches[left].replace(right);
                right_matches[right] = Some(left);
                match previous {
                    Some(previous) => right = previous,
                    None => break,
                }
            }
        }
        Ok(true)
    }

    fn set_membership(
        &self,
        value: &Value,
        intervals: &[(i128, i128)],
        span: crate::ast::Span,
    ) -> Result<bool, ExecError> {
        // Values of a contained list are tested independently against the
        // set; list multiplicity is relevant only against another list.
        let scalar = |value: &Value| -> Result<bool, ExecError> {
            let index = match value {
                Value::Int(value) => Some(*value),
                Value::Bool(value) => Some(*value as i128),
                Value::Enum { type_name, name } => self.enumeral_index(type_name, name),
                _ => None,
            }
            .ok_or_else(|| {
                self.error(
                    "E0402",
                    "set membership expects an integer, boolean or enumerand",
                    span,
                )
            })?;
            Ok(intervals
                .iter()
                .any(|(low, high)| *low <= index && index <= *high))
        };
        if let Value::List(list) = value {
            for item in list.items.borrow().iter() {
                if !scalar(item)? {
                    return Ok(false);
                }
            }
            Ok(true)
        } else {
            scalar(value)
        }
    }

    /// The runtime half of `expr is [not] a <type>` (clause 4.17.1). Scalar
    /// kinds match by value shape (integers are one runtime value, so
    /// `is a int` and `is a uint` both accept it); named types match by
    /// declared name, walking `like` bases — subtype-aware dispatch is a
    /// later milestone.
    fn value_is_a(
        &self,
        value: &Value,
        ty: &TypeExpr,
        span: crate::ast::Span,
    ) -> Result<bool, ExecError> {
        match ty {
            TypeExpr::Scalar { base, .. } => Ok(matches!(
                (base, value),
                (
                    ScalarBase::Int
                        | ScalarBase::Uint
                        | ScalarBase::Longint
                        | ScalarBase::Longuint
                        | ScalarBase::Bit
                        | ScalarBase::Byte
                        | ScalarBase::Nibble
                        | ScalarBase::Time,
                    Value::Int(_)
                ) | (ScalarBase::Bool, Value::Bool(_))
                    | (ScalarBase::Real, Value::Real(_))
                    | (ScalarBase::String, Value::Str(_))
            )),
            TypeExpr::List { .. } => Ok(matches!(value, Value::List(_))),
            TypeExpr::Named { name, .. } => Ok(match value {
                Value::Object(index) => {
                    // Clause 5.7.1: `is a <interface>` holds for an
                    // instance whose type implements the interface
                    // (directly or through inheritance); for a struct
                    // type name the `like` walk decides.
                    if self.is_interface(name) {
                        self.implements_interface(&self.instances[*index].type_name.clone(), name)
                    } else {
                        self.type_is_a(&self.instances[*index].type_name, name)
                    }
                }
                Value::Enum { type_name, .. } => self.type_is_a(type_name, name),
                _ => false,
            }),
            TypeExpr::WhenQualified {
                value: modifier,
                base,
                ..
            } => {
                let Some(view_name) = when_view_name(modifier, base) else {
                    return Ok(false);
                };
                Ok(match value {
                    Value::Object(index) => {
                        let declared_view =
                            self.type_is_a(&self.instances[*index].type_name, &view_name);
                        self.types.iter().find(|ty| ty.name == view_name).map_or(
                            declared_view,
                            |view| {
                                self.instance_in_view_family(*index, view)
                                    && self.instance_matches_view(*index, view, declared_view)
                            },
                        )
                    }
                    _ => false,
                })
            }
            // A template reference names a template instance; instances
            // come from monomorphization (a later milestone).
            TypeExpr::TemplateRef { name, args, .. } => Ok(match value {
                Value::Object(index) => self.type_is_a(
                    &self.instances[*index].type_name,
                    &crate::ast::template_instance_name(name, args),
                ),
                _ => false,
            }),
            // `typeof()`/`typeof_item()` placeholders resolve during
            // elaboration (5.9); an `is a` against an unresolved one has
            // no static type to check against.
            TypeExpr::TypeOf { span, .. } | TypeExpr::TypeOfItem { span, .. } => Err(self.error(
                "E0402",
                "'is a' against an unresolved typeof() type is not supported",
                *span,
            )),
            // A formal, a width-qualified formal or a value actual never
            // reaches a resolved `is a` check.
            TypeExpr::Formal { .. } | TypeExpr::FormalWidth { .. } | TypeExpr::Value { .. } => {
                Ok(false)
            }
            TypeExpr::InlineEnum { .. } => Err(self.error(
                "E0402",
                "'is a' with an inline enumeral type is not supported",
                span,
            )),
        }
    }

    /// Whether `name` is `target` or a `like` descendant of it.
    fn type_is_a(&self, name: &str, target: &str) -> bool {
        let mut current = name;
        for _ in 0..=self.types.len() {
            if current == target {
                return true;
            }
            let Some(declared) = self.types.iter().find(|t| t.name == current) else {
                return false;
            };
            match &declared.base {
                Some(base) => current = base.as_str(),
                None => return false,
            }
        }
        false
    }

    /// Whether `name` declares an interface (clause 6.13).
    fn is_interface(&self, name: &str) -> bool {
        self.types
            .iter()
            .any(|t| t.name == name && t.kind == DeclarationKind::Interface)
    }

    /// Whether interface `name` is `target` or inherits from it (clause
    /// 6.13: an interface includes all of its `like` bases' members).
    fn interface_is_a(&self, name: &str, target: &str) -> bool {
        let mut stack = vec![name.to_owned()];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(current) = stack.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            if current == target {
                return true;
            }
            if let Some(declared) = self
                .types
                .iter()
                .find(|t| t.name == current && t.kind == DeclarationKind::Interface)
            {
                for base in &declared.interface_bases {
                    stack.push(base.clone());
                }
            }
        }
        false
    }

    /// Whether the struct type `type_name` implements interface `iface`
    /// (clause 6.3): its composed `implementing` set contains the
    /// interface, or an interface that inherits it. The composed set
    /// carries the like-chain bases' and the extend blocks' interfaces,
    /// so subtypes implement their base's interfaces.
    fn implements_interface(&self, type_name: &str, iface: &str) -> bool {
        let Some(declared) = self.types.iter().find(|t| t.name == type_name) else {
            return false;
        };
        declared
            .implements
            .iter()
            .any(|implemented| *implemented == iface || self.interface_is_a(implemented, iface))
    }

    /// Evaluate `expr` with `hint` as the declared type expected of it —
    /// the inference context for an untyped `evaluate { ... }` (4.17.7).
    /// The hint is set for the call and restored on both outcomes, so a
    /// swallowed error cannot leak it into a later evaluation.
    fn eval_with_hint(
        &mut self,
        hint: Option<TypeExpr>,
        expr: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Value, ExecError> {
        let saved = std::mem::replace(&mut self.expected_type, hint);
        let result = self.eval(expr, frame, me);
        self.expected_type = saved;
        result
    }

    /// Resolve alias representations with the same finite bound as defaulting.
    fn resolved_hint_type(&self, ty: &TypeExpr, depth: usize) -> Option<TypeExpr> {
        if depth > 64 {
            return None;
        }
        if let TypeExpr::Named { name, .. } = ty
            && let Some(declared) = self
                .types
                .iter()
                .find(|entry| entry.name == *name && entry.kind == DeclarationKind::Type)
            && let Some(underlying) = &declared.underlying
        {
            return self.resolved_hint_type(underlying, depth + 1);
        }
        Some(ty.clone())
    }

    fn creation_type_name(&self, ty: &TypeExpr) -> Option<String> {
        Self::statement_type_name(&self.resolved_hint_type(ty, 0)?)
    }

    /// Recover a stable declaration kind for an inferred local. Empty or
    /// heterogeneous lists and unknown value families supply no type hint.
    fn value_type_hint(&self, value: &Value, depth: usize) -> Option<TypeExpr> {
        self.value_type_hint_cached(value, depth, &mut BTreeMap::new())
    }

    fn value_type_hint_cached(
        &self,
        value: &Value,
        depth: usize,
        lists: &mut BTreeMap<usize, Option<TypeExpr>>,
    ) -> Option<TypeExpr> {
        if depth > 16 {
            return None;
        }
        let span = origin_span();
        let scalar = |base| TypeExpr::Scalar {
            base,
            width: None,
            span,
        };
        Some(match value {
            Value::Int(_) => scalar(ScalarBase::Int),
            Value::Bool(_) => scalar(ScalarBase::Bool),
            Value::Real(_) => scalar(ScalarBase::Real),
            Value::Str(_) => scalar(ScalarBase::String),
            Value::Object(index) => TypeExpr::Named {
                name: self.instances.get(*index)?.type_name.clone(),
                span,
            },
            Value::Enum { type_name, .. } if self.types.iter().any(|ty| ty.name == *type_name) => {
                TypeExpr::Named {
                    name: type_name.clone(),
                    span,
                }
            }
            Value::List(list) => {
                let identity = Rc::as_ptr(&list.items) as usize;
                if let Some(cached) = lists.get(&identity) {
                    return cached.clone();
                }
                lists.insert(identity, None); // Includes an in-progress cycle.
                let items = list.items.borrow();
                let first = self.value_type_hint_cached(items.first()?, depth + 1, lists)?;
                if !items.iter().skip(1).all(|item| {
                    self.value_type_hint_cached(item, depth + 1, lists).as_ref() == Some(&first)
                }) {
                    return None;
                }
                let result = TypeExpr::List {
                    element: Box::new(first),
                    key: None,
                    span,
                };
                lists.insert(identity, Some(result.clone()));
                result
            }
            Value::Set(_) => TypeExpr::Named {
                name: "set".to_owned(),
                span,
            },
            Value::InstanceIterator(_) => TypeExpr::Named {
                name: "instance_iterator".to_owned(),
                span,
            },
            _ => return None,
        })
    }

    /// Resolve context types without evaluating any receiver/index/argument.
    fn contextual_type_of(
        &self,
        expr: &Expr,
        frame: &Frame,
        me: Option<usize>,
    ) -> Option<TypeExpr> {
        self.context_type_of(expr, frame, me, 0)
    }

    fn static_type_of(&self, expr: &Expr, frame: &Frame, me: Option<usize>) -> Option<TypeExpr> {
        let owner = me
            .map(|index| self.instances[index].type_name.as_str())
            .or(self.static_context.as_deref())
            .unwrap_or("");
        let resolve = |owner: &str, ty: &TypeExpr| {
            crate::coverage::constant_scalar_type(self.types, owner, ty)
                .unwrap_or_else(|| ty.clone())
        };
        match expr {
            Expr::Ident { name, .. } => {
                if let Some(ty) = frame.local_types.get(name) {
                    return Some(resolve(owner, ty));
                }
                if let Some(index) = me {
                    if let Some((_, field)) =
                        self.subtype_field_slot(index, frame.method_owner.as_deref(), name)
                    {
                        return Some(resolve(owner, &field.ty));
                    }
                    let type_name = &self.instances[index].type_name;
                    let types: &[crate::elab::ElaboratedType] = self.types;
                    return types
                        .iter()
                        .find(|t| t.name == *type_name)
                        .and_then(|t| t.fields.iter().find(|f| f.name == *name))
                        .map(|f| resolve(type_name, &f.ty));
                }
                None
            }
            Expr::MemberAccess { object, name, .. } => {
                if let Some(index) = me
                    && self.peek_statement_receiver(object, frame, me) == Some(index)
                    && let Some((_, field)) =
                        self.subtype_field_slot(index, frame.method_owner.as_deref(), name)
                {
                    return Some(resolve(owner, &field.ty));
                }
                let base = self.static_type_of(object, frame, me)?;
                let type_name = match base {
                    TypeExpr::Named { name, .. } => name,
                    TypeExpr::WhenQualified { value, base, .. } => when_view_name(&value, &base)?,
                    _ => return None,
                };
                let types: &[crate::elab::ElaboratedType] = self.types;
                types
                    .iter()
                    .find(|t| t.name == type_name)
                    .and_then(|t| t.fields.iter().find(|f| f.name == *name))
                    .map(|f| resolve(&type_name, &f.ty))
            }
            Expr::StaticAccess {
                type_name, member, ..
            } => {
                let owner = self.static_field_owner_from(type_name, member)?;
                let field = self
                    .static_fields
                    .get(&owner)?
                    .iter()
                    .find(|field| field.name == *member)?;
                Some(resolve(&owner, &field.ty))
            }
            _ => None,
        }
    }

    fn context_type_of(
        &self,
        expr: &Expr,
        frame: &Frame,
        me: Option<usize>,
        depth: usize,
    ) -> Option<TypeExpr> {
        if depth > 64 {
            return None;
        }
        match expr {
            Expr::Ident { name, span } => {
                if name == "me" || name == "self" {
                    return Some(TypeExpr::Named {
                        name: frame
                            .method_owner
                            .clone()
                            .unwrap_or(self.instances.get(me?)?.type_name.clone()),
                        span: *span,
                    });
                }
                if let Some(ty) = frame.local_types.get(name) {
                    return Some(ty.clone());
                }
                // An inferred local shadows owner fields even when its value
                // has no recoverable shape. Never borrow a hidden field's type.
                if let Some(value) = frame.locals.get(name) {
                    return self.value_type_hint(value, 0);
                }
                if let Some(index) = me {
                    if let Some((_, field)) =
                        self.subtype_field_slot(index, frame.method_owner.as_deref(), name)
                    {
                        return Some(field.ty.clone());
                    }
                    let owner = &self.instances[index].type_name;
                    if let Some(field) = self
                        .types
                        .iter()
                        .find(|ty| ty.name == *owner)
                        .and_then(|ty| ty.fields.iter().find(|field| field.name == *name))
                    {
                        return Some(field.ty.clone());
                    }
                }
                if let Some(owner) = self.bare_static_field_owner(me, name) {
                    return self
                        .static_fields
                        .get(&owner)?
                        .iter()
                        .find(|field| field.name == *name)
                        .map(|field| field.ty.clone());
                }
                None
            }
            Expr::MemberAccess { object, name, .. }
            | Expr::QualifiedField {
                base: object,
                field: name,
                ..
            } => {
                let base = self.context_type_of(object, frame, me, depth + 1)?;
                let owner = self.creation_type_name(&base)?;
                self.types
                    .iter()
                    .find(|ty| ty.name == owner)?
                    .fields
                    .iter()
                    .find(|field| field.name == *name)
                    .map(|field| field.ty.clone())
            }
            Expr::StaticAccess {
                type_name, member, ..
            } => self
                .static_fields
                .get(type_name)?
                .iter()
                .find(|field| field.name == *member)
                .map(|field| field.ty.clone()),
            Expr::Index { base, .. } => match self
                .resolved_hint_type(&self.context_type_of(base, frame, me, depth + 1)?, 0)?
            {
                TypeExpr::List { element, .. } => Some(*element),
                _ => None,
            },
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                let left = self.resolved_hint_type(
                    &self.context_type_of(then_expr, frame, me, depth + 1)?,
                    0,
                )?;
                let right = self.resolved_hint_type(
                    &self.context_type_of(else_expr, frame, me, depth + 1)?,
                    0,
                )?;
                (left.render() == right.render()).then_some(left)
            }
            Expr::ListConcat { items, .. } => {
                let mut element: Option<TypeExpr> = None;
                for item in items {
                    let kind = self.resolved_hint_type(
                        &self.context_type_of(item, frame, me, depth + 1)?,
                        0,
                    )?;
                    let kind = match kind {
                        TypeExpr::List { element, .. } => *element,
                        kind => kind,
                    };
                    if element
                        .as_ref()
                        .is_some_and(|previous| previous.render() != kind.render())
                    {
                        return None;
                    }
                    element = Some(kind);
                }
                Some(TypeExpr::List {
                    element: Box::new(element?),
                    key: None,
                    span: expr.span(),
                })
            }
            Expr::Paren { expr, .. } => self.context_type_of(expr, frame, me, depth + 1),
            Expr::New { ty: Some(ty), .. } | Expr::Evaluate { ty: Some(ty), .. } => {
                Some(ty.clone())
            }
            Expr::Call { callee, .. } => {
                let method = if let Expr::MemberAccess { object, name, .. } = callee.as_ref() {
                    let receiver = self.context_type_of(object, frame, me, depth + 2)?;
                    if let Some(TypeExpr::List { element, .. }) =
                        self.resolved_hint_type(&receiver, 0)
                    {
                        match name.as_str() {
                            "key" | "top" | "top0" | "pop" | "pop0" | "first" | "last" | "min"
                            | "max" => return Some(*element),
                            "copy" | "reverse" | "get_indices" => return Some(receiver),
                            _ => {}
                        }
                    }
                    self.context_named_method(&self.creation_type_name(&receiver)?, name, false)
                } else {
                    self.context_method(callee, frame, me, depth + 1)
                };
                method?.return_type.clone()
            }
            _ => None,
        }
    }

    fn bare_static_method_owner(&self, name: &str) -> Option<&str> {
        crate::elab::inherited_static_method_owner(
            self.types,
            self.static_methods,
            self.static_context.as_deref()?,
            name,
        )
    }

    fn context_method(
        &self,
        callee: &Expr,
        frame: &Frame,
        me: Option<usize>,
        depth: usize,
    ) -> Option<&'a MethodDecl> {
        if depth > 64 {
            return None;
        }
        let (owner, name, is_static) = match callee {
            Expr::Ident { name, .. } if !crate::builtins::is_builtin_routine(name) => {
                if let Some(index) = me {
                    (self.instances.get(index)?.type_name.clone(), name, false)
                } else {
                    (self.bare_static_method_owner(name)?.to_owned(), name, true)
                }
            }
            Expr::MemberAccess { object, name, .. }
            | Expr::QualifiedField {
                base: object,
                field: name,
                ..
            } => {
                let ty = self.context_type_of(object, frame, me, depth + 1)?;
                (self.creation_type_name(&ty)?, name, false)
            }
            Expr::StaticAccess {
                type_name, member, ..
            } => (type_name.clone(), member, true),
            _ => return None,
        };
        self.context_named_method(&owner, name, is_static)
    }

    fn context_named_method(
        &self,
        owner: &str,
        name: &str,
        is_static: bool,
    ) -> Option<&'a MethodDecl> {
        let methods = if is_static {
            self.static_methods.get(owner)?
        } else {
            &self.types.iter().find(|ty| ty.name == owner)?.methods
        };
        methods
            .iter()
            .find(|method| method.name == name && method.modifier.is_none())
            .or_else(|| methods.iter().find(|method| method.name == name))
    }

    /// The parameter types of a called method, one per argument position
    /// (`None` where the parameter is untyped, the callee is a builtin,
    /// or the callee cannot be resolved — the call itself reports its
    /// own error in those cases). The inference context for an untyped
    /// `evaluate { ... }` in an argument (4.17.7).
    fn call_arg_hints(
        &self,
        callee: &Expr,
        arg_count: usize,
        frame: &Frame,
        me: Option<usize>,
    ) -> Vec<Option<TypeExpr>> {
        let method = self.context_method(callee, frame, me, 0);
        (0..arg_count)
            .map(|position| {
                method
                    .and_then(|method| method.params.get(position))
                    .and_then(|parameter| parameter.ty.clone())
            })
            .collect()
    }

    /// Whether one `in_table` row element matches the tuple element's
    /// value (clause 4.11.8): a scalar element by `==`, a set element by
    /// membership. A tuple element and a row element of incompatible
    /// kinds (integer vs string, enumerals of different types, a range
    /// against a non-integer, ...) report `E0412`.
    fn row_element_matches(
        &mut self,
        element: &crate::ast::TableElem,
        value: &Value,
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<bool, ExecError> {
        match element {
            crate::ast::TableElem::Scalar(expr) => {
                let other = self.eval(expr, frame, me)?;
                if !table_values_compatible(value, &other) {
                    return Err(self.error("E0412", "in_table element type mismatch", span));
                }
                Ok(matches!(
                    self.apply_binary(
                        BinaryOp::Eq,
                        value.clone(),
                        other,
                        span,
                        &Precision::unbounded(),
                    )?,
                    Value::Bool(true)
                ))
            }
            crate::ast::TableElem::Set(crate::ast::InSetExpr::Items(items)) => {
                for item in items {
                    let item_value = self.eval(item, frame, me)?;
                    if !table_values_compatible(value, &item_value) {
                        return Err(self.error("E0412", "in_table element type mismatch", span));
                    }
                    if matches!(
                        self.apply_binary(
                            BinaryOp::Eq,
                            value.clone(),
                            item_value,
                            span,
                            &Precision::unbounded(),
                        )?,
                        Value::Bool(true)
                    ) {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            crate::ast::TableElem::Set(crate::ast::InSetExpr::Range(low, high)) => {
                let Value::Int(v) = value else {
                    return Err(self.error("E0412", "in_table element type mismatch", span));
                };
                let (Value::Int(low), Value::Int(high)) =
                    (self.eval(low, frame, me)?, self.eval(high, frame, me)?)
                else {
                    return Err(self.error("E0402", "range bound must be an integer", span));
                };
                Ok(low <= *v && *v <= high)
            }
            // A general set expression: evaluate it to a set and test the
            // membership over its intervals (the item-wise shape's set
            // counterpart).
            crate::ast::TableElem::Set(crate::ast::InSetExpr::Expr(set_expr)) => {
                let container = self.eval(set_expr, frame, me)?;
                let Value::Set(intervals) = container else {
                    return Err(self.error(
                        "E0402",
                        "in_table set element does not evaluate to a set",
                        span,
                    ));
                };
                let Value::Int(v) = value else {
                    return Err(self.error("E0412", "in_table element type mismatch", span));
                };
                Ok(intervals.iter().any(|(lo, hi)| lo <= v && v <= hi))
            }
            crate::ast::TableElem::TypeSet { ty, full } => {
                self.type_set_contains(ty, *full, value, span)
            }
        }
    }

    /// Whether `value` is a member of the value set of `ty`
    /// (5.10.5/5.10.6, as an `in_table` row element): integers and
    /// booleans by index over the type's range, enumerals by their
    /// enumerand index over their own type's set. Any other pairing is
    /// `E0412`.
    fn type_set_contains(
        &self,
        ty: &TypeExpr,
        full: bool,
        value: &Value,
        span: crate::ast::Span,
    ) -> Result<bool, ExecError> {
        let range = self.reflected_type_range(ty, full)?;
        let index = match value {
            Value::Int(v) => {
                return Ok(range.0 <= *v && *v <= range.1);
            }
            Value::Bool(b) => i128::from(*b),
            Value::Enum { type_name, name } => {
                if type_set_key(ty).as_deref() != Some(type_name.as_str()) {
                    return Err(self.error("E0412", "in_table element type mismatch", span));
                }
                let types: &[crate::elab::ElaboratedType] = self.types;
                let Some(declared) = types.iter().find(|t| t.name == *type_name) else {
                    return Err(self.error("E0412", "in_table element type mismatch", span));
                };
                match declared.enumerals.iter().position(|e| e.name == *name) {
                    Some(index) => index as i128,
                    None => return Ok(false),
                }
            }
            _ => return Err(self.error("E0412", "in_table element type mismatch", span)),
        };
        Ok(range.0 <= index && index <= range.1)
    }

    fn apply_binary(
        &mut self,
        op: BinaryOp,
        lhs: Value,
        rhs: Value,
        span: crate::ast::Span,
        precision: &Precision,
    ) -> Result<Value, ExecError> {
        self.eval_action(|this| this.apply_binary_inner(op, lhs, rhs, span, precision))
    }

    fn apply_binary_inner(
        &mut self,
        op: BinaryOp,
        lhs: Value,
        rhs: Value,
        span: crate::ast::Span,
        precision: &Precision,
    ) -> Result<Value, ExecError> {
        use BinaryOp::*;
        let err = |kind: &str| {
            self.error(
                "E0402",
                format!("invalid operand ({kind}) for this operator"),
                span,
            )
        };
        // A custom numeric operand dispatches to its struct's numeric_i
        // methods (5.2.15, clause 31 — T7.3); the 5.6.3 precision
        // context does not apply to method-dispatched operators.
        if matches!(lhs, Value::Custom { .. }) || matches!(rhs, Value::Custom { .. }) {
            return self.apply_custom_binary(op, lhs, rhs, span);
        }
        match op {
            Eq | NotEq | IdentityEq | IdentityNe => {
                let equal = match (&lhs, &rhs) {
                    // The 5.6.3 context casts both operands into its
                    // width and signedness before the comparison — a
                    // ≤32-bit/64-bit unsigned context reads a negative
                    // value as its two's-complement bit pattern.
                    (Value::Int(a), Value::Int(b)) => {
                        let (a, b) = if precision.bits().is_some() {
                            (precision.cast_operand(*a), precision.cast_operand(*b))
                        } else {
                            (*a, *b)
                        };
                        a == b
                    }
                    (Value::Real(a), Value::Real(b)) => a == b,
                    (Value::Int(a), Value::Real(b)) | (Value::Real(b), Value::Int(a)) => {
                        *a as f64 == *b
                    }
                    (Value::Bool(a), Value::Bool(b)) => a == b,
                    (Value::Str(a), Value::Str(b)) => a == b,
                    (
                        Value::Enum {
                            type_name: ta,
                            name: na,
                        },
                        Value::Enum {
                            type_name: tb,
                            name: nb,
                        },
                    ) => ta == tb && na == nb,
                    (Value::Object(a), Value::Object(b)) => a == b,
                    // NULL comparisons (5.4.4.4): two null references are
                    // equal; an object never equals NULL. The regular
                    // value-vs-NULL comparison stays the type error it
                    // was.
                    (Value::Void, Value::Void) => true,
                    (Value::Object(_), Value::Void) | (Value::Void, Value::Object(_)) => false,
                    // The regular `==` on lists is item-by-item (4.11.4's
                    // contrast with `list_ptr==`).
                    (Value::List(a), Value::List(b)) => lists_equal(a, b, 0),
                    // Set equality (5.2.12): the same canonical
                    // intervals — whatever produced each set (a literal,
                    // the set algebra, or the clause 29.13 rgf_get_range
                    // query).
                    (Value::Set(a), Value::Set(b)) => a == b,
                    _ => return Err(err("comparison")),
                };
                // `===`/`!==` are treated as `==`/`!=` in this subset: value
                // identity for references is not distinguished yet.
                Ok(Value::Bool(match op {
                    Eq | IdentityEq => equal,
                    _ => !equal,
                }))
            }
            // `list_ptr==` / `!list_ptr=` (clause 4.11.4): object identity
            // of the two list operands. Both must be lists of the same
            // type — the declared element types, where both creation
            // sites recorded them, must match, and either operand that is
            // not a list reports `E0411`.
            ListPtrEq | ListPtrNe => {
                let (Value::List(a), Value::List(b)) = (&lhs, &rhs) else {
                    return Err(self.error(
                        "E0411",
                        "list_ptr== operands must be lists of the same type",
                        span,
                    ));
                };
                if let (Some(ta), Some(tb)) = (&a.element, &b.element) {
                    if ta != tb {
                        return Err(self.error(
                            "E0411",
                            "list_ptr== operands must be lists of the same type",
                            span,
                        ));
                    }
                } else {
                    return Err(self.error(
                        "E0411",
                        "list_ptr== operands must have known list types",
                        span,
                    ));
                }
                let same = Rc::ptr_eq(&a.items, &b.items);
                Ok(Value::Bool(if op == ListPtrEq { same } else { !same }))
            }
            Lt | Le | Gt | Ge => {
                use std::cmp::Ordering::*;
                let ordering = match (&lhs, &rhs) {
                    // The context cast applies to comparisons as well
                    // (5.6.3): rule (b)'s unsigned 64-bit context makes
                    // `longint -1 < longuint 1` FALSE.
                    (Value::Int(a), Value::Int(b)) => {
                        let (a, b) = if precision.bits().is_some() {
                            (precision.cast_operand(*a), precision.cast_operand(*b))
                        } else {
                            (*a, *b)
                        };
                        a.cmp(&b)
                    }
                    (Value::Real(a), Value::Real(b)) => {
                        a.partial_cmp(b).ok_or_else(|| err("comparison"))?
                    }
                    (Value::Int(a), Value::Real(b)) => (*a as f64)
                        .partial_cmp(b)
                        .ok_or_else(|| err("comparison"))?,
                    (Value::Real(a), Value::Int(b)) => a
                        .partial_cmp(&(*b as f64))
                        .ok_or_else(|| err("comparison"))?,
                    (Value::Str(a), Value::Str(b)) => a.cmp(b),
                    _ => return Err(err("comparison")),
                };
                Ok(Value::Bool(match op {
                    Lt => ordering == Less,
                    Le => ordering != Greater,
                    Gt => ordering == Greater,
                    Ge => ordering != Less,
                    _ => unreachable!(),
                }))
            }
            Add | Sub | Mul => match (&lhs, &rhs) {
                (Value::Int(a), Value::Int(b)) => {
                    // A ≤32-bit/64-bit context computes and truncates at
                    // its width (5.6.3's rules (a)/(b)); unbounded keeps
                    // the full i128 result.
                    let (a, b) = if precision.bits().is_some() {
                        (precision.cast_operand(*a), precision.cast_operand(*b))
                    } else {
                        (*a, *b)
                    };
                    let value = match op {
                        Add => a.wrapping_add(b),
                        Sub => a.wrapping_sub(b),
                        Mul => a.wrapping_mul(b),
                        _ => unreachable!(),
                    };
                    Ok(Value::Int(precision.cast_operand(value)))
                }
                _ => {
                    let Some(a) = as_f64(&lhs) else {
                        return Err(err("arithmetic"));
                    };
                    let Some(b) = as_f64(&rhs) else {
                        return Err(err("arithmetic"));
                    };
                    let value = match op {
                        Add => a + b,
                        Sub => a - b,
                        Mul => a * b,
                        _ => unreachable!(),
                    };
                    Ok(Value::Real(value))
                }
            },
            Div | Mod => match (&lhs, &rhs) {
                (Value::Int(a), Value::Int(b)) => {
                    // The context cast lands before the operation, so a
                    // wrapped-around unsigned dividend divides as its
                    // bit pattern (5.6.3's "operands are cast").
                    let (a, b) = if precision.bits().is_some() {
                        (precision.cast_operand(*a), precision.cast_operand(*b))
                    } else {
                        (*a, *b)
                    };
                    if b == 0 {
                        return Err(self.error("E0403", "division by zero", span));
                    }
                    let value = if op == Div {
                        a.checked_div(b)
                    } else {
                        a.checked_rem(b)
                    }
                    .ok_or_else(|| self.error("E0402", "integer division overflow", span))?;
                    Ok(Value::Int(precision.cast_operand(value)))
                }
                _ => {
                    let Some(a) = as_f64(&lhs) else {
                        return Err(err("arithmetic"));
                    };
                    let Some(b) = as_f64(&rhs) else {
                        return Err(err("arithmetic"));
                    };
                    Ok(Value::Real(if op == Div { a / b } else { a % b }))
                }
            },
            BitAnd | BitOr | BitXor | ShiftLeft | ShiftRight => {
                let (Value::Int(a), Value::Int(b)) = (&lhs, &rhs) else {
                    return Err(err("bitwise"));
                };
                if *b < 0 || *b >= 128 {
                    return Err(self.error("E0402", "shift amount out of range", span));
                }
                let (a, b) = if precision.bits().is_some() {
                    (precision.cast_operand(*a), *b)
                } else {
                    (*a, *b)
                };
                let value = match op {
                    BitAnd => a & b,
                    BitOr => a | b,
                    BitXor => a ^ b,
                    ShiftLeft => a.wrapping_shl(b as u32),
                    ShiftRight => a.wrapping_shr(b as u32),
                    _ => unreachable!(),
                };
                Ok(Value::Int(precision.cast_operand(value)))
            }
            Match | NotMatch => {
                let (Value::Str(text), Value::Str(pattern)) = (&lhs, &rhs) else {
                    return Err(err("string match"));
                };
                // Native patterns (clause 4.12.2) and `/.../` AWK-style
                // expressions (clause 4.12.3); see `crate::string_match`.
                let matched = match crate::string_match::string_match(text, pattern) {
                    Ok(matched) => matched,
                    Err(crate::string_match::PatternError::Invalid(message)) => {
                        return Err(self.error(
                            "E0410",
                            format!("invalid string-match pattern \"{pattern}\": {message}"),
                            span,
                        ));
                    }
                    Err(crate::string_match::PatternError::Unsupported(message)) => {
                        return Err(self.error(
                            "E0410",
                            format!("unsupported string-match pattern \"{pattern}\": {message}"),
                            span,
                        ));
                    }
                };
                // A successful match (of `~` or `!~`) replaces the `$0`-`$N`
                // captures; a failed match leaves them as they were.
                let matched = match matched {
                    Some(captures) => {
                        self.match_captures = captures;
                        true
                    }
                    None => false,
                };
                Ok(Value::Bool(if op == Match { matched } else { !matched }))
            }
            LogicalAnd | LogicalOr | Imply => unreachable!("handled with short-circuiting"),
        }
    }

    fn is_dynamic_subtype_field(&self, field: &crate::ast::Field) -> bool {
        !field.is_static
            && !self.is_unit_typed(&field.ty)
            && !self.is_non_generatable_builtin(&field.ty)
    }

    fn subtype_field_slot(
        &self,
        instance: usize,
        view: Option<&str>,
        name: &str,
    ) -> Option<((usize, usize), &'a crate::ast::Field)> {
        let view = view?;
        let nominal = &self.instances[instance].type_name;
        if view == nominal {
            return None;
        }
        let types = self.types;
        let mut owner = types.iter().position(|ty| ty.name == view)?;
        let mut slot = types[owner]
            .fields
            .iter()
            .position(|field| field.name == name)?;
        let declaration = &types[owner].fields[slot];
        if !self.is_dynamic_subtype_field(declaration) {
            return None;
        }
        if types
            .iter()
            .find(|ty| ty.name == *nominal)
            .is_some_and(|ty| {
                ty.fields
                    .iter()
                    .any(|field| field.name == name && field.name_span == declaration.name_span)
            })
        {
            return None;
        }
        // Inherited copies of one declaration share a slot. Sibling views
        // that introduce the same name each keep their own slot.
        for _ in 0..types.len() {
            let Some(parent) = types[owner]
                .base
                .as_deref()
                .and_then(|base| types.iter().position(|ty| ty.name == base))
            else {
                break;
            };
            let Some(parent_slot) = types[parent]
                .fields
                .iter()
                .position(|field| field.name == name && field.name_span == declaration.name_span)
            else {
                break;
            };
            owner = parent;
            slot = parent_slot;
        }
        Some(((owner, slot), declaration))
    }

    fn read_instance_field(
        &mut self,
        index: usize,
        view: Option<&str>,
        name: &str,
    ) -> Result<Option<Value>, ExecError> {
        let Some((slot, field)) = self.subtype_field_slot(index, view, name) else {
            return Ok(self.instances[index].get(name).cloned());
        };
        if let Some(value) = self.instances[index].subtype_fields.get(&slot) {
            return Ok(Some(value.clone()));
        }
        if field.no_gen || field.is_const || field.range_gen {
            let value = self.initial_field_value(field)?;
            self.instances[index].subtype_fields.insert(slot, value);
        } else {
            let declaring_view = &self.types[slot.0];
            let parent = declaring_view
                .base
                .as_deref()
                .and_then(|base| self.types.iter().find(|ty| ty.name == base));
            let field_start = parent.map_or(0, |ty| ty.fields.len());
            let constraint_start = parent.map_or(0, |ty| ty.constraints.len());
            let checkpoint = (self.instances.len(), self.instances[index].clone());
            let result = self.gen_subtype_fields(
                index,
                declaring_view,
                &declaring_view.fields[field_start..],
                &declaring_view.constraints[constraint_start..],
                false,
                None,
            );
            if let Err(error) = result {
                self.restore_generation_candidate(index, &checkpoint);
                if matches!(
                    error,
                    ExecError::Diagnostic(Diagnostic { code: "E0407", .. })
                ) {
                    return Err(self.error(
                        "E0407",
                        format!(
                            "no solution found for the constraints of field '{name}' in '{}'",
                            declaring_view.name
                        ),
                        field.name_span,
                    ));
                }
                return Err(error);
            }
        }
        Ok(self.instances[index].subtype_fields.get(&slot).cloned())
    }

    fn store_subtype_field(
        &mut self,
        index: usize,
        view: Option<&str>,
        name: &str,
        value: &Value,
        span: crate::ast::Span,
    ) -> Result<bool, ExecError> {
        let Some((slot, field)) = self.subtype_field_slot(index, view, name) else {
            return Ok(false);
        };
        let value = self.bind_slot_value(value.clone(), Some(&field.ty), span)?;
        self.instances[index].subtype_fields.insert(slot, value);
        Ok(true)
    }

    /// Read a subtype-qualified field (4.17.3): the accessed field must
    /// be provided by a when-subtype view of the instance's type whose
    /// when-of set contains every qualifier word, and the instance must
    /// currently match that subtype — otherwise `E0413` ("the field is
    /// not present").
    fn read_qualified_field(
        &mut self,
        index: usize,
        qualifiers: &[WhenQualifier],
        field: &str,
        field_span: crate::ast::Span,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let Some(view) = self.find_qualified_field_view(index, qualifiers, field) else {
            return Err(self.error(
                "E0401",
                format!(
                    "unknown field '{field}': no when-subtype view of the instance's type provides it under these qualifiers"
                ),
                span,
            ));
        };
        if !self.instance_matches_view(index, view, true) {
            return Err(self.error(
                "E0413",
                format!(
                    "field '{}' is not present: instance is not of subtype '{}'",
                    field, view.name
                ),
                span,
            ));
        }
        if let Some(value) = self.read_instance_field(index, Some(&view.name), field)? {
            return Ok(value);
        }
        self.materialize_qualified_field(index, view, field, field_span)?;
        Ok(self.instances[index]
            .get(field)
            .cloned()
            .unwrap_or(Value::Void))
    }

    /// The elaborated subtype view a subtype-qualified access (4.17.3)
    /// resolves against: a view derived from the instance's root base
    /// type whose when-of set satisfies the qualifiers and whose fields
    /// include the accessed one. A short qualifier matches a
    /// (field id, value) pair by value (`red` for `red'color`) or, for a
    /// Boolean determinant's short form, by field id (`good` for
    /// `TRUE'good`). Prefer a view whose determinants currently hold, then
    /// the most specific view. A nonmatching view can still name the
    /// expected subtype for an E0413 diagnostic.
    fn find_qualified_field_view(
        &self,
        index: usize,
        qualifiers: &[WhenQualifier],
        field: &str,
    ) -> Option<&'a crate::elab::ElaboratedType> {
        let nominal = &self.instances[index].type_name;
        let mut best = None;
        let mut best_rank = None;
        for view in self.types {
            if view.when_of.is_empty() {
                continue;
            }
            if !view.fields.iter().any(|f| f.name == field) {
                continue;
            }
            if !view_matches_qualifiers(view, qualifiers) {
                continue;
            }
            if !self.instance_in_view_family(index, view) {
                continue;
            }
            let rank = (
                self.instance_matches_view(index, view, true),
                // The concrete receiver's view owns the live slot.
                // Ancestor copies can still resolve missing spellings.
                self.type_is_a(&view.name, nominal),
                view.when_of.len(),
            );
            if best_rank.is_none_or(|best| rank > best) {
                best = Some(view);
                best_rank = Some(rank);
            }
        }
        best
    }

    /// Whether the instance belongs to the subtype family a view was
    /// derived from: its type is the view itself, the family's root base
    /// type, a `like` descendant of the root, or a when-qualified
    /// spelling over the root (`good packet` — a spelling whose view was
    /// not synthesized keeps the root's name as its last word).
    fn instance_in_view_family(&self, index: usize, view: &crate::elab::ElaboratedType) -> bool {
        let type_name = self.instances[index].type_name.as_str();
        if type_name == view.name {
            return true;
        }
        let Some(root) = self.when_root_base(view) else {
            return false;
        };
        type_name == root
            || self.type_is_a(type_name, &root)
            || type_name.rsplit(' ').next() == Some(root.as_str())
    }

    /// The unmarked base type a when view was derived from (the same
    /// walk the elaborator's view synthesis uses).
    fn when_root_base(&self, view: &crate::elab::ElaboratedType) -> Option<String> {
        let mut current = view;
        for _ in 0..=self.types.len() {
            if current.when_of.is_empty() {
                return Some(current.name.clone());
            }
            let base_name = current.base.as_deref()?;
            current = self.types.iter().find(|t| t.name == base_name)?;
        }
        None
    }

    fn when_parent(
        &self,
        view: &crate::elab::ElaboratedType,
    ) -> Option<&'a crate::elab::ElaboratedType> {
        let name = view.base.as_deref()?;
        self.types.iter().find(|ty| ty.name == name)
    }

    fn active_when_view(&self, owner: usize, view: &crate::elab::ElaboratedType) -> bool {
        let nominal = &self.instances[owner].type_name;
        !view.when_of.is_empty()
            && &view.name != nominal
            && self.type_is_a(&view.name, nominal)
            && self.instance_matches_view(owner, view, false)
    }

    /// The `keep` constraints that govern an instance outside a
    /// whole-object `gen` (GEN-10): its nominal type's constraints,
    /// followed by the constraints each active `when` view adds over its
    /// parent view, in type order. A view whose determinants (which
    /// include its enclosing views' determinants) name `excluded` is
    /// skipped: regenerating a determinant may leave the view, so its
    /// constraints are conditional on the old value.
    ///
    /// A view constraint that names a field introduced by a `when` view
    /// below the nominal type is kept only when `scoped` admits it: such a
    /// name resolves to a per-view slot (sibling views may each declare
    /// it), so the caller must confirm the slot it means. The names the
    /// constraint uses from that set are passed to `scoped`.
    fn instance_constraints(
        &self,
        owner: usize,
        excluded: Option<&str>,
        scoped: impl Fn(&crate::elab::ElaboratedType, &[String]) -> bool,
    ) -> Vec<&'a KeepConstraint> {
        let types: &'a [crate::elab::ElaboratedType] = self.types;
        let nominal = &self.instances[owner].type_name;
        let Some(ty) = types.iter().find(|ty| &ty.name == nominal) else {
            return Vec::new();
        };
        let mut constraints: Vec<_> = ty.constraints.iter().collect();
        let views: Vec<_> = types
            .iter()
            .filter(|view| {
                !view.when_of.is_empty()
                    && &view.name != nominal
                    && self.type_is_a(&view.name, nominal)
            })
            .filter_map(|view| Some((view, self.when_parent(view)?)))
            .collect();
        let view_fields: BTreeSet<String> = views
            .iter()
            .flat_map(|(view, parent)| view.fields.get(parent.fields.len()..).unwrap_or_default())
            .map(|field| field.name.clone())
            .collect();
        for (view, parent) in views {
            if !self.instance_matches_view(owner, view, false)
                || view
                    .when_of
                    .iter()
                    .any(|(name, _)| Some(name.as_str()) == excluded)
            {
                continue;
            }
            let own = view
                .constraints
                .get(parent.constraints.len()..)
                .unwrap_or_default();
            constraints.extend(own.iter().filter(|keep| {
                let names = rgf_field_refs(&keep.expr, &view_fields);
                names.is_empty() || scoped(view, &names)
            }));
        }
        constraints
    }

    /// Whether a view constraint naming the view fields `names` is about
    /// the struct `target` held in the view's slot of `field`: rebasing
    /// onto `field` keeps only `field.x` paths, so `field` must be the
    /// only view field it names.
    fn view_field_holds_object(
        &self,
        owner: usize,
        view: &crate::elab::ElaboratedType,
        field: &str,
        names: &[String],
        target: usize,
    ) -> bool {
        names.iter().all(|name| name == field)
            && self
                .subtype_field_slot(owner, Some(&view.name), field)
                .and_then(|(slot, _)| self.instances[owner].subtype_fields.get(&slot))
                .is_some_and(|value| matches!(value, Value::Object(held) if *held == target))
    }

    fn instance_carries_type(&self, owner: usize, ty: &crate::elab::ElaboratedType) -> bool {
        self.instances[owner].type_name == ty.name || self.active_when_view(owner, ty)
    }

    fn active_instance_fields(&self, owner: usize) -> Vec<(String, Value)> {
        let instance = &self.instances[owner];
        let mut fields = instance.fields.clone();
        fields.extend(
            instance
                .subtype_fields
                .iter()
                .filter_map(|(&(ty, slot), value)| {
                    let view = &self.types[ty];
                    self.active_when_view(owner, view)
                        .then(|| (view.fields[slot].name.clone(), value.clone()))
                }),
        );
        fields
    }

    fn check_subtype_event(
        &self,
        owner: usize,
        path: &str,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let name = path.rsplit('.').next().unwrap_or(path);
        let nominal = &self.instances[owner].type_name;
        let has_event = |ty: &crate::elab::ElaboratedType| {
            ty.events
                .iter()
                .any(|event| !event.is_static && event.name == name)
                || ty
                    .ports
                    .iter()
                    .any(|port| port.is_event && port.name == name)
        };
        let mut inactive = false;
        for ty in self.types.iter().filter(|ty| has_event(ty)) {
            if &ty.name == nominal || self.active_when_view(owner, ty) {
                return Ok(());
            }
            inactive |= !ty.when_of.is_empty() && self.type_is_a(&ty.name, nominal);
        }
        if inactive {
            return Err(self.error(
                "E0413",
                format!("event '{name}' is not present on the active subtype"),
                span,
            ));
        }
        Ok(())
    }

    fn registered_event_key(&self, owner: usize, name: &str, scope: Option<&str>) -> String {
        let nominal = &self.instances[owner].type_name;
        let declares = |event: &crate::ast::EventDecl| !event.is_static && event.name == name;
        if self.types.iter().any(|ty| {
            &ty.name == nominal
                && (ty.events.iter().any(declares)
                    || ty
                        .ports
                        .iter()
                        .any(|port| port.is_event && port.name == name))
        }) {
            return instance_event_key(owner, name);
        }
        let declarations = self.types.iter().enumerate().filter(|(_, ty)| {
            !ty.when_of.is_empty()
                && self.type_is_a(&ty.name, nominal)
                && self.when_parent(ty).is_some_and(|parent| {
                    ty.events[parent.events.len()..].iter().any(declares)
                        || ty.ports[parent.ports.len()..]
                            .iter()
                            .any(|port| port.is_event && port.name == name)
                })
        });
        let view = scope
            .and_then(|scope| {
                declarations
                    .clone()
                    .find(|(_, ty)| self.type_is_a(scope, &ty.name))
            })
            .or_else(|| {
                declarations
                    .clone()
                    .find(|(_, ty)| self.active_when_view(owner, ty))
            });
        match view {
            Some((position, _)) => instance_event_key(owner, &format!("{name}@{position}")),
            None => instance_event_key(owner, name),
        }
    }

    /// Each resolvable determinant must hold on the current field value.
    /// The legacy space form can have a synthetic determinant without a
    /// field. A dynamic type check needs actual fields to discover a new view.
    fn instance_matches_view(
        &self,
        index: usize,
        view: &crate::elab::ElaboratedType,
        allow_unresolved: bool,
    ) -> bool {
        view.when_of.iter().all(|(id, value)| {
            let instance = &self.instances[index];
            let current = self
                .subtype_field_slot(index, Some(&view.name), id)
                .and_then(|(slot, _)| instance.subtype_fields.get(&slot))
                .or_else(|| instance.get(id));
            current.map_or(allow_unresolved, |field_value| {
                value_holds(field_value, value)
            })
        })
    }

    /// A subtype-qualified access whose subtype matched but whose field
    /// is not on the instance (the instance was created from a less
    /// specific view or from the base type): the field's presence
    /// follows from the subtype match (4.17.3 — the field is there iff
    /// the instance is of the subtype), so it materializes from the
    /// view's declaration and generates under the view's hard `keep`
    /// constraints. A constraint that cannot be evaluated against the
    /// instance (it names a field the instance does not carry) is
    /// unverifiable and does not gate the materialization.
    fn materialize_qualified_field(
        &mut self,
        index: usize,
        view: &crate::elab::ElaboratedType,
        field: &str,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let Some(declaration) = view.fields.iter().find(|f| f.name == field) else {
            return Err(self.error("E0401", format!("unknown field '{field}'"), span));
        };
        if declaration.no_gen || declaration.is_const {
            let initial = self.initial_field_value(declaration)?;
            self.instances[index]
                .fields
                .push((field.to_owned(), initial));
            return Ok(());
        }
        let ty = declaration.ty.clone();
        let default = self.default_for(&ty);
        self.instances[index]
            .fields
            .push((field.to_owned(), default));
        let result = self.generate_qualified_field(index, view, field, ty, span);
        if result.is_err() {
            self.instances[index]
                .fields
                .retain(|(name, _)| name != field);
        }
        result
    }

    fn generate_qualified_field(
        &mut self,
        index: usize,
        view: &crate::elab::ElaboratedType,
        field: &str,
        ty: TypeExpr,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let constraints: Vec<_> = view.constraints.iter().collect();
        // The same domain narrowing gen uses: a `keep x == 5` shapes the
        // sampling domain before the rejection loop.
        let field_types = [(field.to_owned(), ty)];
        let ty = &field_types[0].1;
        for (_, constraints) in generation_constraint_passes(&constraints) {
            let base_domains = self.constraint_domains(&constraints, &field_types)?;
            let predicates = generation_predicates(&constraints);
            for _ in 0..1000 {
                let domains = self.draw_selects(&base_domains);
                let value = self.sample_generation_field(field, ty, &domains)?;
                self.instances[index].set(field, value);
                let mut pass = true;
                for constraint in &predicates {
                    match self.eval(constraint, &mut Frame::default(), Some(index)) {
                        Ok(Value::Bool(true)) => {}
                        Ok(Value::Bool(false)) => {
                            pass = false;
                            break;
                        }
                        Ok(_) => {
                            return Err(self.error(
                                "E0402",
                                "constraint did not evaluate to a boolean",
                                span,
                            ));
                        }
                        // Unverifiable here (a missing sibling field): skip.
                        Err(_) => {}
                    }
                }
                if pass {
                    return Ok(());
                }
            }
        }
        Err(self.error(
            "E0407",
            format!("no solution found for the constraints of field '{field}' after 1000 attempts"),
            span,
        ))
    }

    fn read_slot(
        &mut self,
        target: &Expr,
        frame: &mut Frame,
        me: Option<usize>,
    ) -> Result<Value, ExecError> {
        match target {
            Expr::Ident { name, .. } => {
                if let Some(port) = name.strip_suffix('$') {
                    let port = port.to_owned();
                    return self.read_port_value(&port, me, target.span());
                }
                if let Some(value) = frame.locals.get(name) {
                    return Ok(value.clone());
                }
                if let Some(index) = me
                    && let Some(value) =
                        self.read_instance_field(index, frame.method_owner.as_deref(), name)?
                {
                    return Ok(value);
                }
                // A static field named bare (T2.1) — the read side of
                // the bare-name resolution (see [`Interp::eval`]'s
                // `Expr::Ident` arm).
                if let Some(owner) = self.bare_static_field_owner(me, name)
                    && let Some(value) =
                        self.statics.get(&owner).and_then(|fields| fields.get(name))
                {
                    return Ok(value.clone());
                }
                // The root unit instance is addressable by name from any
                // method (`for each in sys.ops`).
                if name == "sys"
                    && let Some(index) = self
                        .instances
                        .iter()
                        .position(|instance| instance.type_name == "sys")
                {
                    return Ok(Value::Object(index));
                }
                Err(self.error(
                    "E0401",
                    format!("unknown identifier '{name}'"),
                    target.span(),
                ))
            }
            Expr::MemberAccess { object, name, .. } => {
                let object_value = self.eval(object, frame, me)?;
                let Value::Object(index) = object_value else {
                    return Err(self.error(
                        "E0402",
                        "member access requires an object",
                        target.span(),
                    ));
                };
                let view = frame.method_owner.as_deref().filter(|_| me == Some(index));
                self.read_instance_field(index, view, name)?.ok_or_else(|| {
                    self.error("E0401", format!("unknown field '{name}'"), target.span())
                })
            }
            Expr::QualifiedField {
                base,
                qualifiers,
                field,
                field_span,
                span,
            } => {
                let object_value = self.eval(base, frame, me)?;
                let Value::Object(index) = object_value else {
                    return Err(self.error(
                        "E0402",
                        "subtype-qualified access requires an object",
                        target.span(),
                    ));
                };
                self.read_qualified_field(index, qualifiers, field, *field_span, *span)
            }
            _ => Err(self.error("E0402", "unsupported assignment target", target.span())),
        }
    }

    fn write_slot(
        &mut self,
        target: &Expr,
        value: Value,
        frame: &mut Frame,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        match target {
            Expr::Ident { name, .. } => {
                if let Some(port) = name.strip_suffix('$') {
                    let port = port.to_owned();
                    return self.write_port_value(&port, value, me, span);
                }
                if frame.locals.contains_key(name) {
                    let declared = frame.local_types.get(name).cloned();
                    let value = self.bind_slot_value(value, declared.as_ref(), span)?;
                    frame.locals.insert(name.clone(), value);
                    return Ok(());
                }
                if let Some(index) = me
                    && self.store_subtype_field(
                        index,
                        frame.method_owner.as_deref(),
                        name,
                        &value,
                        span,
                    )?
                {
                    return Ok(());
                }
                if let Some(index) = me
                    && self.instances[index].get(name).is_some()
                {
                    // Instance fields precede the static namespace.
                    let declared = self.declared_type_of(name, false, frame, index);
                    let value = self.bind_slot_value(value, declared.as_ref(), span)?;
                    self.instances[index].set(name, value);
                    return Ok(());
                }
                // Static methods/on blocks have no instance receiver. Use
                // the same declaring-owner walk as reads, including parents.
                if let Some(owner) = self.bare_static_field_owner(me, name) {
                    let declared = self
                        .static_fields
                        .get(&owner)
                        .and_then(|fields| fields.iter().find(|field| field.name == *name))
                        .map(|field| field.ty.clone());
                    let value = self.bind_slot_value(value, declared.as_ref(), span)?;
                    self.statics
                        .entry(owner)
                        .or_default()
                        .insert(name.clone(), value);
                    return Ok(());
                }
                Err(self.error(
                    "E0401",
                    if me.is_some() {
                        format!("unknown field '{name}'")
                    } else {
                        format!("unknown identifier '{name}'")
                    },
                    span,
                ))
            }
            Expr::MemberAccess { object, name, .. } => {
                // `unit.port$ = value` — simple_port write.
                if let Some(port) = name.strip_suffix('$') {
                    let port = port.to_owned();
                    let object_value = self.eval(object, frame, me)?;
                    let Value::Object(index) = object_value else {
                        return Err(self.error(
                            "E0402",
                            "port assignment requires an object",
                            span,
                        ));
                    };
                    return self.write_port_value(&port, value, Some(index), span);
                }
                let object_value = self.eval(object, frame, me)?;
                let Value::Object(index) = object_value else {
                    return Err(self.error("E0402", "member assignment requires an object", span));
                };
                let view = frame.method_owner.as_deref().filter(|_| me == Some(index));
                if self.store_subtype_field(index, view, name, &value, span)? {
                    return Ok(());
                }
                let owner_type = self.instances[index].type_name.clone();
                let declared: Option<TypeExpr> = self
                    .types
                    .iter()
                    .find(|t| t.name == owner_type)
                    .and_then(|t| t.fields.iter().find(|f| f.name == *name))
                    .map(|f| f.ty.clone());
                let value = self.bind_slot_value(value, declared.as_ref(), span)?;
                if self.instances[index].set(name, value) {
                    Ok(())
                } else {
                    Err(self.error("E0401", format!("unknown field '{name}'"), span))
                }
            }
            Expr::QualifiedField {
                base,
                qualifiers,
                field,
                field_span,
                ..
            } => {
                // The same presence rule as the read (4.17.3): the write
                // lands only if the instance currently matches the
                // qualifiers' subtype.
                let object_value = self.eval(base, frame, me)?;
                let Value::Object(index) = object_value else {
                    return Err(self.error(
                        "E0402",
                        "subtype-qualified assignment requires an object",
                        span,
                    ));
                };
                let Some(view) = self.find_qualified_field_view(index, qualifiers, field) else {
                    return Err(self.error(
                        "E0401",
                        format!(
                            "unknown field '{field}': no when-subtype view of the instance's type provides it under these qualifiers"
                        ),
                        span,
                    ));
                };
                if !self.instance_matches_view(index, view, true) {
                    return Err(self.error(
                        "E0413",
                        format!(
                            "field '{}' is not present: instance is not of subtype '{}'",
                            field, view.name
                        ),
                        span,
                    ));
                }
                if self.store_subtype_field(index, Some(&view.name), field, &value, span)? {
                    return Ok(());
                }
                if self.instances[index].get(field).is_none() {
                    let field_span = *field_span;
                    self.materialize_qualified_field(index, view, field, field_span)?;
                }
                let declared: Option<TypeExpr> = view
                    .fields
                    .iter()
                    .find(|f| f.name == *field)
                    .map(|f| f.ty.clone());
                let value = self.bind_slot_value(value, declared.as_ref(), span)?;
                self.instances[index].set(field, value);
                Ok(())
            }
            Expr::StaticAccess {
                type_name, member, ..
            } => {
                // `Type::field = value` (clause 4.17.4): the write lands
                // in the declaring type's store entry — the one shared
                // occurrence, visible to every instance. The member's
                // declared type still binds the value (T7.1).
                let declared: Option<TypeExpr> = self
                    .types
                    .iter()
                    .find(|t| t.name == *type_name)
                    .and_then(|t| t.fields.iter().find(|f| f.name == *member))
                    .map(|f| f.ty.clone());
                let value = self.bind_slot_value(value, declared.as_ref(), span)?;
                if let Some(fields) = self.statics.get_mut(type_name) {
                    fields.insert(member.clone(), value);
                    Ok(())
                } else {
                    Err(self.error(
                        "E0401",
                        format!("unknown static member '{type_name}::{member}'"),
                        span,
                    ))
                }
            }
            _ => Err(self.error("E0402", "unsupported assignment target", span)),
        }
    }

    /// `port$` read through the simulator bridge.
    fn read_port_value(
        &mut self,
        port: &str,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<Value, ExecError> {
        let Some(index) = me else {
            return Err(self.error("E0402", "port access requires an enclosing instance", span));
        };
        let Some(path) = self.instance_hdl_path(index, port).map(str::to_owned) else {
            return Err(self.error("E0401", format!("unknown port '{port}'"), span));
        };
        if self.hdl.is_none() {
            return Err(self.error("E0408", "no simulator loaded — call hdl_load first", span));
        }
        let cycle = self.cycle;
        match self.hdl.as_mut().unwrap().get(&path, cycle) {
            Ok(value) => Ok(Value::Int(value)),
            Err(msg) => Err(self.error("E0408", msg, span)),
        }
    }

    /// `port$ = value` write through the simulator bridge.
    fn write_port_value(
        &mut self,
        port: &str,
        value: Value,
        me: Option<usize>,
        span: crate::ast::Span,
    ) -> Result<(), ExecError> {
        let Some(index) = me else {
            return Err(self.error("E0402", "port access requires an enclosing instance", span));
        };
        let Some(path) = self.instance_hdl_path(index, port).map(str::to_owned) else {
            return Err(self.error("E0401", format!("unknown port '{port}'"), span));
        };
        let Some(int_value) = as_i64(&value) else {
            return Err(self.error(
                "E0402",
                "port assignment expects an integer (or boolean) value",
                span,
            ));
        };
        if self.hdl.is_none() {
            return Err(self.error("E0408", "no simulator loaded — call hdl_load first", span));
        }
        let cycle = self.cycle;
        match self.hdl.as_mut().unwrap().set(&path, int_value, cycle) {
            Ok(()) => Ok(()),
            Err(msg) => Err(self.error("E0408", msg, span)),
        }
    }

    fn format_value(&self, value: &Value) -> String {
        self.format_value_bounded(value, 0)
    }

    /// Depth-bounded rendering: `MAX_VALUE_DEPTH` is far above any legal
    /// nesting, so hitting it means a value cycle (a list stored inside
    /// itself) — rendered as a placeholder instead of overflowing the
    /// stack.
    fn format_value_bounded(&self, value: &Value, depth: usize) -> String {
        if depth > MAX_VALUE_DEPTH {
            return "...".to_owned();
        }
        match value {
            Value::Int(i) => {
                let sign = if *i < 0 { "-" } else { "" };
                match self.active_print_radix {
                    Some(PrintRadix::Hex) => format!("{sign}0x{:x}", i.unsigned_abs()),
                    Some(PrintRadix::Bin) => format!("{sign}0b{:b}", i.unsigned_abs()),
                    Some(PrintRadix::Dec) | None => i.to_string(),
                }
            }
            Value::Real(f) => {
                if f.is_finite() && f.fract() == 0.0 {
                    format!("{f:.1}")
                } else {
                    f.to_string()
                }
            }
            Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_owned(),
            Value::Str(s) => s.clone(),
            Value::Enum { name, .. } => name.clone(),
            Value::List(list) => {
                let items = list.items.borrow();
                let parts: Vec<String> = items
                    .iter()
                    .map(|item| self.format_value_bounded(item, depth + 1))
                    .collect();
                format!("[{}]", parts.join(", "))
            }
            Value::Set(intervals) => render_set(intervals),
            // A custom numeric value renders through its struct's
            // `numeric_to_string(dec)` on the checked message paths
            // (`out`, `print`, `append` — `format_values_checked`).
            // This infallible renderer is the fallback for contexts
            // that cannot report an E0418 (nested struct-field
            // rendering): it prints the implementing-struct instance,
            // the same shape an `as_a` back to the struct shows.
            Value::Custom { instance, .. } => {
                let instance = &self.instances[*instance];
                let parts: Vec<String> = instance
                    .fields
                    .iter()
                    .map(|(name, value)| {
                        format!("{name}: {}", self.format_value_bounded(value, depth + 1))
                    })
                    .collect();
                format!("{}{{{}}}", instance.type_name, parts.join(", "))
            }
            Value::Object(index) => {
                let instance = &self.instances[*index];
                let parts: Vec<String> = instance
                    .fields
                    .iter()
                    .map(|(name, value)| {
                        format!("{name}: {}", self.format_value_bounded(value, depth + 1))
                    })
                    .collect();
                format!("{}{{{}}}", instance.type_name, parts.join(", "))
            }
            // A port handle renders by its member name (clause 9); the
            // port's value is the `name$` bridge access, not this.
            Value::Port { name, .. } => format!("port {name}"),
            // A table (32.3) renders by its shape; the rows read through
            // `get_row(i).get_data(c)`.
            Value::Table(table) => {
                let table = table.borrow();
                format!(
                    "table(columns: {}, rows: {})",
                    table.columns.len(),
                    table.rows.len()
                )
            }
            Value::TableRow { row, .. } => {
                let row = row.borrow();
                let cells: Vec<String> = row.cells.clone();
                format!("[{}]", cells.join(", "))
            }
            // An instance iterator (32.2, T11.2) renders by its walk
            // state; a path item by its field and index chain.
            Value::InstanceIterator(handle) => {
                let state = handle.borrow();
                if !state.started {
                    "instance_iterator(not started)".to_owned()
                } else {
                    match state.cursor {
                        Some(cursor) => format!(
                            "instance_iterator({} of {})",
                            cursor + 1,
                            state.visits.len()
                        ),
                        None => "instance_iterator(finished)".to_owned(),
                    }
                }
            }
            Value::InstancePathItem(item) => {
                let mut rendered = item.field.clone().unwrap_or_else(|| "<root>".to_owned());
                for index in &item.list_indices {
                    rendered.push_str(&format!("[{index}]"));
                }
                format!("instance_path_item({rendered})")
            }
            // A clause 33 sync object renders by its struct name — the
            // state is identity, not value.
            Value::Sync(sync) => sync.borrow().kind.name().to_owned(),
            // Clause 5.4.4.4: `Value::Void` doubles as the null
            // reference — an interface-typed variable with no instance
            // prints NULL (T3.5). A struct-typed interface value prints
            // the underlying instance, as any object does above.
            Value::Void => "NULL".to_owned(),
        }
    }

    fn value_kind(&self, value: &Value) -> &'static str {
        match value {
            Value::Int(_) | Value::Real(_) => "a number",
            Value::Bool(_) => "a boolean",
            Value::Str(_) => "a string",
            Value::Enum { .. } => "an enumeral",
            Value::List(_) => "a list",
            Value::Set(_) => "a set",
            Value::Object(_) => "an object",
            Value::Port { .. } => "a port",
            Value::Table(_) => "a table",
            Value::TableRow { .. } => "a table row",
            Value::Custom { .. } => "a custom numeric value",
            Value::InstanceIterator(_) => "an instance iterator",
            Value::InstancePathItem(_) => "an instance path item",
            Value::Sync(_) => "a resource-sharing object",
            Value::Void => "void",
        }
    }

    fn error(
        &self,
        code: &'static str,
        message: impl Into<String>,
        span: crate::ast::Span,
    ) -> ExecError {
        ExecError::new(code, message, span.0, span.1)
    }
}

/// The clause 35.4 annotation-API names that are builtins for their
/// `@T.name(...)` and bare-call diagnostics (LANG-17), not for calls on
/// an ordinary receiver.
fn is_annotation_api_name(name: &str) -> bool {
    matches!(
        name,
        "get_attached_annotation"
            | "get_attached_annotations_list"
            | "get_definition_element"
            | "is_applicable"
    )
}

/// The `get_current_path_string()` rendering (32.2, T11.2): the root's
/// label, then `.field` per step, each list step's index chain
/// appended (`sys.a`, `sys.lst[0]`, `sys.grid[0][2]`) — the `e_path`
/// shapes. The root step itself renders as the label alone.
fn render_iterator_path(path: &[InstancePathItem], root_label: &str) -> String {
    let mut rendered = String::new();
    for (position, item) in path.iter().enumerate() {
        if position == 0 {
            rendered.push_str(root_label);
            continue;
        }
        rendered.push('.');
        rendered.push_str(item.field.as_deref().unwrap_or(""));
        for index in &item.list_indices {
            rendered.push_str(&format!("[{index}]"));
        }
    }
    rendered
}

/// Bits of a width specification: the literal value, or the given default
/// when the width is absent or not a literal. Capped at 64.
/// A 1-based table column index against a width (the number of columns
/// or cells): validated per 32.3's numbering — columns start at 1,
/// column 0 is the row-index pseudo-column and is never a cell here.
fn column_index(width: usize, column: i128, span: crate::ast::Span) -> Result<usize, ExecError> {
    if column < 1 || column > width as i128 {
        return Err(ExecError::new(
            "E0404",
            format!("table column index {column} out of range (1..{width})"),
            span.0,
            span.1,
        ));
    }
    Ok(column as usize)
}

/// Insert a row handle at the 0-based position (shifting the rest down;
/// `position == rows.len()` appends).
fn insert_row_at(
    table: &mut crate::tables::TableValue,
    position: i128,
    row: Rc<RefCell<crate::tables::TableRowValue>>,
    span: crate::ast::Span,
) -> Result<(), ExecError> {
    let rows_len = table.rows.len();
    if position < 0 || position > rows_len as i128 {
        return Err(ExecError::new(
            "E0404",
            format!("table row insert position {position} out of range (0..={rows_len})"),
            span.0,
            span.1,
        ));
    }
    table.rows.insert(position as usize, row);
    Ok(())
}

fn width_bits(width: &Option<Box<Expr>>, default_bits: u32) -> u32 {
    match width.as_deref() {
        Some(Expr::IntLiteral { text, .. }) => parse_int_literal(text)
            .map(|v| v.clamp(1, 64) as u32)
            .unwrap_or(default_bits),
        _ => default_bits,
    }
}

/// Narrow a field's sampling domain to the intersection with one more
/// constraint shape's bounds. Unbounded so far means the full integer
/// range.
fn intersect_domain(
    domains: &mut BTreeMap<String, (i128, i128)>,
    name: &str,
    bounds: (i128, i128),
) {
    let entry = domains
        .entry(name.to_owned())
        .or_insert((i128::MIN, i128::MAX));
    entry.0 = entry.0.max(bounds.0);
    entry.1 = entry.1.min(bounds.1);
}

fn narrow_integer_domain(domains: &mut IntegerDomains, name: &str, allowed: Vec<(i128, i128)>) {
    use std::collections::btree_map::Entry;
    match domains.entry(name.to_owned()) {
        Entry::Occupied(mut entry) => {
            let intersection = intersect_interval_sets(entry.get(), &allowed);
            entry.insert(intersection);
        }
        Entry::Vacant(entry) => {
            entry.insert(allowed);
        }
    }
}

fn generation_target(expr: &Expr) -> Option<GenerationTarget<'_>> {
    match expr {
        Expr::Ident { name, .. } => return Some(GenerationTarget::Integer(name)),
        Expr::Paren { expr, .. } => return generation_target(expr),
        _ => {}
    }
    let Expr::Call { callee, args, .. } = expr else {
        return None;
    };
    let Expr::MemberAccess { object, name, .. } = callee.as_ref() else {
        return None;
    };
    if name != "size" || !args.is_empty() {
        return None;
    }
    match object.as_ref() {
        Expr::Ident { name, .. } => Some(GenerationTarget::ListLength(name)),
        Expr::MemberAccess { object, name, .. } if matches!(object.as_ref(), Expr::Ident { name, .. } if name == "me" || name == "self") => {
            Some(GenerationTarget::ListLength(name))
        }
        _ => None,
    }
}

/// Integer view of a value for the `hdl_*` routines: integers pass
/// through, booleans become 0/1 (handy for clock and reset pins).
/// Stable type key for an inline enumeral list.
pub(crate) fn inline_enum_key(names: &[String]) -> String {
    format!("[{}]", names.join(","))
}

/// The source-like rendering of one recorded attachment, as the clause
/// 35.4 `get_all_annotations()` list element: `@name` or
/// `@name(attr = value, ...)` with each attribute value compactly
/// rendered as written (a string literal keeps its quotes). This is
/// the annotation's documented value representation — a string, not a
/// reflective object.
fn render_attached_annotation(annotation: &crate::elab::AttachedAnnotation) -> String {
    if annotation.attrs.is_empty() {
        return format!("@{}", annotation.type_name);
    }
    let attrs = annotation
        .attrs
        .iter()
        .map(|(attr, value)| format!("{attr} = {}", crate::ast::render_expr_compact(value)))
        .collect::<Vec<_>>()
        .join(", ");
    format!("@{}({})", annotation.type_name, attrs)
}

fn as_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Int(i) => i64::try_from(*i).ok(),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => None,
    }
}

/// The synthesized when-subtype view's name for a when-qualified type
/// (6.7): the qualifying values join space-separated in written order
/// before the base type's name — `LO HI pkt` for the chained spelling
/// `LO HI pkt`, matching the elaborator's synthesized
/// [`crate::elab::ElaboratedType`] entry. `None` when the chain does
/// not bottom out in a named base type.
pub(crate) fn when_view_name(value: &str, base: &TypeExpr) -> Option<String> {
    let mut name = String::from(value);
    let mut base = base;
    loop {
        match base {
            TypeExpr::WhenQualified {
                value: inner_value,
                base: inner_base,
                ..
            } => {
                name.push(' ');
                name.push_str(inner_value);
                base = inner_base;
            }
            TypeExpr::Named {
                name: base_name, ..
            } => {
                name.push(' ');
                name.push_str(base_name);
                return Some(name);
            }
            TypeExpr::TemplateRef {
                name: template,
                args,
                ..
            } => {
                name.push(' ');
                name.push_str(&crate::ast::template_instance_name(template, args));
                return Some(name);
            }
            _ => return None,
        }
    }
}

/// The qualifier words of a when-qualified type spelling, in written
/// order (`["LO", "HI"]` for `LO HI pkt`).
pub(crate) fn when_spelling_words(value: &str, base: &TypeExpr) -> Vec<String> {
    let mut words = vec![value.to_owned()];
    let mut base = base;
    while let TypeExpr::WhenQualified {
        value: inner_value,
        base: inner_base,
        ..
    } = base
    {
        words.push(inner_value.clone());
        base = inner_base;
    }
    words
}

/// The named base type a when-qualified spelling bottoms out in.
fn when_view_base(base: &TypeExpr) -> Option<String> {
    match base {
        TypeExpr::Named { name, .. } => Some(name.clone()),
        TypeExpr::TemplateRef { name, args, .. } => {
            Some(crate::ast::template_instance_name(name, args))
        }
        TypeExpr::WhenQualified { base, .. } => when_view_base(base),
        _ => None,
    }
}

/// Resolve the flattened qualifier tokens as short qualifiers or full
/// determinant pairs (4.17.3). Both readings of a prefix can be viable.
fn view_matches_qualifiers(
    view: &crate::elab::ElaboratedType,
    qualifiers: &[WhenQualifier],
) -> bool {
    let mut matched_prefix = vec![false; qualifiers.len() + 1];
    matched_prefix[0] = true;
    for (index, qualifier) in qualifiers.iter().enumerate() {
        if !matched_prefix[index] {
            continue;
        }
        let matches_pair = |field: &str| {
            view.when_of
                .iter()
                .any(|(id, value)| id == field && *value == qualifier.value)
        };
        if let Some((field, _)) = &qualifier.id {
            matched_prefix[index + 1] |= matches_pair(field);
            continue;
        }
        matched_prefix[index + 1] |= view.when_of.iter().any(|(id, value)| {
            *value == qualifier.value
                || (*id == qualifier.value && value.eq_ignore_ascii_case("true"))
        });
        if let Some(next) = qualifiers.get(index + 1)
            && next.id.is_none()
            && matches_pair(&next.value)
        {
            matched_prefix[index + 2] = true;
        }
    }
    matched_prefix[qualifiers.len()]
}

/// Whether a determinant value word holds on a field value: an
/// enumerand by name, a Boolean by its TRUE/FALSE word, a number by its
/// decimal text.
fn value_holds(value: &Value, word: &str) -> bool {
    match value {
        Value::Bool(b) => word.eq_ignore_ascii_case("true") == *b,
        Value::Enum { name, .. } => name == word,
        Value::Int(i) => word.parse::<i128>().map(|w| w == *i).unwrap_or(false),
        _ => false,
    }
}

/// The MAX_UINT predefined constant (the 28.5 guards' bound).
const MAX_UINT_VALUE: i128 = (1i128 << 32) - 1;

const UNDEF: i128 = -1;

/// Named numeric constants used in ordinary expressions and select choices.
pub(crate) fn predefined_constant(name: &str) -> Option<i128> {
    match name {
        "MAX_UINT" => Some((1i128 << 32) - 1),
        "MAX_INT" => Some((1i128 << 31) - 1),
        "MIN_INT" => Some(-(1i128 << 31)),
        "UNDEF" => Some(UNDEF),
        _ => None,
    }
}

/// The inclusive value range of a scalar type from its base and width.
fn scalar_range(base: ScalarBase, width: &Option<Box<Expr>>) -> Option<(i128, i128)> {
    match base {
        ScalarBase::Uint => {
            let bits = width_bits(width, 32);
            Some((0, (1i128 << bits) - 1))
        }
        ScalarBase::Int => {
            let bits = width_bits(width, 32);
            Some((-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1))
        }
        // The long bases are 64-bit wide (Table 17, clause 5.2.3.1).
        ScalarBase::Longuint => Some((0, (1i128 << 64) - 1)),
        ScalarBase::Longint => Some((-(1i128 << 63), (1i128 << 63) - 1)),
        ScalarBase::Bit => Some((0, 1)),
        ScalarBase::Byte => Some((0, 255)),
        ScalarBase::Nibble => Some((0, 15)),
        ScalarBase::Bool => Some((0, 1)),
        ScalarBase::Real | ScalarBase::String | ScalarBase::Time => None,
    }
}

/// The arithmetic precision context of one binary operator or comparison
/// (clause 5.6.3): the rule reads the operands' *static* types and picks
/// the width and signedness the operation computes at.
///
/// The consequence the plan's test exercises: `longint -1 < longuint 1`
/// is FALSE — rule (b)'s context is unsigned because one operand is
/// `longuint`, so the -1 casts to MAX_LONGUINT — while
/// `int(bits:64) -1 < uint(bits:64) 1` is TRUE, because rule (c)
/// computes unbounded and -1 stays -1. Before this context existed the
/// interpreter computed every integer operation on untruncated i128
/// values; the unbounded mode keeps exactly that behavior, so only the
/// ≤32-bit and 64-bit modes change results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Precision {
    /// (a) every operand type is at most 32 bits: compute in 32 bits,
    /// unsigned when any operand is unsigned.
    Bits32 { unsigned: bool },
    /// (b) some operand is `longint`/`longuint` and every other operand
    /// is a ≤32-bit scalar or a long type: compute in 64 bits, unsigned
    /// when any operand is `longuint`.
    Bits64 { unsigned: bool },
    /// (c) some operand other than the long types is wider than 32 bits
    /// (`int(bits:64)`, `uint(bits:64)`, `int(bits:*)`): unbounded
    /// precision, operands sign/zero-extended — the i128 path,
    /// untruncated.
    Unbounded,
    /// (d) some operand is `real`: double precision (the f64 path).
    Real,
}

impl Precision {
    /// The context for sites with no expression-level type information
    /// (set membership checks, constraint atoms): the unbounded mode —
    /// the behavior those sites always had.
    fn unbounded() -> Self {
        Precision::Unbounded
    }

    /// The width this context computes at (`None` for the unbounded and
    /// real modes, where values are not wrapped).
    pub(crate) fn bits(self) -> Option<u32> {
        match self {
            Precision::Bits32 { .. } => Some(32),
            Precision::Bits64 { .. } => Some(64),
            Precision::Unbounded | Precision::Real => None,
        }
    }

    fn unsigned(self) -> bool {
        match self {
            Precision::Bits32 { unsigned } | Precision::Bits64 { unsigned } => unsigned,
            Precision::Unbounded | Precision::Real => false,
        }
    }

    /// Cast one operand into the context: truncate to the width and
    /// interpret it signed or unsigned (5.6.3's "operands are cast").
    /// The unbounded and real modes keep the value as is.
    pub(crate) fn cast_operand(self, value: i128) -> i128 {
        match self.bits() {
            None => value,
            Some(bits) => wrap_to_width(value, bits, self.unsigned()),
        }
    }
}

/// One operand's numeric classification for the 5.6.3 context rules:
/// its bit width and signedness, or a non-integer shape.
#[derive(Debug, Clone, Copy)]
enum OperandClass {
    Real,
    /// A Table 17 long type: 64 bits, signed or unsigned.
    Long {
        signed: bool,
    },
    /// An `int(bits: *)`-style unbounded-width integer (5.2.3.1).
    Unbounded,
    /// Any other scalar integer type with its width and signedness. The
    /// predefined widths are Table 17's: `bit` 1 unsigned, `nibble` 4
    /// unsigned, `byte` 8 signed, `time` 32 unsigned, `int`/`uint` 32.
    Int {
        bits: u32,
        signed: bool,
    },
    /// No static type (a literal, a call result, an operator result):
    /// the rule's literal shapes are 32-bit signed decimal, so an
    /// unknown operand never widens or unsigns the context — it takes
    /// the context the other operand (or the fallback) selects.
    Unknown,
}

fn operand_class(ty: Option<&TypeExpr>) -> OperandClass {
    let Some(TypeExpr::Scalar { base, width, .. }) = ty else {
        return OperandClass::Unknown;
    };
    match base {
        ScalarBase::Real => OperandClass::Real,
        ScalarBase::Longint => OperandClass::Long { signed: true },
        ScalarBase::Longuint => OperandClass::Long { signed: false },
        // The star width (the `int(bits: *)` marker the parser records)
        // names the unbounded-width integer: rule (c)'s wide shape.
        _ if is_star_width(width) => OperandClass::Unbounded,
        ScalarBase::Int | ScalarBase::Uint => OperandClass::Int {
            bits: width_bits(width, 32),
            signed: *base == ScalarBase::Int,
        },
        ScalarBase::Bit => OperandClass::Int {
            bits: 1,
            signed: false,
        },
        ScalarBase::Byte => OperandClass::Int {
            bits: 8,
            signed: true,
        },
        ScalarBase::Nibble => OperandClass::Int {
            bits: 4,
            signed: false,
        },
        ScalarBase::Time => OperandClass::Int {
            bits: 32,
            signed: false,
        },
        // A `bool` or `string` operand is not an arithmetic context
        // member; the evaluator reports its own operand error for those.
        ScalarBase::Bool | ScalarBase::String => OperandClass::Unknown,
    }
}

/// The parser's `int(bits: *)` marker width.
fn is_star_width(width: &Option<Box<Expr>>) -> bool {
    matches!(
        width.as_deref(),
        Some(Expr::Ident { name, .. }) if name == "*"
    )
}

/// The 5.6.3 context type set from the operands' static types — the
/// four rules (a)–(d), tried in order.
pub(crate) fn precision_context(lhs: Option<&TypeExpr>, rhs: Option<&TypeExpr>) -> Precision {
    use OperandClass::*;
    let (l, r) = (operand_class(lhs), operand_class(rhs));
    // No operand carries a static type (two literals, call results,
    // member chains the type walk cannot resolve): no context type set
    // exists — the unbounded path the interpreter ran before 5.6.3's
    // sizing. A typed operand next to an unknown one keeps its own
    // context: the unknown side is the literal shape the rules read.
    if matches!(l, Unknown) && matches!(r, Unknown) {
        return Precision::Unbounded;
    }
    // (d) any real operand: double precision.
    if matches!(l, Real) || matches!(r, Real) {
        return Precision::Real;
    }
    // (b) any longint/longuint, the rest ≤ 32 bits or long: 64 bits,
    // unsigned if any longuint.
    if matches!(l, Long { .. }) || matches!(r, Long { .. }) {
        let unsigned = matches!(l, Long { signed: false }) || matches!(r, Long { signed: false });
        return Precision::Bits64 { unsigned };
    }
    // (c) any other type wider than 32 bits (`int(bits:64)`,
    // `uint(bits:64)`, `int(bits:*)`): unbounded.
    let wide =
        |c: &OperandClass| matches!(c, Unbounded) || matches!(c, Int { bits, .. } if *bits > 32);
    if wide(&l) || wide(&r) {
        return Precision::Unbounded;
    }
    // (a) every type is ≤ 32 bits: 32-bit compute, unsigned if any
    // operand is unsigned.
    let unsigned = matches!(l, Int { signed: false, .. }) || matches!(r, Int { signed: false, .. });
    Precision::Bits32 { unsigned }
}

/// Truncate `value` to `bits`, interpreted signed or unsigned — the
/// wrap-around the 32- and 64-bit contexts of rules (a) and (b) compute
/// at (clause 5.6.3).
fn wrap_to_width(value: i128, bits: u32, unsigned: bool) -> i128 {
    if bits == 0 || bits >= 127 {
        return value;
    }
    let modulus = 1i128 << bits;
    let wrapped = value.rem_euclid(modulus);
    if unsigned {
        wrapped
    } else {
        let half = 1i128 << (bits - 1);
        if wrapped >= half {
            wrapped - modulus
        } else {
            wrapped
        }
    }
}

/// Intersection of two canonical interval sets (sorted, disjoint): a
/// two-pointer sweep; the result is canonical again.
pub(crate) fn intersect_interval_sets(a: &[(i128, i128)], b: &[(i128, i128)]) -> Vec<(i128, i128)> {
    let mut result = Vec::new();
    let mut i = 0usize;
    let mut j = 0usize;
    while i < a.len() && j < b.len() {
        let low = a[i].0.max(b[j].0);
        let high = a[i].1.min(b[j].1);
        if low <= high {
            result.push((low, high));
        }
        if a[i].1 < b[j].1 {
            i += 1;
        } else {
            j += 1;
        }
    }
    result
}

/// Union of two canonical interval sets: concatenation plus the
/// canonicalization merge.
pub(crate) fn union_interval_sets(a: &[(i128, i128)], b: &[(i128, i128)]) -> Vec<(i128, i128)> {
    let mut all = a.to_vec();
    all.extend_from_slice(b);
    canonical_set(all)
}

/// The complement of a canonical interval set within `domain` (the
/// field type's full range): the gaps between the set's intervals.
pub(crate) fn complement_interval_set(
    set: &[(i128, i128)],
    domain: (i128, i128),
) -> Vec<(i128, i128)> {
    let mut result = Vec::new();
    let mut cursor = domain.0;
    for &(low, high) in set {
        if high < cursor || low > domain.1 {
            continue;
        }
        if low > cursor {
            result.push((cursor, low.saturating_sub(1)));
        }
        match high.checked_add(1) {
            Some(next) if next <= domain.1 => cursor = next.max(cursor),
            _ => return result,
        }
    }
    if cursor <= domain.1 {
        result.push((cursor, domain.1));
    }
    result
}

/// The rgf fields a constraint expression references (10.3.13's split):
/// bare identifiers naming an rgf field of the generated type, and
/// `me`/`self`-rooted paths ending at one. Deeper member paths belong
/// to nested instances and are not this generation scope's rgf
/// references. The walk covers the shapes a constraint can combine;
/// nodes it does not model (a `select` distribution, `evaluate`, `new`,
/// table tests) do not descend — a reference hidden inside one is
/// caught by the shape check's atom rules instead.
fn rgf_field_refs(expr: &Expr, rgf: &BTreeSet<String>) -> Vec<String> {
    match expr {
        Expr::Ident { name, .. } => {
            if rgf.contains(name) {
                vec![name.clone()]
            } else {
                Vec::new()
            }
        }
        Expr::MemberAccess { object, name, .. } => {
            let mut refs = rgf_field_refs(object, rgf);
            if matches!(
                object.as_ref(),
                Expr::Ident { name: root, .. } if root == "me" || root == "self"
            ) && rgf.contains(name)
            {
                refs.push(name.clone());
            }
            refs
        }
        Expr::Paren { expr, .. } => rgf_field_refs(expr, rgf),
        Expr::Unary { expr, .. } => rgf_field_refs(expr, rgf),
        Expr::Binary { lhs, rhs, .. } => {
            let mut refs = rgf_field_refs(lhs, rgf);
            refs.extend(rgf_field_refs(rhs, rgf));
            refs
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => {
            let mut refs = rgf_field_refs(cond, rgf);
            refs.extend(rgf_field_refs(then_expr, rgf));
            refs.extend(rgf_field_refs(else_expr, rgf));
            refs
        }
        Expr::InSet { element, set, .. } => {
            let mut refs = rgf_field_refs(element, rgf);
            refs.extend(rgf_inset_refs(set, rgf));
            refs
        }
        Expr::Call { callee, args, .. } => {
            let mut refs = rgf_field_refs(callee, rgf);
            for arg in args {
                refs.extend(rgf_field_refs(arg, rgf));
            }
            refs
        }
        Expr::Index { base, index, .. } => {
            let mut refs = rgf_field_refs(base, rgf);
            refs.extend(rgf_field_refs(index, rgf));
            refs
        }
        Expr::CastAs { expr, .. } => rgf_field_refs(expr, rgf),
        Expr::BitSlice {
            base, high, low, ..
        } => {
            let mut refs = rgf_field_refs(base, rgf);
            refs.extend(rgf_field_refs(high, rgf));
            refs.extend(rgf_field_refs(low, rgf));
            refs
        }
        Expr::ListConcat { items, .. } => {
            let mut refs = Vec::new();
            for item in items {
                refs.extend(rgf_field_refs(item, rgf));
            }
            refs
        }
        Expr::SetLiteral { items, .. } => rgf_inset_refs(items, rgf),
        _ => Vec::new(),
    }
}

/// The rgf references of an `in` right side (bounds, items or a general
/// set expression).
fn rgf_inset_refs(set: &crate::ast::InSetExpr, rgf: &BTreeSet<String>) -> Vec<String> {
    match set {
        crate::ast::InSetExpr::Items(items) => {
            let mut refs = Vec::new();
            for item in items {
                refs.extend(rgf_field_refs(item, rgf));
            }
            refs
        }
        crate::ast::InSetExpr::Range(low, high) => {
            let mut refs = rgf_field_refs(low, rgf);
            refs.extend(rgf_field_refs(high, rgf));
            refs
        }
        crate::ast::InSetExpr::Expr(expr) => rgf_field_refs(expr, rgf),
    }
}

/// Whether the expression is a bare reference to rgf field `field`: the
/// identifier itself (parentheses unwrapped) or a `me`/`self`-rooted
/// path ending at the field.
fn rgf_bare_ref(expr: &Expr, field: &str) -> bool {
    match expr {
        Expr::Ident { name, .. } => name == field,
        Expr::Paren { expr, .. } => rgf_bare_ref(expr, field),
        Expr::MemberAccess { object, name, .. } => {
            matches!(
                object.as_ref(),
                Expr::Ident { name: root, .. } if root == "me" || root == "self"
            ) && name == field
        }
        _ => false,
    }
}

/// The `(element, set)` of an `in` membership, parentheses unwrapped —
/// the `not in` spelling wraps the membership in a unary `not`.
fn rgf_inset_parts(expr: &Expr) -> Option<(&Expr, &crate::ast::InSetExpr)> {
    match expr {
        Expr::InSet { element, set, .. } => Some((element, set)),
        Expr::Paren { expr, .. } => rgf_inset_parts(expr),
        _ => None,
    }
}

/// Whether the non-rgf operand side of a supported atom is evaluable to
/// a constant: no rgf references, no `select` distribution (10.3.12.3's
/// sampler does not reduce a set) and no generative bitwise operators.
fn rgf_exp_side_ok(expr: &Expr, rgf: &BTreeSet<String>) -> bool {
    rgf_field_refs(expr, rgf).is_empty() && !rgf_exp_generative(expr)
}

/// Whether the expression contains a `select` distribution or a
/// generative bitwise operator anywhere in its expression tree.
fn rgf_exp_generative(expr: &Expr) -> bool {
    match expr {
        Expr::Select { .. } => true,
        Expr::Unary {
            op: UnaryOp::BitNot,
            ..
        } => true,
        Expr::Binary {
            op:
                BinaryOp::BitAnd
                | BinaryOp::BitOr
                | BinaryOp::BitXor
                | BinaryOp::ShiftLeft
                | BinaryOp::ShiftRight,
            ..
        } => true,
        Expr::Paren { expr, .. } => rgf_exp_generative(expr),
        Expr::Unary { expr, .. } => rgf_exp_generative(expr),
        Expr::Binary { lhs, rhs, .. } => rgf_exp_generative(lhs) || rgf_exp_generative(rhs),
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => {
            rgf_exp_generative(cond)
                || rgf_exp_generative(then_expr)
                || rgf_exp_generative(else_expr)
        }
        Expr::InSet { element, set, .. } => {
            rgf_exp_generative(element)
                || match set {
                    crate::ast::InSetExpr::Items(items) => items.iter().any(rgf_exp_generative),
                    crate::ast::InSetExpr::Range(low, high) => {
                        rgf_exp_generative(low) || rgf_exp_generative(high)
                    }
                    crate::ast::InSetExpr::Expr(expr) => rgf_exp_generative(expr),
                }
        }
        Expr::Call { callee, args, .. } => {
            rgf_exp_generative(callee) || args.iter().any(rgf_exp_generative)
        }
        Expr::Index { base, index, .. } => rgf_exp_generative(base) || rgf_exp_generative(index),
        Expr::CastAs { expr, .. } => rgf_exp_generative(expr),
        Expr::BitSlice {
            base, high, low, ..
        } => rgf_exp_generative(base) || rgf_exp_generative(high) || rgf_exp_generative(low),
        Expr::ListConcat { items, .. } => items.iter().any(rgf_exp_generative),
        Expr::SetLiteral { items, .. } => match items {
            crate::ast::InSetExpr::Items(items) => items.iter().any(rgf_exp_generative),
            crate::ast::InSetExpr::Range(low, high) => {
                rgf_exp_generative(low) || rgf_exp_generative(high)
            }
            crate::ast::InSetExpr::Expr(expr) => rgf_exp_generative(expr),
        },
        _ => false,
    }
}

/// The first involved rgf field in declaration order — the field an
/// E0317 names.
fn rgf_first_in(order: &[String], refs: &[String]) -> String {
    order
        .iter()
        .find(|name| refs.contains(name))
        .cloned()
        .unwrap_or_else(|| refs.first().cloned().unwrap_or_default())
}

/// The supported reduced-set constraint shapes (10.3.13), checked before
/// generation: `keep [soft] [bool-exp bool-op] rgf-exp rel-op exp
/// [bool-op bool-exp]` with `bool-op ∈ {&&, ||, =>}` and `rel-op ∈
/// {==, !=, in, not in, >, >=, <, <=}`, where the rgf side is a bare
/// field reference, the other side contains no rgf references, no
/// `select` and no generative bitwise operators. At most one rgf atom
/// appears in the whole constraint: two atoms naming different fields
/// would couple the fields' sets, which the per-field pass cannot
/// split (`a > 3 && b < 10` is E0317; two atoms for the same field
/// intersect or union soundly and stay supported). `Err` carries the
/// first involved rgf field in declaration order, for the E0317
/// message.
fn rgf_constraint_shape(
    constraint: &Expr,
    rgf: &BTreeSet<String>,
    order: &[String],
) -> Result<(), String> {
    rgf_shape_node(constraint, rgf, order).map(|_| ())
}

/// The field whose single rgf atom the (already shape-checked)
/// constraint carries, or `None` when it is rgf-free.
fn rgf_constraint_atom_field(
    constraint: &Expr,
    rgf: &BTreeSet<String>,
    order: &[String],
) -> Result<Option<String>, String> {
    rgf_shape_node(constraint, rgf, order)
}

/// One shape-walk outcome: rgf-free (`Ok(None)`), the one field the
/// walk's rgf atom constrains (`Ok(Some(field))`), or unsupported
/// (`Err(field)`).
fn rgf_shape_node(
    expr: &Expr,
    rgf: &BTreeSet<String>,
    order: &[String],
) -> Result<Option<String>, String> {
    match expr {
        Expr::Paren { expr, .. } => rgf_shape_node(expr, rgf, order),
        Expr::Binary {
            op: BinaryOp::LogicalAnd | BinaryOp::LogicalOr,
            lhs,
            rhs,
            ..
        } => {
            let left = rgf_shape_node(lhs, rgf, order)?;
            let right = rgf_shape_node(rhs, rgf, order)?;
            match (left, right) {
                (None, right) => Ok(right),
                (left, None) => Ok(left),
                (Some(left), Some(right)) => {
                    if left == right {
                        Ok(Some(left))
                    } else {
                        Err(rgf_first_in(order, &[left, right]))
                    }
                }
            }
        }
        // The guard of an implication is a bool-exp: rgf-free.
        Expr::Binary {
            op: BinaryOp::Imply,
            lhs,
            rhs,
            ..
        } => {
            let guard_refs = rgf_field_refs(lhs, rgf);
            if !guard_refs.is_empty() {
                return Err(rgf_first_in(order, &guard_refs));
            }
            rgf_shape_node(rhs, rgf, order)
        }
        Expr::Binary {
            op:
                BinaryOp::Eq
                | BinaryOp::NotEq
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge,
            lhs,
            rhs,
            ..
        } => {
            let left_refs = rgf_field_refs(lhs, rgf);
            let right_refs = rgf_field_refs(rhs, rgf);
            match (left_refs.is_empty(), right_refs.is_empty()) {
                (true, true) => Ok(None),
                (false, true) => rgf_atom_side(lhs, &left_refs, rhs, rgf, order),
                (true, false) => rgf_atom_side(rhs, &right_refs, lhs, rgf, order),
                (false, false) => {
                    let mut refs = left_refs;
                    refs.extend(right_refs);
                    Err(rgf_first_in(order, &refs))
                }
            }
        }
        // The `not in` spelling (and `!(f in set)`, parentheses
        // unwrapped): the same atom rules as `in`.
        Expr::Unary {
            op: UnaryOp::Not,
            expr: inner,
            ..
        } => {
            if let Some((element, set)) = rgf_inset_parts(inner) {
                let element_refs = rgf_field_refs(element, rgf);
                let set_refs = rgf_inset_refs(set, rgf);
                match element_refs.len() {
                    0 => {
                        if set_refs.is_empty() && !rgf_exp_generative_expr(set) {
                            Ok(None)
                        } else {
                            Err(rgf_first_in(order, &set_refs))
                        }
                    }
                    1 if rgf_bare_ref(element, &element_refs[0]) => {
                        if set_refs.is_empty() && !rgf_exp_generative_expr(set) {
                            Ok(Some(element_refs[0].clone()))
                        } else {
                            let mut refs = element_refs;
                            refs.extend(set_refs);
                            Err(rgf_first_in(order, &refs))
                        }
                    }
                    _ => Err(rgf_first_in(order, &element_refs)),
                }
            } else {
                let refs = rgf_field_refs(inner, rgf);
                if refs.is_empty() {
                    Ok(None)
                } else {
                    Err(rgf_first_in(order, &refs))
                }
            }
        }
        Expr::InSet { element, set, .. } => {
            let element_refs = rgf_field_refs(element, rgf);
            let set_refs = rgf_inset_refs(set, rgf);
            match element_refs.len() {
                0 => {
                    if set_refs.is_empty() && !rgf_exp_generative_expr(set) {
                        Ok(None)
                    } else {
                        Err(rgf_first_in(order, &set_refs))
                    }
                }
                1 if rgf_bare_ref(element, &element_refs[0]) => {
                    if set_refs.is_empty() && !rgf_exp_generative_expr(set) {
                        Ok(Some(element_refs[0].clone()))
                    } else {
                        let mut refs = element_refs;
                        refs.extend(set_refs);
                        Err(rgf_first_in(order, &refs))
                    }
                }
                _ => Err(rgf_first_in(order, &element_refs)),
            }
        }
        _ => {
            let refs = rgf_field_refs(expr, rgf);
            if refs.is_empty() {
                Ok(None)
            } else {
                Err(rgf_first_in(order, &refs))
            }
        }
    }
}

/// The generative check over an `in` right side (bounds, items or a
/// general set expression).
fn rgf_exp_generative_expr(set: &crate::ast::InSetExpr) -> bool {
    match set {
        crate::ast::InSetExpr::Items(items) => items.iter().any(rgf_exp_generative),
        crate::ast::InSetExpr::Range(low, high) => {
            rgf_exp_generative(low) || rgf_exp_generative(high)
        }
        crate::ast::InSetExpr::Expr(expr) => rgf_exp_generative(expr),
    }
}

/// One comparison atom of the shape walk: the rgf side must be a single
/// bare reference and the other side constant-evaluable.
fn rgf_atom_side(
    rgf_side: &Expr,
    refs: &[String],
    exp_side: &Expr,
    rgf: &BTreeSet<String>,
    order: &[String],
) -> Result<Option<String>, String> {
    if refs.len() == 1 && rgf_bare_ref(rgf_side, &refs[0]) && rgf_exp_side_ok(exp_side, rgf) {
        Ok(Some(refs[0].clone()))
    } else {
        Err(rgf_first_in(order, refs))
    }
}

/// Canonicalize intervals (5.2.12): sort, merge overlapping and
/// neighboring ones, drop empties.
pub(crate) fn canonical_set(mut intervals: Vec<(i128, i128)>) -> Vec<(i128, i128)> {
    intervals.retain(|(lo, hi)| lo <= hi);
    intervals.sort();
    let mut merged: Vec<(i128, i128)> = Vec::new();
    for (lo, hi) in intervals {
        match merged.last_mut() {
            Some((_, last_hi)) if lo <= last_hi.saturating_add(1) => {
                if hi > *last_hi {
                    *last_hi = hi;
                }
            }
            _ => merged.push((lo, hi)),
        }
    }
    merged
}

fn union_sets(a: &[(i128, i128)], b: &[(i128, i128)]) -> Value {
    let mut all = a.to_vec();
    all.extend_from_slice(b);
    Value::Set(canonical_set(all))
}

fn intersect_sets(a: &[(i128, i128)], b: &[(i128, i128)]) -> Value {
    let mut result = Vec::new();
    for (alo, ahi) in a {
        for (blo, bhi) in b {
            let lo = (*alo).max(*blo);
            let hi = (*ahi).min(*bhi);
            if lo <= hi {
                result.push((lo, hi));
            }
        }
    }
    Value::Set(canonical_set(result))
}

fn diff_sets(a: &[(i128, i128)], b: &[(i128, i128)]) -> Value {
    // Remove b's intervals from a's one at a time.
    let mut current = a.to_vec();
    for (blo, bhi) in b {
        let mut next = Vec::new();
        for (lo, hi) in current {
            if *bhi < lo || *blo > hi {
                next.push((lo, hi));
                continue;
            }
            if *blo > lo {
                next.push((lo, blo - 1));
            }
            if *bhi < hi {
                next.push((bhi + 1, hi));
            }
        }
        current = next;
    }
    Value::Set(canonical_set(current))
}

/// Render a set in canonical form (5.2.12): `[1..5,10]` — single-value
/// intervals show the value alone.
fn render_set(intervals: &[(i128, i128)]) -> String {
    let parts: Vec<String> = intervals
        .iter()
        .map(|(lo, hi)| {
            if lo == hi {
                format!("{lo}")
            } else {
                format!("{lo}..{hi}")
            }
        })
        .collect();
    format!("[{}]", parts.join(","))
}

/// Rebase an enclosing instance's constraints onto a generated
/// object's own field names (10.3.6-10.3.7's connected field sets, v1):
/// `p.v == select { .. }` gating `gen p` becomes `v == select { .. }`.
/// The dotted path an expression spells, when it is one: a bare
/// identifier or a chain of member accesses rooted at one. Anything else
/// (indexing, calls, literals, …) is not a simple path — `None`.
fn expr_path_segments(expr: &Expr) -> Option<Vec<String>> {
    match expr {
        Expr::Ident { name, .. } => Some(vec![name.clone()]),
        Expr::MemberAccess { object, name, .. } => {
            let mut segments = expr_path_segments(object)?;
            segments.push(name.clone());
            Some(segments)
        }
        _ => None,
    }
}

/// The path a constraint spells, with a leading `me`/`self` segment
/// stripped (constraint paths may be written me-relative).
fn constraint_path_segments(expr: &Expr) -> Option<Vec<String>> {
    let mut segments = expr_path_segments(expr)?;
    if segments
        .first()
        .is_some_and(|name| name == "me" || name == "self")
    {
        segments.remove(0);
    }
    Some(segments)
}

/// Whether the expression contains a member path whose segments extend
/// `prefix` (a chosen_from target path, `me`/`self`-normalized): the
/// constraint then constrains a path through the target, so it gates the
/// 10.5.8 element choice.
fn expr_extends_path(expr: &Expr, prefix: &[String]) -> bool {
    if let Some(segments) = constraint_path_segments(expr)
        && segments.len() >= prefix.len()
        && segments[..prefix.len()] == *prefix
    {
        return true;
    }
    match expr {
        Expr::MemberAccess { object, .. } => expr_extends_path(object, prefix),
        Expr::Call { callee, args, .. } => {
            expr_extends_path(callee, prefix)
                || args.iter().any(|arg| expr_extends_path(arg, prefix))
        }
        Expr::Index { base, index, .. } => {
            expr_extends_path(base, prefix) || expr_extends_path(index, prefix)
        }
        Expr::Binary { lhs, rhs, .. } => {
            expr_extends_path(lhs, prefix) || expr_extends_path(rhs, prefix)
        }
        Expr::Unary { expr: inner, .. } | Expr::Paren { expr: inner, .. } => {
            expr_extends_path(inner, prefix)
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => {
            expr_extends_path(cond, prefix)
                || expr_extends_path(then_expr, prefix)
                || expr_extends_path(else_expr, prefix)
        }
        Expr::BitSlice {
            base, high, low, ..
        } => {
            expr_extends_path(base, prefix)
                || expr_extends_path(high, prefix)
                || expr_extends_path(low, prefix)
        }
        Expr::CastAs { expr: inner, .. } => expr_extends_path(inner, prefix),
        Expr::InSet { element, set, .. } => {
            let set_has = match set {
                crate::ast::InSetExpr::Items(items) => {
                    items.iter().any(|item| expr_extends_path(item, prefix))
                }
                crate::ast::InSetExpr::Range(low, high) => {
                    expr_extends_path(low, prefix) || expr_extends_path(high, prefix)
                }
                crate::ast::InSetExpr::Expr(expr) => expr_extends_path(expr, prefix),
            };
            expr_extends_path(element, prefix) || set_has
        }
        Expr::IsA { expr: inner, .. } => expr_extends_path(inner, prefix),
        Expr::QualifiedField { base, .. } => expr_extends_path(base, prefix),
        Expr::ListConcat { items, .. } => items.iter().any(|item| expr_extends_path(item, prefix)),
        _ => false,
    }
}

/// Whether the constraint compares the chosen_from target as a whole
/// object — either operand of an equality, identity or list-identity
/// comparison, or the tested expression of an `is a` — a
/// pointer-equality or like-narrowing constraint on the target, which
/// the 10.5.8 protocol of this stage does not support (E0402). Returns
/// the unsupported family's name for the diagnostic; `None` when the
/// constraint does not touch the target whole (paths *through* it,
/// `p.x == q.y`, are ordinary constraints).
fn constraint_compares_target_whole(expr: &Expr, target: &[String]) -> Option<&'static str> {
    let whole_path =
        |expr: &Expr| constraint_path_segments(expr).is_some_and(|segments| segments == target);
    match expr {
        Expr::Binary { op, lhs, rhs, .. } => {
            if matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::NotEq
                    | BinaryOp::IdentityEq
                    | BinaryOp::IdentityNe
                    | BinaryOp::ListPtrEq
                    | BinaryOp::ListPtrNe
            ) && (whole_path(lhs) || whole_path(rhs))
            {
                return Some("pointer-equality");
            }
            constraint_compares_target_whole(lhs, target)
                .or_else(|| constraint_compares_target_whole(rhs, target))
        }
        Expr::IsA { expr: inner, .. } => {
            if whole_path(inner) {
                return Some("type-narrowing");
            }
            constraint_compares_target_whole(inner, target)
        }
        Expr::Unary { expr: inner, .. } | Expr::Paren { expr: inner, .. } => {
            constraint_compares_target_whole(inner, target)
        }
        _ => None,
    }
}

/// Render an expression for a diagnostic message: the common
/// constraint shapes verbatim, a placeholder for anything else.
fn expr_text(expr: &Expr) -> String {
    match expr {
        Expr::Ident { name, .. } => name.clone(),
        Expr::MemberAccess { object, name, .. } => format!("{}.{}", expr_text(object), name),
        Expr::Call { callee, args, .. } => format!(
            "{}({})",
            expr_text(callee),
            args.iter().map(expr_text).collect::<Vec<_>>().join(", ")
        ),
        Expr::Paren { expr: inner, .. } => format!("({})", expr_text(inner)),
        Expr::Index { base, index, .. } => format!("{}[{}]", expr_text(base), expr_text(index)),
        Expr::IntLiteral { text, .. }
        | Expr::RealLiteral { text, .. }
        | Expr::BitLiteral { text, .. } => text.clone(),
        Expr::BoolLiteral { value, .. } => {
            if *value {
                "TRUE".to_owned()
            } else {
                "FALSE".to_owned()
            }
        }
        Expr::StringLiteral { value, .. } => format!("\"{value}\""),
        _ => "list".to_owned(),
    }
}

/// A constraint rebases only when every path it references is rooted
/// at the generated object (depth two — `prefix.field`); anything else
/// (other roots, deeper paths, whole-object equalities) drops, because
/// it cannot evaluate against the generated instance's frame. Full
/// CFS scoping is a later milestone.
fn rebase_constraints<'c>(
    constraints: impl IntoIterator<Item = &'c KeepConstraint>,
    prefix: &str,
    is_constant: impl Fn(&str) -> bool,
) -> Vec<KeepConstraint> {
    let path = [prefix.to_owned()];
    constraints
        .into_iter()
        .filter(|constraint| !constraint.is_bind && expr_extends_path(&constraint.expr, &path))
        .filter_map(|constraint| {
            Some(KeepConstraint {
                expr: rebase_expr(&constraint.expr, prefix, &is_constant)?,
                ..constraint.clone()
            })
        })
        .collect()
}

fn rebase_expr(expr: &Expr, prefix: &str, is_constant: &impl Fn(&str) -> bool) -> Option<Expr> {
    match expr {
        Expr::Binary { op, lhs, rhs, span } => Some(Expr::Binary {
            op: *op,
            lhs: Box::new(rebase_expr(lhs, prefix, is_constant)?),
            rhs: Box::new(rebase_expr(rhs, prefix, is_constant)?),
            span: *span,
        }),
        Expr::Unary { op, expr, span } => Some(Expr::Unary {
            op: *op,
            expr: Box::new(rebase_expr(expr, prefix, is_constant)?),
            span: *span,
        }),
        Expr::Paren { expr, span } => Some(Expr::Paren {
            expr: Box::new(rebase_expr(expr, prefix, is_constant)?),
            span: *span,
        }),
        // `prefix.field` — depth two: the rebase target.
        Expr::MemberAccess {
            object,
            name,
            name_span,
            span,
        } => {
            let Expr::Ident { name: root, .. } = object.as_ref() else {
                return None;
            };
            if root == prefix {
                if is_constant(name) {
                    Some(Expr::MemberAccess {
                        object: Box::new(Expr::Ident {
                            name: "me".to_owned(),
                            span: *span,
                        }),
                        name: name.clone(),
                        name_span: *name_span,
                        span: *span,
                    })
                } else {
                    Some(Expr::Ident {
                        name: name.clone(),
                        span: *span,
                    })
                }
            } else {
                None
            }
        }
        // The select's weights are constants; the choice tokens stay as
        // written (the sampler evaluates them against the generated
        // object's frame).
        Expr::Select { arms, span } => Some(Expr::Select {
            arms: arms.clone(),
            span: *span,
        }),
        Expr::IntLiteral { .. }
        | Expr::RealLiteral { .. }
        | Expr::BitLiteral { .. }
        | Expr::BoolLiteral { .. }
        | Expr::StringLiteral { .. } => Some(expr.clone()),
        Expr::Ident { name, .. } if is_constant(name) => Some(expr.clone()),
        // A bare identifier is either the whole generated object (an
        // object equality — needs full CFS) or an unrelated name; both
        // drop.
        _ => None,
    }
}

/// The natural bounds of an integer scalar type (from `sample_int_in`'s
/// width table); `None` for non-integer scalars and compound types.
fn natural_range(ty: &TypeExpr) -> Option<(i128, i128)> {
    let TypeExpr::Scalar { base, width, .. } = ty else {
        return None;
    };
    if *base == ScalarBase::Bool {
        return None;
    }
    scalar_range(*base, width)
}

/// The number of independently ranked soft groups one generation site
/// enumerates. With `n` ranked soft constraints, `n <= SOFT_RANK_GROUPS`
/// gives each constraint its own group. Otherwise the
/// `SOFT_RANK_GROUPS - 1` highest-priority constraints keep their own
/// groups and the remaining lower-priority constraints form one group that
/// is kept or dropped together. A site therefore tries at most
/// `2^SOFT_RANK_GROUPS` (32) soft subsets, plus one final hard-only pass.
const SOFT_RANK_GROUPS: usize = 5;

/// The `keep soft` constraints one generation pass honours.
///
/// Soft policy (GEN-05). This follows the common reading of e soft
/// constraints; no reference text in this repository states it, so it
/// still needs reference-simulator confirmation:
///
/// - A later-declared soft constraint has higher priority than an earlier
///   one. Declaration order is the order of the type's elaborated
///   constraint list (base type, then extensions in load order), followed
///   by enclosing (`keeping` or parent) constraints.
/// - Soft constraints are dropped individually. The kept set is the
///   lexicographically greatest satisfiable subset by priority: a
///   higher-priority soft constraint is kept in preference to any number of
///   lower-priority ones, which matches considering the soft constraints
///   from highest priority down and keeping each one that is still
///   compatible with the hard constraints and the soft constraints already
///   kept.
/// - A soft `select` distribution (GEN-06) ranks below every ordinary soft
///   constraint: it biases within the range the kept constraints leave, so
///   it never displaces a value preference. Among themselves, later
///   selects win (see [`Interp::draw_selects`]).
///
/// Generation sites commit to the first pass that succeeds, so the subsets
/// are tried in descending lexicographic priority order (see
/// [`soft_subsets`]), bounded by [`SOFT_RANK_GROUPS`].
///
/// A selection only ranks the soft constraints of the site that built it.
/// Soft constraints outside that list (for example those added by an
/// active `when` subtype, or declared on another struct along a
/// `chosen_from` path) stay in force until the site's final hard-only pass.
#[derive(Debug, Clone, Default)]
struct SoftSelection {
    /// Ranked soft constraints this pass leaves out.
    dropped: Vec<KeepConstraint>,
    /// Leave out every soft constraint.
    hard_only: bool,
}

impl SoftSelection {
    fn hard_only() -> Self {
        Self {
            dropped: Vec::new(),
            hard_only: true,
        }
    }

    fn admits(&self, keep: &KeepConstraint) -> bool {
        !keep.is_soft || (!self.hard_only && !self.dropped.contains(keep))
    }

    /// This selection with the soft constraints `inner` leaves out also
    /// left out.
    fn narrowed(&self, inner: &SoftSelection) -> Self {
        Self {
            dropped: self.dropped.iter().chain(&inner.dropped).cloned().collect(),
            hard_only: self.hard_only || inner.hard_only,
        }
    }
}

/// The soft subsets of `constraints` in the order generation tries them:
/// every subset of the ranked groups in descending lexicographic priority
/// order, the highest-priority group being the most significant. The first
/// satisfiable subset in this order is the greatest one by priority. The
/// last entry drops every ranked soft constraint. Without soft constraints
/// the only entry keeps everything.
fn soft_subsets(constraints: &[&KeepConstraint]) -> Vec<SoftSelection> {
    let mut ranked: Vec<&KeepConstraint> = Vec::new();
    for keep in constraints {
        if keep.is_soft && !keep.is_bind && !ranked.contains(keep) {
            ranked.push(keep);
        }
    }
    // GEN-06: a select distribution biases within the range the other
    // constraints leave, so it ranks below every ordinary soft
    // constraint (keeping declaration order among the selects): when a
    // pass fails, the selects are dropped before any value preference.
    ranked.sort_by_key(|keep| first_select_span(&keep.expr).is_none());
    if ranked.is_empty() {
        return vec![SoftSelection::default()];
    }
    // Lowest priority first: `groups[bit]` is kept when `bit` is set.
    let groups: Vec<&[&KeepConstraint]> = if ranked.len() <= SOFT_RANK_GROUPS {
        ranked.chunks(1).collect()
    } else {
        let tail = ranked.len() - (SOFT_RANK_GROUPS - 1);
        std::iter::once(&ranked[..tail])
            .chain(ranked[tail..].chunks(1))
            .collect()
    };
    (0..1u32 << groups.len())
        .rev()
        .map(|kept| SoftSelection {
            dropped: groups
                .iter()
                .enumerate()
                .filter(|(bit, _)| kept & (1 << bit) == 0)
                .flat_map(|(_, group)| group.iter().map(|keep| (*keep).clone()))
                .collect(),
            hard_only: false,
        })
        .collect()
}

/// The generation passes over `constraints`: the soft subsets of
/// [`soft_subsets`], then (when there are soft constraints) one pass with
/// the hard constraints alone. Each pass carries its selection and the
/// admitted constraint expressions.
fn generation_constraint_passes<'a>(
    constraints: &'a [&KeepConstraint],
) -> impl Iterator<Item = (SoftSelection, Vec<Expr>)> + 'a {
    let mut selections = soft_subsets(constraints);
    if constraints.iter().any(|keep| keep.is_soft && !keep.is_bind) {
        selections.push(SoftSelection::hard_only());
    }
    selections.into_iter().map(move |selection| {
        let expressions = constraints
            .iter()
            .filter(|keep| !keep.is_bind && selection.admits(keep))
            .map(|keep| keep.expr.clone())
            .collect();
        (selection, expressions)
    })
}

/// Keep value predicates in source order. Distributions and binding
/// attributes contribute through other paths, so only their own conjuncts
/// are skipped during candidate verification.
fn generation_predicates(constraints: &[Expr]) -> Vec<&Expr> {
    fn collect<'a>(expr: &'a Expr, predicates: &mut Vec<&'a Expr>) {
        match expr {
            Expr::Binary {
                op: BinaryOp::LogicalAnd,
                lhs,
                rhs,
                ..
            } => {
                collect(lhs, predicates);
                collect(rhs, predicates);
            }
            Expr::Paren { expr, .. } => collect(expr, predicates),
            Expr::ChosenFrom { .. } => {}
            _ if generation_metadata(expr) => {}
            _ => predicates.push(expr),
        }
    }

    let mut predicates = Vec::new();
    for constraint in constraints {
        collect(constraint, &mut predicates);
    }
    predicates
}

enum JointOperand<'a> {
    Field(GenerationTarget<'a>, Option<&'a Expr>),
    Guard(&'a Expr),
}

fn named_generation_guard(mut expr: &Expr) -> Option<(&str, bool)> {
    let mut negated = false;
    loop {
        match expr {
            Expr::Paren { expr: inner, .. } => expr = inner,
            Expr::Unary {
                op: UnaryOp::Not,
                expr: inner,
                ..
            } => {
                negated = !negated;
                expr = inner;
            }
            _ => return scoped_field_name(expr).map(|name| (name, negated)),
        }
    }
}

fn fixed_generation_guard(expr: &Expr, is_fixed: &impl Fn(&str) -> bool) -> bool {
    match expr {
        Expr::BoolLiteral { .. } | Expr::RealLiteral { .. } | Expr::StringLiteral { .. } => true,
        Expr::Paren { expr, .. }
        | Expr::Unary {
            op: UnaryOp::Not,
            expr,
            ..
        } => fixed_generation_guard(expr, is_fixed),
        Expr::Binary {
            op:
                BinaryOp::Eq
                | BinaryOp::NotEq
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
                | BinaryOp::LogicalAnd
                | BinaryOp::LogicalOr
                | BinaryOp::Imply,
            lhs,
            rhs,
            ..
        } => fixed_generation_guard(lhs, is_fixed) && fixed_generation_guard(rhs, is_fixed),
        _ => fixed_generation_index(expr, is_fixed),
    }
}

/// Lower Boolean values to 0/1 in solver expressions. A Boolean used
/// as a predicate becomes a comparison, so the integer IR stays unchanged.
fn scope_generation_expr(
    expr: &mut Expr,
    predicate: bool,
    required: bool,
    bind: &mut impl FnMut(JointOperand<'_>, bool, crate::ast::Span) -> Option<(Expr, bool)>,
) -> bool {
    let binding = match expr {
        Expr::Ident { name, span } => bind(
            JointOperand::Field(GenerationTarget::Integer(name), None),
            required,
            *span,
        ),
        Expr::MemberAccess {
            object, name, span, ..
        } if matches!(object.as_ref(), Expr::Ident { name, .. } if name == "me" || name == "self") => {
            bind(
                JointOperand::Field(GenerationTarget::Integer(name), None),
                required,
                *span,
            )
        }
        Expr::Call { .. } => generation_target(expr)
            .and_then(|target| bind(JointOperand::Field(target, None), required, expr.span())),
        Expr::Index { base, index, span } => scoped_field_name(base).and_then(|name| {
            bind(
                JointOperand::Field(GenerationTarget::ListLength(name), Some(index)),
                required,
                *span,
            )
        }),
        Expr::BoolLiteral { value, span } => Some((
            Expr::IntLiteral {
                text: u8::from(*value).to_string(),
                span: *span,
            },
            true,
        )),
        Expr::IntLiteral { .. } | Expr::BitLiteral { .. } => return !predicate,
        Expr::Paren { expr, .. } => return scope_generation_expr(expr, predicate, required, bind),
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => {
            // A fixed condition selects the only evaluated arm. Lowering the
            // other arm could impose bounds for an index that is never read.
            let Some((
                Expr::BoolLiteral {
                    value: selected, ..
                },
                _,
            )) = bind(JointOperand::Guard(cond), required, cond.span())
            else {
                return false;
            };
            let arm = if selected { then_expr } else { else_expr };
            *expr = *arm.clone();
            return scope_generation_expr(expr, predicate, required, bind);
        }
        Expr::Unary { op, expr, .. } => {
            return (*op == UnaryOp::Not) == predicate
                && scope_generation_expr(expr, predicate, required && *op != UnaryOp::Not, bind);
        }
        Expr::Binary { op, lhs, rhs, span } => {
            if matches!(
                op,
                BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::Imply
            ) {
                if predicate
                    && let Some((Expr::BoolLiteral { value: left, .. }, _)) =
                        bind(JointOperand::Guard(lhs), required, lhs.span())
                {
                    let skip_rhs = match op {
                        BinaryOp::LogicalAnd | BinaryOp::Imply => !left,
                        _ => left,
                    };
                    *expr = if skip_rhs {
                        Expr::BoolLiteral {
                            value: *op != BinaryOp::LogicalAnd,
                            span: *span,
                        }
                    } else {
                        *rhs.clone()
                    };
                    return scope_generation_expr(expr, predicate, required, bind);
                }
                if !predicate
                    || !scope_generation_expr(
                        lhs,
                        true,
                        required && *op == BinaryOp::LogicalAnd,
                        bind,
                    )
                    || !scope_generation_expr(
                        rhs,
                        true,
                        required && *op == BinaryOp::LogicalAnd,
                        bind,
                    )
                {
                    return false;
                }
                if *op == BinaryOp::Imply {
                    *op = BinaryOp::LogicalOr;
                    **lhs = Expr::Unary {
                        op: UnaryOp::Not,
                        expr: lhs.clone(),
                        span: *span,
                    };
                }
                return true;
            }
            let comparison = matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::NotEq
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
            );
            return comparison == predicate
                && scope_generation_expr(lhs, false, required, bind)
                && scope_generation_expr(rhs, false, required, bind);
        }
        Expr::InSet { element, set, .. } => {
            return predicate
                && scope_generation_expr(element, false, required, bind)
                && match set {
                    crate::ast::InSetExpr::Range(low, high) => {
                        scope_generation_expr(low, false, required, bind)
                            && scope_generation_expr(high, false, required, bind)
                    }
                    crate::ast::InSetExpr::Items(items) => items
                        .iter_mut()
                        .all(|item| scope_generation_expr(item, false, required, bind)),
                    crate::ast::InSetExpr::Expr(_) => false,
                };
        }
        _ => None,
    };
    let Some((binding, boolean)) = binding else {
        return false;
    };
    if predicate {
        if !boolean {
            return false;
        }
        let span = binding.span();
        *expr = Expr::Binary {
            op: BinaryOp::Eq,
            lhs: Box::new(binding),
            rhs: Box::new(Expr::IntLiteral {
                text: "1".to_owned(),
                span,
            }),
            span,
        };
    } else {
        *expr = binding;
    }
    true
}

fn scoped_field_name(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Ident { name, .. } => Some(name),
        Expr::Paren { expr, .. } => scoped_field_name(expr),
        Expr::MemberAccess { object, name, .. } if matches!(object.as_ref(), Expr::Ident { name, .. } if name == "me" || name == "self") => {
            Some(name)
        }
        _ => None,
    }
}

struct GeneratedIndexField<'a> {
    name: &'a str,
    sign: i64,
    stride: Option<&'a Expr>,
}

struct GeneratedIndexDifference {
    fields: std::ops::Range<usize>,
    fixed_terms: std::ops::Range<usize>,
    sign: i64,
}

#[derive(Default)]
struct GeneratedIndex<'a> {
    fields: Vec<GeneratedIndexField<'a>>,
    fixed_offsets: Vec<(&'a Expr, i64)>,
    nested_differences: Vec<GeneratedIndexDifference>,
}

/// Collect the bounded generated fields and fixed terms in an index.
fn generated_index<'a>(
    expr: &'a Expr,
    is_fixed: &impl Fn(&str) -> bool,
) -> Option<GeneratedIndex<'a>> {
    fn collect<'a>(
        expr: &'a Expr,
        sign: i64,
        is_fixed: &impl Fn(&str) -> bool,
        index: &mut GeneratedIndex<'a>,
    ) -> bool {
        if fixed_generation_index(expr, is_fixed) {
            index.fixed_offsets.push((expr, sign));
            return true;
        }
        let (name, stride) = match expr {
            Expr::Paren { expr, .. } => return collect(expr, sign, is_fixed, index),
            Expr::Binary {
                op: BinaryOp::Add,
                lhs,
                rhs,
                ..
            } => {
                return collect(lhs, sign, is_fixed, index) && collect(rhs, sign, is_fixed, index);
            }
            Expr::Binary {
                op: BinaryOp::Sub,
                lhs,
                rhs,
                ..
            } => {
                let first_field = index.fields.len();
                let first_fixed = index.fixed_offsets.len();
                if !collect(lhs, sign, is_fixed, index) || !collect(rhs, -sign, is_fixed, index) {
                    return false;
                }
                index.nested_differences.push(GeneratedIndexDifference {
                    fields: first_field..index.fields.len(),
                    fixed_terms: first_fixed..index.fixed_offsets.len(),
                    sign,
                });
                return true;
            }
            Expr::Binary {
                op: BinaryOp::Mul,
                lhs,
                rhs,
                ..
            } => {
                let Some((name, stride)) =
                    [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())]
                        .into_iter()
                        .find_map(|(field, stride)| {
                            let name = scoped_field_name(field).filter(|name| !is_fixed(name))?;
                            fixed_generation_index(stride, is_fixed).then_some((name, stride))
                        })
                else {
                    return false;
                };
                (name, Some(stride))
            }
            _ => {
                let Some(name) = scoped_field_name(expr) else {
                    return false;
                };
                (name, None)
            }
        };
        if index.fields.len() == MAX_JOINT_INDEX_FIELDS {
            return false;
        }
        index
            .fields
            .push(GeneratedIndexField { name, sign, stride });
        true
    }

    let mut expr = expr;
    while let Expr::Paren { expr: inner, .. } = expr {
        expr = inner;
    }
    let mut index = GeneratedIndex::default();
    let supported = if let Expr::Binary {
        op: BinaryOp::Sub,
        lhs,
        rhs,
        ..
    } = expr
    {
        collect(lhs, 1, is_fixed, &mut index) && collect(rhs, -1, is_fixed, &mut index)
    } else {
        collect(expr, 1, is_fixed, &mut index)
    };
    (supported && !index.fields.is_empty()).then_some(index)
}

// Only evaluate side-effect-free arithmetic over inputs that cannot change
// while the joint problem is being solved. Keep the original typed expression.
fn fixed_generation_index(expr: &Expr, is_fixed: &impl Fn(&str) -> bool) -> bool {
    match expr {
        Expr::IntLiteral { .. } | Expr::BitLiteral { .. } => true,
        Expr::Ident { name, .. } => is_fixed(name),
        Expr::MemberAccess { object, name, .. } if matches!(object.as_ref(), Expr::Ident { name, .. } if name == "me" || name == "self") => {
            is_fixed(name)
        }
        Expr::Paren { expr, .. }
        | Expr::Unary {
            op: UnaryOp::Negate | UnaryOp::Plus | UnaryOp::BitNot,
            expr,
            ..
        } => fixed_generation_index(expr, is_fixed),
        Expr::Binary {
            op:
                BinaryOp::Add
                | BinaryOp::Sub
                | BinaryOp::Mul
                | BinaryOp::Div
                | BinaryOp::Mod
                | BinaryOp::BitAnd
                | BinaryOp::BitOr
                | BinaryOp::BitXor
                | BinaryOp::ShiftLeft
                | BinaryOp::ShiftRight,
            lhs,
            rhs,
            ..
        } => fixed_generation_index(lhs, is_fixed) && fixed_generation_index(rhs, is_fixed),
        _ => false,
    }
}

fn fold_generation_integers(expr: &mut Expr, constant: &impl Fn(&str) -> Option<i128>) {
    match expr {
        Expr::Ident { name, span } => {
            let constant = constant(name);
            if let Some(value) = constant {
                *expr = Expr::IntLiteral {
                    text: value.to_string(),
                    span: *span,
                };
            }
        }
        Expr::Binary { lhs, rhs, .. } => {
            fold_generation_integers(lhs, constant);
            fold_generation_integers(rhs, constant);
        }
        Expr::Unary { expr, .. } | Expr::Paren { expr, .. } => {
            fold_generation_integers(expr, constant)
        }
        Expr::InSet { element, set, .. } => {
            fold_generation_integers(element, constant);
            match set {
                crate::ast::InSetExpr::Range(low, high) => {
                    fold_generation_integers(low, constant);
                    fold_generation_integers(high, constant);
                }
                crate::ast::InSetExpr::Items(items) => {
                    for item in items {
                        fold_generation_integers(item, constant);
                    }
                }
                crate::ast::InSetExpr::Expr(_) => {}
            }
        }
        _ => {}
    }
}

/// Predicates that can run in the parent view without looking up branch fields.
fn shared_generation_predicate(expr: &Expr, fields: &BTreeSet<String>) -> bool {
    match expr {
        Expr::Ident { name, .. } => fields.contains(name) || predefined_constant(name).is_some(),
        Expr::MemberAccess { object, name, .. } => {
            matches!(object.as_ref(), Expr::Ident { name, .. } if name == "me" || name == "self")
                && fields.contains(name)
        }
        Expr::IntLiteral { .. } | Expr::BoolLiteral { .. } => true,
        Expr::Unary { expr, .. } | Expr::Paren { expr, .. } => {
            shared_generation_predicate(expr, fields)
        }
        Expr::Binary { lhs, rhs, .. } => {
            shared_generation_predicate(lhs, fields) && shared_generation_predicate(rhs, fields)
        }
        _ => false,
    }
}

fn generation_metadata(expr: &Expr) -> bool {
    expr_calls_any(
        expr,
        &[
            "hdl_path",
            "delayed",
            "soft",
            "select",
            "edge",
            "pack_options",
            "per_inst_cover",
        ],
    )
}

/// One `<path> == select { .. }` leaf of a constraint conjunction
/// (GEN-06): the constrained path (`me`/`self`-normalized), the arms and
/// the select's span. Either operand may carry the select.
struct SelectLeaf<'a> {
    path: Vec<String>,
    arms: &'a [crate::ast::SelectArm],
    span: crate::ast::Span,
}

/// The select leaves of one constraint, or the span of a `select` in a
/// position no generation rule gives a meaning (under `or`, `=>`, `not`,
/// a comparison other than `==`, arithmetic, or compared with something
/// other than a field path).
fn select_leaves(expr: &Expr) -> Result<Vec<SelectLeaf<'_>>, crate::ast::Span> {
    match expr {
        Expr::Binary {
            op: BinaryOp::LogicalAnd,
            lhs,
            rhs,
            ..
        } => {
            let mut leaves = select_leaves(lhs)?;
            leaves.extend(select_leaves(rhs)?);
            Ok(leaves)
        }
        Expr::Paren { expr: inner, .. } => select_leaves(inner),
        Expr::Binary {
            op: BinaryOp::Eq,
            lhs,
            rhs,
            ..
        } if let Some(leaf) = [(lhs, rhs), (rhs, lhs)]
            .into_iter()
            .find_map(|(side, other)| {
                let mut other = other.as_ref();
                while let Expr::Paren { expr: inner, .. } = other {
                    other = inner;
                }
                let Expr::Select { arms, span } = other else {
                    return None;
                };
                let path = constraint_path_segments(side)?;
                (!path.is_empty() && first_select_span(side).is_none()).then(|| SelectLeaf {
                    path,
                    arms,
                    span: *span,
                })
            }) =>
        {
            Ok(vec![leaf])
        }
        _ => match first_select_span(expr) {
            Some(span) => Err(span),
            None => Ok(Vec::new()),
        },
    }
}

/// The span of the first `select` distribution anywhere in `expr`.
fn first_select_span(expr: &Expr) -> Option<crate::ast::Span> {
    let mut found = None;
    crate::check::for_each_sub_expr(expr, &mut |sub| {
        if found.is_none()
            && let Expr::Select { span, .. } = sub
        {
            found = Some(*span);
        }
    });
    found
}

/// The syntactic form of one select arm's choice (GEN-06), parsed from
/// the arm's recorded tokens:
///
/// - `min`, `max`, `edges`, `others` and `pass` (a single keyword);
/// - `normal(center, stddev)`;
/// - a bracketed range list `[a, b .. c, ..]`, whose items are single
///   values or inclusive `low .. high` ranges;
/// - any other expression, read as a single value.
enum SelectChoiceSyntax {
    Keyword(&'static str),
    Normal(Expr, Expr),
    Set(Vec<(Expr, Option<Expr>)>),
    Value(Expr),
}

fn parse_select_choice(tokens: &[Token]) -> Result<SelectChoiceSyntax, String> {
    let parse = |tokens: &[Token]| {
        if tokens.is_empty() {
            return Err("an empty operand".to_owned());
        }
        crate::parser::parse_expression_tokens(tokens).map_err(|_| {
            format!(
                "'{}' is not an expression",
                crate::macros::render_tokens_text(tokens)
            )
        })
    };
    if let [token] = tokens
        && let TokenKind::Identifier(word) | TokenKind::Keyword(word) = &token.kind
    {
        // The literals keep the keyword 'static (no borrow of tokens).
        let keyword = match word.as_str() {
            "min" => Some("min"),
            "max" => Some("max"),
            "edges" => Some("edges"),
            "others" => Some("others"),
            "pass" => Some("pass"),
            _ => None,
        };
        if let Some(keyword) = keyword {
            return Ok(SelectChoiceSyntax::Keyword(keyword));
        }
    }
    if let Some(TokenKind::Identifier(word) | TokenKind::Keyword(word)) =
        tokens.first().map(|token| &token.kind)
        && word == "normal"
        && token_kind_is_punct(tokens.get(1), "(")
    {
        if tokens.len() < 3
            || !token_kind_is_punct(tokens.last(), ")")
            || closing_bracket(tokens, 1) != Some(tokens.len() - 1)
        {
            return Err("normal() takes '(center, stddev)'".to_owned());
        }
        let parts = split_top_level(&tokens[2..tokens.len() - 1], ",");
        let [center, stddev] = parts.as_slice() else {
            return Err("normal() takes two arguments, center and stddev".to_owned());
        };
        return Ok(SelectChoiceSyntax::Normal(parse(center)?, parse(stddev)?));
    }
    if token_kind_is_punct(tokens.first(), "[")
        && closing_bracket(tokens, 0) == Some(tokens.len() - 1)
    {
        let mut items = Vec::new();
        for item in split_top_level(&tokens[1..tokens.len() - 1], ",") {
            match split_top_level(item, "..").as_slice() {
                [value] => items.push((parse(value)?, None)),
                [low, high] => items.push((parse(low)?, Some(parse(high)?))),
                _ => {
                    return Err(format!(
                        "'{}' is not a value or a 'low .. high' range",
                        crate::macros::render_tokens_text(item)
                    ));
                }
            }
        }
        if items.is_empty() {
            return Err("an empty range list".to_owned());
        }
        return Ok(SelectChoiceSyntax::Set(items));
    }
    Ok(SelectChoiceSyntax::Value(parse(tokens)?))
}

/// The index of the bracket closing the one at `open` (`(`/`[`/`{`).
fn closing_bracket(tokens: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        match &token.kind {
            TokenKind::Punctuation(p) if matches!(p.as_str(), "(" | "[" | "{") => depth += 1,
            TokenKind::Punctuation(p) if matches!(p.as_str(), ")" | "]" | "}") => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// Split `tokens` at the `separator` punctuation outside any brackets.
fn split_top_level<'t>(tokens: &'t [Token], separator: &str) -> Vec<&'t [Token]> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        match &token.kind {
            TokenKind::Punctuation(p) if matches!(p.as_str(), "(" | "[" | "{") => depth += 1,
            TokenKind::Punctuation(p) if matches!(p.as_str(), ")" | "]" | "}") => {
                depth = depth.saturating_sub(1)
            }
            TokenKind::Punctuation(p) if p == separator && depth == 0 => {
                parts.push(&tokens[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&tokens[start..]);
    parts
}

/// Evaluate a select argument using the language's expression precedence
/// and the same checked constant arithmetic as declaration bounds.
fn eval_choice_const(expr: &Expr, defines: &BTreeMap<String, Expr>) -> Option<crate::elab::Const> {
    crate::elab::eval_const_expr(expr, &BTreeMap::new(), defines, 0)
}

/// Whether `expr` is a predicate over `field` alone (with constants):
/// literals, the field, named constants, operators and bracketed `in`
/// sets — the nodes [`fold_generation_integers`] substitutes through.
fn single_field_predicate(expr: &Expr, field: &str, is_constant: &impl Fn(&str) -> bool) -> bool {
    fn pure(
        expr: &Expr,
        field: &str,
        is_constant: &impl Fn(&str) -> bool,
        mentions: &mut bool,
    ) -> bool {
        match expr {
            Expr::IntLiteral { .. } | Expr::BoolLiteral { .. } => true,
            Expr::Ident { name, .. } if name == field => {
                *mentions = true;
                true
            }
            Expr::Ident { name, .. } => is_constant(name),
            Expr::Binary { lhs, rhs, .. } => {
                pure(lhs, field, is_constant, mentions) && pure(rhs, field, is_constant, mentions)
            }
            Expr::Unary { expr, .. } | Expr::Paren { expr, .. } => {
                pure(expr, field, is_constant, mentions)
            }
            Expr::InSet { element, set, .. } => {
                pure(element, field, is_constant, mentions)
                    && match set {
                        crate::ast::InSetExpr::Range(low, high) => {
                            pure(low, field, is_constant, mentions)
                                && pure(high, field, is_constant, mentions)
                        }
                        crate::ast::InSetExpr::Items(items) => items
                            .iter()
                            .all(|item| pure(item, field, is_constant, mentions)),
                        crate::ast::InSetExpr::Expr(_) => false,
                    }
            }
            _ => false,
        }
    }
    let mut mentions = false;
    pure(expr, field, is_constant, &mut mentions) && mentions
}

fn token_kind_is_punct(token: Option<&Token>, symbol: &str) -> bool {
    token.is_some_and(|token| matches!(&token.kind, TokenKind::Punctuation(p) if p == symbol))
}

/// Whether one monitored sample crosses the edge. `rise`/`fall`/`change`
/// follow the 9.7.3 reading — "equivalent to the behavior of @sim
/// TEs", transitions detected between defined values only. There is no
/// X/Z value model here, so `any_change` degrades to `change`, and the
/// first sample (no previous value) only establishes the baseline.
fn edge_fires(edge: &str, previous: Option<i128>, value: i128) -> bool {
    let Some(previous) = previous else {
        return false;
    };
    match edge {
        "rise" => previous != 1 && value == 1,
        "fall" => previous != 0 && value == 0,
        // `change` and (without MVL values) `any_change`.
        _ => previous != value,
    }
}

/// The sampling events that occur every virtual cycle in this model:
/// `sys.any` — in stand-alone operation the only event that occurs
/// automatically, the stand-alone clock (11.1.4.1.1); `sys.new_time` —
/// emitted on every sys.any in stand-alone operation (11.1.4.1.7); and
/// `sim` — the simulation tick the virtual cycles stand in for
/// (11.1.4.2). A TCM sampled by one of these keeps the every-cycle
/// implicit sync; any other declared sampling event gates the entry on
/// the event's occurrence.
fn is_every_cycle_event(path: &str) -> bool {
    matches!(
        path,
        "sys.any" | "any" | "sys.new_time" | "new_time" | "sim"
    )
}

fn temporal_sampling_is_global(sampling: Option<&crate::ast::TemporalExpr>) -> bool {
    match sampling {
        None | Some(crate::ast::TemporalExpr::Cycle) => true,
        Some(crate::ast::TemporalExpr::Group(te)) => temporal_sampling_is_global(Some(te)),
        Some(crate::ast::TemporalExpr::EventRef { path }) => is_every_cycle_event(&path.join(".")),
        _ => false,
    }
}

/// The `keep <port>.edge() == <value>` attribute values (9.7.3) per
/// (type name, port name), read structurally from the composed
/// constraints (either orientation, call on either side). Values outside
/// the modeled subset (`change`/`rise`/`fall`/`any_change` — the MVL
/// transitions need an MVL value model) fall back to the `change`
/// default at the sampling point.
fn collect_port_edge_attributes(elaborated: &Elaborated) -> BTreeMap<(String, String), String> {
    let mut edges = BTreeMap::new();
    for ty in &elaborated.types {
        for constraint in &ty.constraints {
            let Expr::Binary {
                op: BinaryOp::Eq,
                lhs,
                rhs,
                ..
            } = &constraint.expr
            else {
                continue;
            };
            for (call, value) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())] {
                let Expr::Call { callee, args, .. } = call else {
                    continue;
                };
                if !args.is_empty() {
                    continue;
                }
                let Expr::MemberAccess {
                    object,
                    name: method,
                    ..
                } = callee.as_ref()
                else {
                    continue;
                };
                if method != "edge" {
                    continue;
                }
                let (Expr::Ident { name: port, .. }, Expr::Ident { name: edge, .. }) =
                    (object.as_ref(), value)
                else {
                    continue;
                };
                edges.insert((ty.name.clone(), port.clone()), edge.clone());
            }
        }
    }
    edges
}

/// The attribute routines whose `keep` constraints are declarative
/// settings rather than value constraints: generation skips any
/// conjunct that calls one (see [`generation_metadata`]), so each such
/// constraint must be consumed by a recorder or reported.
const KEEP_ATTRIBUTES: &[&str] = &[
    "hdl_path",
    "delayed",
    "edge",
    "pack_options",
    "per_inst_cover",
];

/// The `edge()` values the event-port sampler models (9.7.3); others
/// would fall back to `change` at the sampling point.
const MODELED_EDGES: &[&str] = &["change", "rise", "fall", "any_change"];

/// The first [`KEEP_ATTRIBUTES`] routine called anywhere in `expr`.
/// Unlike [`expr_calls_any`], a `select` distribution does not match.
fn keep_attribute_call(expr: &Expr) -> Option<&'static str> {
    let mut found = None;
    let mut visit = |expr: &Expr| {
        if found.is_some() {
            return;
        }
        if let Expr::Call { callee, .. } = expr {
            let name = match callee.as_ref() {
                Expr::Ident { name, .. } | Expr::MemberAccess { name, .. } => name.as_str(),
                _ => return,
            };
            found = KEEP_ATTRIBUTES.iter().copied().find(|attr| *attr == name);
        }
    };
    walk_keep_expr(expr, &mut visit);
    found
}

/// Visit `expr` and the sub-expressions [`expr_calls_any`] descends
/// into, in the same shape.
fn walk_keep_expr(expr: &Expr, visit: &mut impl FnMut(&Expr)) {
    visit(expr);
    match expr {
        Expr::Call { callee, args, .. } => {
            walk_keep_expr(callee, visit);
            for arg in args {
                walk_keep_expr(arg, visit);
            }
        }
        Expr::MemberAccess { object, .. } => walk_keep_expr(object, visit),
        Expr::Unary { expr: inner, .. }
        | Expr::Paren { expr: inner, .. }
        | Expr::CastAs { expr: inner, .. } => walk_keep_expr(inner, visit),
        Expr::Binary { lhs, rhs, .. } => {
            walk_keep_expr(lhs, visit);
            walk_keep_expr(rhs, visit);
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => {
            walk_keep_expr(cond, visit);
            walk_keep_expr(then_expr, visit);
            walk_keep_expr(else_expr, visit);
        }
        Expr::BitSlice {
            base, high, low, ..
        } => {
            walk_keep_expr(base, visit);
            walk_keep_expr(high, visit);
            walk_keep_expr(low, visit);
        }
        Expr::Index { base, index, .. } => {
            walk_keep_expr(base, visit);
            walk_keep_expr(index, visit);
        }
        Expr::InSet { element, set, .. } => {
            walk_keep_expr(element, visit);
            match set {
                crate::ast::InSetExpr::Items(items) => {
                    for item in items {
                        walk_keep_expr(item, visit);
                    }
                }
                crate::ast::InSetExpr::Range(low, high) => {
                    walk_keep_expr(low, visit);
                    walk_keep_expr(high, visit);
                }
                crate::ast::InSetExpr::Expr(inner) => walk_keep_expr(inner, visit),
            }
        }
        Expr::ChosenFrom { target, list, .. } => {
            walk_keep_expr(target, visit);
            walk_keep_expr(list, visit);
        }
        _ => {}
    }
}

/// A whole-constraint attribute equality `<object>.<attribute>() ==
/// <value>` in either orientation: (object name, attribute, value).
fn keep_attribute_equality(expr: &Expr) -> Option<(&str, &str, &Expr)> {
    let Expr::Binary {
        op: BinaryOp::Eq,
        lhs,
        rhs,
        ..
    } = expr
    else {
        return None;
    };
    for (call, value) in [(lhs.as_ref(), rhs.as_ref()), (rhs.as_ref(), lhs.as_ref())] {
        let Expr::Call { callee, args, .. } = call else {
            continue;
        };
        if !args.is_empty() {
            continue;
        }
        let Expr::MemberAccess { object, name, .. } = callee.as_ref() else {
            continue;
        };
        let Expr::Ident { name: object, .. } = object.as_ref() else {
            continue;
        };
        if KEEP_ATTRIBUTES.contains(&name.as_str()) {
            return Some((object, name, value));
        }
    }
    None
}

/// GEN-07's classification of one `keep` in the type `ty` that carries
/// it. `Ok(true)`: a declarative binding or attribute the elaborator or
/// the port model recorded for `ty`. `Ok(false)`: a value constraint —
/// generation enforces it (solver or rejection predicate). `Err`: a
/// binding or attribute form nothing records, so generation would
/// silently skip it; the message says why.
fn classify_keep(
    ty: &crate::elab::ElaboratedType,
    keep: &KeepConstraint,
    binds: &BTreeMap<String, Vec<(String, String)>>,
    unbound: &BTreeMap<String, Vec<String>>,
    edges: &BTreeMap<(String, String), String>,
) -> Result<bool, String> {
    let port = |name: &str| ty.ports.iter().find(|port| port.name == name);
    if keep.is_bind {
        // 9.13: the port model keeps type-level binds between two of the
        // type's own ports, and `bind(p, empty)`.
        if let Expr::Call { args, .. } = &keep.expr
            && let [
                Expr::Ident { name: first, .. },
                Expr::Ident { name: second, .. },
            ] = args.as_slice()
        {
            let pair = (first.clone(), second.clone());
            if binds
                .get(&ty.name)
                .is_some_and(|edges| edges.contains(&pair))
                || (second == "empty"
                    && unbound
                        .get(&ty.name)
                        .is_some_and(|ports| ports.contains(first)))
            {
                return Ok(true);
            }
        }
        return Err(
            "only `keep bind(p, q)` between two ports of the declaring unit and \
             `keep bind(p, empty)` are modeled (9.13); this binding is neither recorded \
             nor a generation constraint"
                .to_owned(),
        );
    }
    let Some(attribute) = keep_attribute_call(&keep.expr) else {
        return Ok(false);
    };
    let recorded =
        keep_attribute_equality(&keep.expr).is_some_and(|(object, name, value)| match name {
            "hdl_path" => {
                matches!(value, Expr::StringLiteral { .. })
                    && port(object).is_some_and(|port| port.hdl_path.is_some())
            }
            "edge" => {
                matches!(value, Expr::Ident { name, .. } if MODELED_EDGES.contains(&name.as_str()))
                    && port(object).is_some_and(|port| port.is_event)
                    && edges.contains_key(&(ty.name.clone(), object.to_owned()))
            }
            "pack_options" | "per_inst_cover" => ty
                .unit_attributes
                .iter()
                .any(|(field, attr, _)| field == object && attr == name),
            _ => false,
        });
    if recorded {
        return Ok(true);
    }
    if attribute != "delayed" && keep_attribute_equality(&keep.expr).is_none() {
        return Err(format!(
            "{attribute}() is recorded only from a whole-constraint \
             `<name>.{attribute}() == <value>`; generation skips the conjuncts that \
             call it, so that part of this constraint is neither recorded nor enforced"
        ));
    }
    Err(match attribute {
        "hdl_path" => "only `<port>.hdl_path() == \"<path>\"` on a port of the declaring \
             type is recorded (as the port's HDL binding); this hdl_path() constraint is \
             neither recorded nor a generation constraint"
            .to_owned(),
        "delayed" => "the delayed() port attribute is not modeled (port writes reach the \
             simulator bridge in the cycle they are made); this constraint is neither \
             enforced nor a generation constraint"
            .to_owned(),
        "edge" => "only `<event port>.edge() == change|rise|fall|any_change` is recorded \
             for event-port sampling (9.7.3); this edge() constraint is neither recorded \
             nor a generation constraint"
            .to_owned(),
        _ => format!(
            "only `<field>.{attribute}() == <value>` naming a field of the same \
             declaration is recorded (7.3.4/7.3.5); this {attribute}() constraint is \
             neither recorded nor a generation constraint"
        ),
    })
}

/// The E0424 diagnostics of GEN-07: every `keep` that is neither a
/// value constraint generation enforces nor a binding/attribute some
/// type records (see [`classify_keep`]). A constraint composed into
/// several types (a base and its `like`/`when` views) is reported once,
/// and not at all when any carrying type records it.
fn unconsumed_keep_forms(
    elaborated: &Elaborated,
    binds: &BTreeMap<String, Vec<(String, String)>>,
    unbound: &BTreeMap<String, Vec<String>>,
    edges: &BTreeMap<(String, String), String>,
) -> Vec<ExecError> {
    let mut consumed: Vec<crate::ast::Span> = Vec::new();
    let mut rejected: Vec<(crate::ast::Span, String)> = Vec::new();
    for ty in &elaborated.types {
        for keep in &ty.constraints {
            match classify_keep(ty, keep, binds, unbound, edges) {
                Ok(true) => consumed.push(keep.span),
                Ok(false) => {}
                Err(reason) => {
                    if !rejected.iter().any(|(span, _)| *span == keep.span) {
                        rejected.push((keep.span, reason));
                    }
                }
            }
        }
    }
    rejected
        .into_iter()
        .filter(|(span, _)| !consumed.contains(span))
        .map(|(span, reason)| {
            ExecError::new(
                "E0424",
                format!("keep constraint cannot participate in generation: {reason}"),
                span.0,
                span.1,
            )
        })
        .collect()
}

/// Whether the expression calls any of the named routines anywhere in its
/// tree (including as a member call like `x.hdl_path()`).
pub(crate) fn expr_calls_any(expr: &Expr, names: &[&str]) -> bool {
    match expr {
        Expr::Call { callee, args, .. } => {
            let callee_name = match callee.as_ref() {
                Expr::Ident { name, .. } => Some(name.as_str()),
                Expr::MemberAccess { name, .. } => Some(name.as_str()),
                _ => None,
            };
            callee_name.is_some_and(|name| names.contains(&name))
                || args.iter().any(|arg| expr_calls_any(arg, names))
        }
        Expr::MemberAccess { object, .. } => expr_calls_any(object, names),
        // A `select { .. }` distribution marks its whole constraint as a
        // distribution — the rejection predicate treats it as a no-op.
        Expr::Select { .. } => true,
        Expr::Unary { expr: inner, .. }
        | Expr::Paren { expr: inner, .. }
        | Expr::CastAs { expr: inner, .. } => expr_calls_any(inner, names),
        Expr::Binary { lhs, rhs, .. } => expr_calls_any(lhs, names) || expr_calls_any(rhs, names),
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => {
            expr_calls_any(cond, names)
                || expr_calls_any(then_expr, names)
                || expr_calls_any(else_expr, names)
        }
        Expr::BitSlice {
            base, high, low, ..
        } => {
            expr_calls_any(base, names) || expr_calls_any(high, names) || expr_calls_any(low, names)
        }
        Expr::Index { base, index, .. } => {
            expr_calls_any(base, names) || expr_calls_any(index, names)
        }
        Expr::InSet { element, set, .. } => {
            let set_has = match set {
                crate::ast::InSetExpr::Items(items) => {
                    items.iter().any(|item| expr_calls_any(item, names))
                }
                crate::ast::InSetExpr::Range(low, high) => {
                    expr_calls_any(low, names) || expr_calls_any(high, names)
                }
                crate::ast::InSetExpr::Expr(expr) => expr_calls_any(expr, names),
            };
            expr_calls_any(element, names) || set_has
        }
        Expr::ChosenFrom { target, list, .. } => {
            expr_calls_any(target, names) || expr_calls_any(list, names)
        }
        _ => false,
    }
}

fn as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Int(i) => Some(*i as f64),
        Value::Real(r) => Some(*r),
        _ => None,
    }
}

/// Whether an `in_table` tuple element and a row element may be compared
/// at all (clause 4.11.8): same-kind scalars, the mixed integer/real
/// pair (as `==` accepts), objects by identity. Enumerals only compare
/// within their own type; anything else is the E0412 mismatch.
fn table_values_compatible(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(_), Value::Int(_))
        | (Value::Int(_), Value::Real(_))
        | (Value::Real(_), Value::Int(_))
        | (Value::Real(_), Value::Real(_))
        | (Value::Bool(_), Value::Bool(_))
        | (Value::Str(_), Value::Str(_))
        | (Value::Object(_), Value::Object(_)) => true,
        (
            Value::Enum {
                type_name: type_a, ..
            },
            Value::Enum {
                type_name: type_b, ..
            },
        ) => type_a == type_b,
        _ => false,
    }
}

/// The canonical type name a `set_of_values`-style type argument denotes,
/// for comparison with an enumerand value's type: the declared name, or
/// the inline enum's synthetic key for an inline enumeral list.
fn type_set_key(ty: &TypeExpr) -> Option<String> {
    match ty {
        TypeExpr::Named { name, .. } => Some(name.clone()),
        TypeExpr::InlineEnum { names, .. } => Some(inline_enum_key(names)),
        _ => None,
    }
}

/// Context lookup is only needed for an untyped contextual expression.
/// Typed expression bodies establish their own scopes and are barriers here.
fn expr_needs_context(expr: &Expr) -> bool {
    match expr {
        Expr::Evaluate { ty, .. } | Expr::New { ty, .. } => ty.is_none(),
        Expr::Unary { expr, .. }
        | Expr::Paren { expr, .. }
        | Expr::CastAs { expr, .. }
        | Expr::IsA { expr, .. } => expr_needs_context(expr),
        Expr::Binary { lhs, rhs, .. } => expr_needs_context(lhs) || expr_needs_context(rhs),
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => {
            expr_needs_context(cond)
                || expr_needs_context(then_expr)
                || expr_needs_context(else_expr)
        }
        Expr::Index { base, index, .. } => expr_needs_context(base) || expr_needs_context(index),
        Expr::BitSlice {
            base, high, low, ..
        } => expr_needs_context(base) || expr_needs_context(high) || expr_needs_context(low),
        Expr::MemberAccess { object, .. } | Expr::QualifiedField { base: object, .. } => {
            expr_needs_context(object)
        }
        Expr::Call { callee, args, .. } => {
            expr_needs_context(callee) || args.iter().any(expr_needs_context)
        }
        Expr::InSet { element, set, .. } => {
            let set_has = match set {
                crate::ast::InSetExpr::Items(items) => items.iter().any(expr_needs_context),
                crate::ast::InSetExpr::Range(low, high) => {
                    expr_needs_context(low) || expr_needs_context(high)
                }
                crate::ast::InSetExpr::Expr(expr) => expr_needs_context(expr),
            };
            expr_needs_context(element) || set_has
        }
        Expr::InTable { tuple, rows, .. } => {
            tuple.iter().any(expr_needs_context)
                || rows.iter().any(|row| {
                    row.iter().any(|element| match element {
                        crate::ast::TableElem::Scalar(expr) => expr_needs_context(expr),
                        crate::ast::TableElem::Set(crate::ast::InSetExpr::Items(items)) => {
                            items.iter().any(expr_needs_context)
                        }
                        crate::ast::TableElem::Set(crate::ast::InSetExpr::Range(low, high)) => {
                            expr_needs_context(low) || expr_needs_context(high)
                        }
                        crate::ast::TableElem::Set(crate::ast::InSetExpr::Expr(expr)) => {
                            expr_needs_context(expr)
                        }
                        crate::ast::TableElem::TypeSet { .. } => false,
                    })
                })
        }
        Expr::ListConcat { items, .. } => items.iter().any(expr_needs_context),
        Expr::SetLiteral { items, .. } => match items {
            crate::ast::InSetExpr::Items(items) => items.iter().any(expr_needs_context),
            crate::ast::InSetExpr::Range(low, high) => {
                expr_needs_context(low) || expr_needs_context(high)
            }
            crate::ast::InSetExpr::Expr(expr) => expr_needs_context(expr),
        },
        _ => false,
    }
}

/// The ordering used by the list `min`/`max` family (27.4.15-27.4.19):
/// the operand rules of the relational operators (the `Lt`..`Ge` arms of
/// `apply_binary`). `None` when the pair is not comparable.
fn compare_values(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        (Value::Real(x), Value::Real(y)) => x.partial_cmp(y),
        (Value::Int(x), Value::Real(y)) => (*x as f64).partial_cmp(y),
        (Value::Real(x), Value::Int(y)) => x.partial_cmp(&(*y as f64)),
        (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
        _ => None,
    }
}

/// The equality used by `is_a_permutation()` (27.4.11): the operand rules
/// of `==` (the `Eq` arm of `apply_binary`), with struct items compared by
/// instance index — the prose's "compares the addresses of the struct
/// items". Pairs `==` does not accept compare unequal.
fn values_equal(a: &Value, b: &Value) -> bool {
    values_equal_bounded(a, b, 0)
}

/// The recursion cap of the value-level comparisons and formatting. Far
/// above any legal nesting (e declares no lists of lists), it exists so a
/// list that was illegally stored inside itself — the runtime performs no
/// element-type check on item stores — reports unequal or renders a
/// placeholder instead of overflowing the stack.
const MAX_VALUE_DEPTH: usize = 64;

fn values_equal_bounded(a: &Value, b: &Value, depth: usize) -> bool {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Real(x), Value::Real(y)) => x == y,
        (Value::Int(x), Value::Real(y)) | (Value::Real(y), Value::Int(x)) => *x as f64 == *y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (
            Value::Enum {
                type_name: type_x,
                name: name_x,
            },
            Value::Enum {
                type_name: type_y,
                name: name_y,
            },
        ) => type_x == type_y && name_x == name_y,
        (Value::Object(x), Value::Object(y)) => x == y,
        (Value::List(x), Value::List(y)) => lists_equal(x, y, depth),
        // Set equality (5.2.12): same canonical intervals — the sets
        // denote the same value collection regardless of how each was
        // built (a literal, a set algebra result, or a clause 29.13
        // rgf_get_range query).
        (Value::Set(x), Value::Set(y)) => x == y,
        _ => false,
    }
}

/// Item-wise list equality (the regular `==`, 4.11.4's contrast with
/// `list_ptr==`): same length, items equal pairwise.
fn lists_equal(a: &ListValue, b: &ListValue, depth: usize) -> bool {
    if depth > MAX_VALUE_DEPTH {
        return false;
    }
    let a_items = a.items.borrow();
    let b_items = b.items.borrow();
    a_items.len() == b_items.len()
        && a_items
            .iter()
            .zip(b_items.iter())
            .all(|(x, y)| values_equal_bounded(x, y, depth + 1))
}

/// The bit width of a scalar type declaration (`uint(bits: 3)` → 3);
/// unsized scalars count as one bit for packing — except the long bases,
/// whose default packing width is 64 bits (Table 17, clause 5.2.3.1).
fn field_width_bits(ty: &TypeExpr) -> Option<i128> {
    let TypeExpr::Scalar { base, width, .. } = ty else {
        return None;
    };
    let Some(width) = width else {
        return match base {
            ScalarBase::Longint | ScalarBase::Longuint => Some(64),
            _ => None,
        };
    };
    match width.as_ref() {
        Expr::IntLiteral { text, .. } => parse_int_literal(text),
        _ => None,
    }
}

/// Whether the value digits of a sized or unsized based literal include an
/// MVL letter (clause 4.2.5.4). The base character itself (`'h`, `'x`) is
/// not part of the value. In an ambiguous context those letters make the
/// literal MVL rather than a number; hex `x` is therefore not read as 15.
pub(crate) fn based_value_is_mvl(text: &str) -> bool {
    let Some(quote) = text.find('\'') else {
        return false;
    };
    text[quote + 1..].chars().skip(1).any(|c| {
        matches!(
            c,
            'x' | 'X' | 'z' | 'Z' | 'u' | 'U' | 'l' | 'L' | 'h' | 'H' | 'w' | 'W' | 'n' | 'N'
        )
    })
}

/// Parse an integer literal: decimal (optional `K`/`M` multiplier),
/// `0c"..."` character, `0x`/`0b`/`0o` prefixed, or a sized/unsized based
/// literal (`8'hFF`, `'hFF`). Underscores are ignored. The size prefix is
/// ignored (widths are not truncated yet). MVL literals return [`None`].
pub(crate) fn parse_int_literal(text: &str) -> Option<i128> {
    if text.len() >= 2
        && text.as_bytes()[0] == b'0'
        && text.as_bytes()[1].eq_ignore_ascii_case(&b'c')
    {
        return parse_character_literal(text);
    }
    if based_value_is_mvl(text) {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let cleaned: String = lower.chars().filter(|c| *c != '_').collect();
    for (prefix, radix) in [("0x", 16u32), ("0b", 2), ("0o", 8)] {
        if let Some(digits) = cleaned.strip_prefix(prefix) {
            return i128::from_str_radix(digits, radix).ok();
        }
    }
    if let Some(quote_pos) = cleaned.find('\'') {
        let mut rest = cleaned[quote_pos + 1..].chars();
        let base = rest.next()?;
        let digits: &str = rest.as_str();
        let radix = match base {
            'b' => 2u32,
            'o' => 8,
            'd' => 10,
            'x' | 'h' | 'f' => 16,
            _ => return None,
        };
        return i128::from_str_radix(digits, radix).ok();
    }
    let (body, factor) = decimal_multiplier(&cleaned);
    let value = body.parse::<i128>().ok()?;
    value.checked_mul(factor)
}

/// `K`/`k` is ×1024 and `M`/`m` is ×1024×1024, on a decimal integer only.
fn decimal_multiplier(text: &str) -> (&str, i128) {
    let Some(last) = text.chars().last() else {
        return (text, 1);
    };
    let factor = match last {
        'k' => 1024,
        'm' => 1024 * 1024,
        _ => return (text, 1),
    };
    let body = &text[..text.len() - last.len_utf8()];
    if body.is_empty() || !body.bytes().all(|byte| byte.is_ascii_digit()) {
        return (text, 1);
    }
    (body, factor)
}

/// `0c"..."` / `0C"..."` evaluates to the character's code point.
fn parse_character_literal(text: &str) -> Option<i128> {
    let rest = if let Some(rest) = text.strip_prefix("0c") {
        rest
    } else {
        text.strip_prefix("0C")?
    };
    let inner = rest.strip_prefix('"')?.strip_suffix('"')?;
    let mut chars = inner.chars();
    let value = match chars.next()? {
        '\\' => match chars.next()? {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '\\' => '\\',
            '"' => '"',
            '0' => '\0',
            _ => return None,
        },
        other => other,
    };
    if chars.next().is_some() {
        return None;
    }
    Some(u32::from(value) as i128)
}

/// Interpret the escape sequences the lexer preserved as raw text.
pub(crate) fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('0') => out.push('\0'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl<'a> Interp<'a> {
    /// One scheduler turn (13.2.2): execute the coroutine atomically
    /// from its resume point until it completes, suspends at a
    /// synchronization action, or errors.
    fn run_coroutine_turn(&mut self, co: &mut Coroutine) -> TurnOutcome {
        let (type_name, name, mut progress, main) = match &co.kind {
            CoroutineKind::Main { instance, progress } => (
                self.instances[*instance].type_name.clone(),
                "run".to_owned(),
                progress.clone(),
                true,
            ),
            CoroutineKind::Tcm {
                method_owner,
                method,
                progress,
            } => (
                method_owner.clone(),
                method.clone(),
                progress.clone(),
                false,
            ),
        };
        if resolve_method_blocks(self.types, &type_name, &name, co.span).is_err() {
            return if main {
                TurnOutcome::Complete
            } else {
                TurnOutcome::Error(self.error(
                    "E0401",
                    format!("method '{name}' not found for the started TCM"),
                    co.span,
                ))
            };
        }
        let program =
            crate::methods::Program::instance(self.types, self.method_layers, &type_name, &name);
        while let Some(step) = program.steps.get(progress.pc).copied() {
            if progress.control(step) {
                continue;
            }
            let crate::methods::Step::Body {
                method,
                kind,
                on_return,
            } = step
            else {
                progress.result =
                    self.method_result_default(program.prototype.return_type.as_ref());
                progress.pc += 1;
                continue;
            };
            if co.path.is_empty() {
                co.frame =
                    match self.method_execution_frame(method, &program, &progress, kind, co.span) {
                        Ok(frame) => frame,
                        Err(error) => return TurnOutcome::Error(error),
                    };
            }
            match self.run_body(&method.body, co) {
                Ok(Flow::Suspend) => {
                    match &mut co.kind {
                        CoroutineKind::Main {
                            progress: saved, ..
                        }
                        | CoroutineKind::Tcm {
                            progress: saved, ..
                        } => *saved = progress,
                    }
                    return self.take_suspension(co);
                }
                Ok(Flow::Stop) => {
                    self.stop_requested = true;
                    break;
                }
                Ok(flow) => {
                    Self::complete_method_body(
                        &mut progress,
                        method,
                        kind,
                        on_return,
                        &co.frame,
                        flow,
                    );
                    co.path.clear();
                    co.frame = Frame::default();
                }
                Err(error) => return TurnOutcome::Error(error),
            }
        }
        match &mut co.kind {
            CoroutineKind::Main {
                progress: saved, ..
            }
            | CoroutineKind::Tcm {
                progress: saved, ..
            } => *saved = progress,
        }
        TurnOutcome::Complete
    }

    /// Execute one body, resuming through the statement path when
    /// suspended.
    fn run_body(&mut self, body: &'a [Stmt], co: &mut Coroutine) -> Result<Flow, ExecError> {
        if co.path.is_empty() {
            self.exec_block(body, &mut co.frame, co.me)
        } else {
            self.exec_block_resumable(body, &mut co.frame, co.me, &co.path)
        }
    }

    /// Collect the suspension the turn raised.
    fn take_suspension(&mut self, co: &mut Coroutine) -> TurnOutcome {
        match self.pending_suspension.take() {
            Some(suspension) => {
                co.path = suspension.path;
                co.frame = suspension.frame;
                co.eligible_at_cycle = suspension.eligible_at_cycle;
                co.wake_event = suspension.wake_event;
                co.suspended_temporal = suspension.temporal;
                co.span = suspension.span;
                co.wait_start = suspension.wait_start;
                co.wake_sync = suspension.wake_sync;
                TurnOutcome::Suspended
            }
            None => TurnOutcome::Error(self.error(
                "E0402",
                "internal: suspension without state",
                origin_span(),
            )),
        }
    }
}

fn next_assignment(current: &mut [i128], ranges: &[(i64, i64)]) -> bool {
    for (value, (lower, upper)) in current.iter_mut().zip(ranges) {
        if *value < i128::from(*upper) {
            *value += 1;
            return true;
        }
        *value = i128::from(*lower);
    }
    false
}

#[cfg(test)]
mod port_remap_tests {
    use super::*;

    /// A test-only backend that records every path read.
    struct RecordingReads(Rc<RefCell<Vec<String>>>);

    impl crate::hdl::Simulator for RecordingReads {
        fn load(_: &str, _: &str) -> Result<Self, String> {
            Err("test-only backend".to_owned())
        }
        fn name(&self) -> &'static str {
            "recording-reads-test"
        }
        fn set(&mut self, _: &str, _: i64) -> Result<(), String> {
            Ok(())
        }
        fn get(&mut self, path: &str) -> Result<i128, String> {
            self.0.borrow_mut().push(path.to_owned());
            Ok(1)
        }
        fn run(&mut self, _: u64) -> Result<(), String> {
            Ok(())
        }
        fn finish_checked(&mut self) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn remap_hdl_path_replaces_the_keep_hdl_path_binding() {
        // LANG-14 (9.13): a port read after remap_hdl_path() in
        // connect_ports() goes to the remapped path, not the path of
        // the port's keep hdl_path() constraint.
        let parsed = crate::parser::parse(
            "extend sys {\n    \
             p: inout simple_port of bit is instance;\n    \
             keep p.hdl_path() == \"top.old\";\n    \
             connect_ports() is also { p.remap_hdl_path(\"top.new\"); };\n    \
             run() is also { out(p$, \"\\n\"); };\n};\n",
        );
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let elaborated = crate::elab::elaborate(&parsed.declarations);
        assert!(
            elaborated.diagnostics.is_empty(),
            "{:?}",
            elaborated.diagnostics
        );
        let reads = Rc::new(RefCell::new(Vec::new()));
        let result = run_inner(
            &elaborated,
            1,
            &crate::solve::Solver::Auto,
            Some(crate::hdl::SignalSource::Real(Box::new(RecordingReads(
                Rc::clone(&reads),
            )))),
        );
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert_eq!(result.output, "1\n");
        assert_eq!(*reads.borrow(), vec!["top.new".to_owned()]);
    }
}

#[cfg(test)]
mod simulator_cleanup_tests {
    use super::*;
    use std::cell::Cell;

    struct FailingFinish(Rc<Cell<bool>>);

    impl crate::hdl::Simulator for FailingFinish {
        fn load(_: &str, _: &str) -> Result<Self, String> {
            Err("test-only backend".to_owned())
        }
        fn name(&self) -> &'static str {
            "owned-finish-test"
        }
        fn set(&mut self, _: &str, _: i64) -> Result<(), String> {
            unreachable!()
        }
        fn get(&mut self, _: &str) -> Result<i128, String> {
            unreachable!()
        }
        fn run(&mut self, _: u64) -> Result<(), String> {
            unreachable!()
        }
        fn finish_checked(&mut self) -> Result<(), String> {
            Err("owned finish failure".to_owned())
        }
    }

    impl Drop for FailingFinish {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    #[test]
    fn checked_finish_error_reaches_the_cli_diagnostic_contract() {
        let source = include_str!("../tests/fixtures/hdl-session/finish-error.e");
        let parsed = crate::parser::parse(source);
        let elaborated = crate::elab::elaborate(&parsed.declarations);
        assert!(parsed.diagnostics.is_empty());
        assert!(elaborated.diagnostics.is_empty());
        assert!(crate::typing::check_types(&elaborated).is_empty());
        let dropped = Rc::new(Cell::new(false));
        let result = run_inner(
            &elaborated,
            1,
            &crate::solve::Solver::Auto,
            Some(crate::hdl::SignalSource::Real(Box::new(FailingFinish(
                Rc::clone(&dropped),
            )))),
        );
        assert_eq!(
            result.output,
            include_str!("../tests/fixtures/hdl-session/finish-error.out")
        );
        assert_eq!(
            result
                .diagnostics
                .iter()
                .map(|d| format!("{}\n", d.render()))
                .collect::<String>(),
            include_str!("../tests/fixtures/hdl-session/finish-error.run.expected")
        );
        assert!(dropped.get());
    }

    #[test]
    fn shadow_timelines_preserve_same_cycle_emissions() {
        let parsed =
            crate::parser::parse("extend sys { e: event; run() is also { emit e; emit e; } };");
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let elaborated = crate::elab::elaborate(&parsed.declarations);
        assert!(
            elaborated.diagnostics.is_empty(),
            "{:?}",
            elaborated.diagnostics
        );
        let result = run_inner(&elaborated, 1, &crate::solve::Solver::Auto, None);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let global = result
            .shadow_timelines
            .get(crate::timeline::TimelineId(0))
            .expect("global shadow timeline");
        assert_eq!(global.samples().len(), 2);
        assert_eq!(global.samples()[0].id.sequence, 0);
        assert_eq!(global.samples()[1].id.sequence, 1);
        let event_timeline = result
            .shadow_timelines
            .timelines()
            .find(|timeline| {
                matches!(
                    &timeline.kind,
                    crate::timeline::TimelineKind::InstanceEvent { .. }
                )
            })
            .expect("event timeline");
        assert_eq!(event_timeline.samples().len(), 2);
        assert_ne!(
            event_timeline.samples()[0].id,
            event_timeline.samples()[1].id
        );
    }
}

#[cfg(test)]
mod soft_policy_tests {
    use super::*;
    use crate::lexer::Position;

    fn keep(text: &str, is_soft: bool) -> KeepConstraint {
        let at = Position {
            byte: 0,
            line: 1,
            column: 1,
        };
        KeepConstraint {
            expr: Expr::IntLiteral {
                text: text.to_owned(),
                span: (at, at),
            },
            is_soft,
            is_bind: false,
            annotations: Vec::new(),
            span: (at, at),
        }
    }

    fn kept(selection: &SoftSelection, keeps: &[KeepConstraint]) -> String {
        keeps
            .iter()
            .filter(|keep| keep.is_soft && selection.admits(keep))
            .map(|keep| expr_text(&keep.expr))
            .collect::<Vec<_>>()
            .join(",")
    }

    #[test]
    fn soft_subsets_prefer_later_constraints_in_lexicographic_order() {
        let keeps = [
            keep("0", false),
            keep("1", true),
            keep("2", true),
            keep("3", true),
        ];
        let refs: Vec<_> = keeps.iter().collect();
        let order: Vec<_> = generation_constraint_passes(&refs)
            .map(|(selection, _)| {
                if selection.hard_only {
                    "hard".to_owned()
                } else {
                    kept(&selection, &keeps)
                }
            })
            .collect();
        assert_eq!(
            order,
            ["1,2,3", "2,3", "1,3", "3", "1,2", "2", "1", "", "hard"]
        );
    }

    #[test]
    fn soft_subsets_group_low_priority_constraints_beyond_the_bound() {
        let keeps: Vec<_> = (1..=8).map(|n| keep(&n.to_string(), true)).collect();
        let refs: Vec<_> = keeps.iter().collect();
        let subsets = soft_subsets(&refs);
        assert_eq!(subsets.len(), 1 << SOFT_RANK_GROUPS);
        assert_eq!(kept(&subsets[0], &keeps), "1,2,3,4,5,6,7,8");
        // The four latest constraints are ranked individually; the four
        // earliest are kept or dropped together.
        assert_eq!(kept(&subsets[1], &keeps), "5,6,7,8");
        assert_eq!(kept(&subsets[2], &keeps), "1,2,3,4,6,7,8");
        assert_eq!(kept(subsets.last().unwrap(), &keeps), "");
        assert_eq!(generation_constraint_passes(&refs).count(), 33);
    }

    #[test]
    fn hard_constraints_have_a_single_pass() {
        let keeps = [keep("1", false)];
        let refs: Vec<_> = keeps.iter().collect();
        assert_eq!(generation_constraint_passes(&refs).count(), 1);
    }
}
