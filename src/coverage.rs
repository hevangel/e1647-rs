//! Coverage schemas, sampling data and grades (clause 14).
//!
//! Builders compose base and extended groups, default/explicit buckets,
//! derived items and supported option expressions while retaining source
//! spans. Runtime configuration (29.9) controls collection independently
//! of schema construction; the interpreter starts with coverage disabled.
//!
//! `per_instance` partitions grades by item bucket. `per_unit_instance`
//! instead collects separate groups for containing unit objects. Hidden
//! groups/items retain their sampling storage for derived items, then are
//! removed from the reported view. Group/basic/derived `when` expressions
//! gate sampling in the owning struct context. Crosses require every
//! source in the current round; transitions retain the last sampled value.
//! Crosses and transitions can consume previously declared derived items.
//! Source graphs use stable observation references, with a 65536 expanded
//! scalar-component bound. E0224 rejects invalid source order/names/shape.
//! Derived hit goals follow item > group > runtime defaults; weights use
//! item > group > 1.
//! Presentation-only hiding leaves underlying sampling data intact.
//!
//! Basic-item ignore/illegal predicates exclude observations and wholly
//! excluded buckets from goals. Instance variants bind the containing unit.
//! Integral/Boolean masks use interval classification or bounded exact
//! evaluation. Derived scalar predicates bind participating basic values and
//! transition prev_<source> snapshots; tuple masks use conservative interval
//! proofs, iterative splitting and bounded concrete checks. Composite operands remain unsupported. Derived histories
//! retain bucket identities across mask changes.
//!
//! Multi-interval range parameters (COV-12). A `range()` bound list may
//! join values and intervals with commas, as in `range([0, 3..5], "", 1)`,
//! the same mixed set literal the general parser accepts (LANG-21). The
//! decision is to implement it rather than reject it: the lawful references
//! this project uses state no clause 14 rule limiting a range to one
//! interval, and a set literal denotes a union elsewhere in the language
//! (`in` membership, ignore predicates). The parts are
//! sorted and overlapping/adjacent parts merged. Without a width the bucket
//! covers the whole union: membership tests every part, `lo`/`hi` hold the
//! envelope, `intervals()` the parts, and an unnamed bucket's label is the
//! bracketed union (`[7, 9..10]`, `[RED, BLUE..BLACK]`) so cross and
//! transition labels stay unambiguous. With a width each part is
//! subdivided separately, so every resulting bucket is one interval. Hit
//! goals and at_least defaults apply per bucket as for one interval. An
//! ignore/illegal predicate excludes the bucket only when it excludes every
//! part, and derived (cross/transition) classification checks each part as
//! a region of the same bucket identity. Real items follow the same rule
//! (COV-13): parts are closed binary64 intervals, sorted and merged when
//! they overlap or touch (reals have no adjacency), the union bucket keeps
//! them in `real_parts` with `real_bounds` as the envelope, and
//! `interval_texts()` reports each part. Each part classifies as its own
//! ordinal region (`real_ordinal`), and a width subdivides each part.
//!
//! Structural option/scope errors report E0224 after composition. The
//! interpreter evaluates Boolean filters and per-unit visibility. The
//! conservative type pass checks supported Boolean option expressions in
//! their owner/source/unit scopes. Basic item radix options format numeric
//! bucket labels. Item `using also` overrides (14.6) fold into their
//! targets before constant resolution (`coverage/extensions.rs`). `never`
//! is not an option keyword and stays an unsupported-option E0224. Full
//! option type checking, predicates over composite-valued
//! sources, general real predicates and general
//! constant/type resolution for range parameters
//! and the wider runtime configuration API
//! remain unfinished. No conformance is claimed.

use crate::ast::{CoverGroupDecl, CoverItemDecl, CoverItemKind, Expr, ScalarBase, TypeExpr};
use crate::lexer::{Token, TokenKind};
use std::collections::{BTreeMap, BTreeSet};

mod constants;
mod extensions;
mod proof;
pub mod ucd;
pub(crate) use constants::resolve as resolve_constants;
pub(crate) use constants::scalar_type as constant_scalar_type;
pub(crate) use extensions::fold_using_also;
pub(crate) use proof::{ScalarDomain, prove_predicate};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ItemOptions {
    pub ignore: Option<Expr>,
    pub illegal: Option<Expr>,
    pub instance_ignore: Option<Expr>,
    pub instance_illegal: Option<Expr>,
    pub hidden: bool,
    pub when: Option<Expr>,
    pub instance_no_collect: Option<Expr>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct GroupOptions {
    pub hidden: bool,
    pub when: Option<Expr>,
    pub unit_scope: Option<String>,
    /// The `unit_scope` came from `covers.set_per_inst_for_struct()`
    /// rather than a declared `per_unit_instance` option.
    pub per_inst_configured: bool,
    pub instance_no_collect: Option<Expr>,
    radix: CoverageRadix,
    per_instance: bool,
}

/// One bucket of an item: an inclusive integer range with a hit goal
/// (1 unless a `range(...)` clause says otherwise) and the hits so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverBucket {
    /// No legal, non-ignored values remain in this bucket.
    pub excluded: bool,
    /// Preserve range-local precedence over item/group/global defaults.
    pub(crate) explicit_goal: bool,
    numeric_label: bool,
    real_bounds_bits: Option<(u64, u64, bool)>,
    pub label: String,
    /// Integral bounds, or the declaration-order indexes for an enumeral.
    /// Use `real_bounds` for a real bucket. For a multi-interval bucket
    /// these are the envelope of `intervals()`; membership uses the parts.
    pub lo: i128,
    pub hi: i128,
    pub goal: u64,
    pub hits: u64,
    /// Sorted, disjoint, nonadjacent parts of a multi-interval bucket
    /// (`range([0, 3..5])`); empty for a single interval.
    parts: Vec<(i128, i128)>,
    /// Sorted, disjoint, closed binary64 parts (bit patterns) of a
    /// multi-interval real bucket (COV-13); empty for a single interval.
    /// `real_bounds` then holds the envelope.
    real_parts: Vec<(u64, u64)>,
}

impl CoverBucket {
    /// The bucket's inclusive integral (or enumeral ordinal) intervals in
    /// ascending order. A real bucket reports its `lo`/`hi` placeholder.
    pub fn intervals(&self) -> Vec<(i128, i128)> {
        if self.parts.is_empty() {
            vec![(self.lo, self.hi)]
        } else {
            self.parts.clone()
        }
    }

    fn contains(&self, value: i128) -> bool {
        if self.parts.is_empty() {
            (self.lo..=self.hi).contains(&value)
        } else {
            self.parts
                .iter()
                .any(|(lo, hi)| (*lo..=*hi).contains(&value))
        }
    }

    /// Every interval as display text, `(lo, hi)` in ascending order. A
    /// real bucket reports its binary64 parts; only the last part of a
    /// single-interval real bucket may exclude its upper bound
    /// (`upper_inclusive`).
    pub fn interval_texts(&self) -> Vec<(String, String)> {
        if let Some((lo, hi)) = self.real_bounds() {
            if self.real_parts.is_empty() {
                vec![(lo.to_string(), hi.to_string())]
            } else {
                self.real_parts
                    .iter()
                    .map(|(lo, hi)| {
                        (
                            f64::from_bits(*lo).to_string(),
                            f64::from_bits(*hi).to_string(),
                        )
                    })
                    .collect()
            }
        } else {
            self.intervals()
                .into_iter()
                .map(|(lo, hi)| (lo.to_string(), hi.to_string()))
                .collect()
        }
    }

    /// Whether a real bucket holds `number` (callers check `real_bounds`).
    fn contains_real(&self, number: f64) -> bool {
        let Some((lo, hi)) = self.real_bounds() else {
            return false;
        };
        if self.real_parts.is_empty() {
            number >= lo && (number < hi || (number == hi && self.upper_inclusive()))
        } else {
            self.real_parts
                .iter()
                .any(|(lo, hi)| (f64::from_bits(*lo)..=f64::from_bits(*hi)).contains(&number))
        }
    }

    /// Interval set used for ignore/illegal classification. Real buckets
    /// use ordered binary64 ordinals (`real_ordinal`), one per part.
    pub(crate) fn effect_intervals(&self) -> Vec<(i128, i128)> {
        if self.real_bounds_bits.is_some() {
            if self.real_parts.is_empty() {
                vec![self.effect_bounds()]
            } else {
                self.real_parts
                    .iter()
                    .map(|(lo, hi)| {
                        real_effect_interval(f64::from_bits(*lo), f64::from_bits(*hi), true)
                    })
                    .collect()
            }
        } else {
            self.intervals()
        }
    }

    pub fn real_bounds(&self) -> Option<(f64, f64)> {
        self.real_bounds_bits
            .map(|(lo, hi, _)| (f64::from_bits(lo), f64::from_bits(hi)))
    }

    pub fn upper_inclusive(&self) -> bool {
        self.real_bounds_bits
            .is_none_or(|(_, _, inclusive)| inclusive)
    }

    pub fn bounds_text(&self) -> (String, String) {
        match self.real_bounds() {
            Some((lo, hi)) => (lo.to_string(), hi.to_string()),
            None => (self.lo.to_string(), self.hi.to_string()),
        }
    }

    pub(crate) fn effect_bounds(&self) -> (i128, i128) {
        if let Some((low, high)) = self.real_bounds() {
            real_effect_interval(low, high, self.upper_inclusive())
        } else {
            (self.lo, self.hi)
        }
    }
}

/// The ordinal interval of real values in `[low..high]` (or `[low..high)`),
/// counting both signed zeros as members of a bound written as zero.
fn real_effect_interval(low: f64, high: f64, inclusive: bool) -> (i128, i128) {
    let first = real_ordinal(if low == 0.0 { -0.0 } else { low });
    let high = if high == 0.0 {
        if inclusive { 0.0 } else { -0.0 }
    } else {
        high
    };
    (first, real_ordinal(high) - i128::from(!inclusive))
}

/// Ordered binary64 values, including both signed zeros so arithmetic
/// on concrete witnesses retains its original semantics.
pub(crate) fn real_ordinal(value: f64) -> i128 {
    let magnitude = i128::from(value.abs().to_bits());
    if value.is_sign_negative() {
        -magnitude - 1
    } else {
        magnitude
    }
}

pub(crate) fn real_from_ordinal(ordinal: i128) -> f64 {
    if ordinal < 0 {
        -f64::from_bits((ordinal.unsigned_abs() - 1) as u64)
    } else {
        f64::from_bits(ordinal as u64)
    }
}

/// One item's collected data. `buckets` empty means the item is
/// ungradeable (its values are counted but contribute no grade).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverItemData {
    pub(crate) options: ItemOptions,
    pub(crate) enum_domain: Option<CoverageEnum>,
    pub name: String,
    pub buckets: Vec<CoverBucket>,
    /// Samples whose value fell outside every bucket (or had no bucket
    /// set at all).
    pub ungradeable_hits: u64,
    pub samples: u64,
    /// Why the item has no buckets, when it does not.
    pub note: Option<&'static str>,
    /// 14.4.2: the `per_instance = TRUE` option — each bucket becomes
    /// its own graded instance.
    pub per_instance: bool,
    /// The `weight` option (Table 41 is an image in the local copy;
    /// the common reading — a grade multiplier — is applied).
    pub weight: u64,
}

impl CoverItemData {
    /// The item's grade (14.3): the fraction of buckets that reached
    /// their goal; `None` when the item is ungradeable.
    pub fn grade(&self) -> Option<f64> {
        let total = self.graded_bucket_count();
        if total == 0 {
            return None;
        }
        let covered = self
            .buckets
            .iter()
            .filter(|bucket| !bucket.excluded && bucket.goal > 0 && bucket.hits >= bucket.goal)
            .count();
        Some(covered as f64 / total as f64)
    }

    pub fn graded_bucket_count(&self) -> usize {
        self.buckets
            .iter()
            .filter(|bucket| !bucket.excluded && bucket.goal > 0)
            .count()
    }
}

/// One per-instance unit of a `per_instance` item (14.4.2): "an
/// instance is created for every valid bucket of the per_instance
/// item. Any instance that is not sampled is marked as a hole." The
/// instance name is the per_type item's name, `==`, and the bucket's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverInstanceData {
    pub name: String,
    pub hits: u64,
    pub goal: u64,
    /// The owning item's weight (the group grade is the weighted
    /// grades of the per_instance items).
    pub weight: u64,
}

impl CoverInstanceData {
    /// The instance's grade: covered (1.0) when the hits reach the
    /// goal, 0.0 otherwise; unsampled instances are holes.
    pub fn grade(&self) -> f64 {
        if self.hits >= self.goal { 1.0 } else { 0.0 }
    }

    pub fn is_hole(&self) -> bool {
        self.goal > 0 && self.hits == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum BucketIdentity {
    Basic(usize),
    Unbucketed,
    Outside,
    Derived(usize),
}

impl BucketIdentity {
    fn label(&self) -> String {
        match self {
            BucketIdentity::Basic(index) => format!("basic:{index}"),
            BucketIdentity::Unbucketed => "unbucketed".to_owned(),
            BucketIdentity::Outside => "outside".to_owned(),
            BucketIdentity::Derived(index) => format!("derived:{index}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ScalarSample {
    Int(i128),
    Bool(bool),
    Real(u64),
    Str(String),
    Enum(String, String),
}

impl ScalarSample {
    fn capture(value: &crate::interp::Value) -> Option<Self> {
        use crate::interp::Value;
        match value {
            Value::Int(value) => Some(Self::Int(*value)),
            Value::Bool(value) => Some(Self::Bool(*value)),
            Value::Real(value) => Some(Self::Real(value.to_bits())),
            Value::Str(value) => Some(Self::Str(value.clone())),
            Value::Enum { type_name, name } => Some(Self::Enum(type_name.clone(), name.clone())),
            _ => None,
        }
    }
    fn value(&self) -> crate::interp::Value {
        use crate::interp::Value;
        match self {
            Self::Int(value) => Value::Int(*value),
            Self::Bool(value) => Value::Bool(*value),
            Self::Real(value) => Value::Real(f64::from_bits(*value)),
            Self::Str(value) => Value::Str(value.clone()),
            Self::Enum(type_name, name) => Value::Enum {
                type_name: type_name.clone(),
                name: name.clone(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Observation {
    scalar: Option<ScalarSample>,
    label: String,
    numeric_label_bounds: Option<Vec<(i128, i128)>>,
    bucket: BucketIdentity,
}

struct SourceSummary {
    total: Option<u64>,
    basic: bool,
    valid: Vec<bool>,
}

impl SourceSummary {
    fn accepts(&self, bucket: &BucketIdentity) -> bool {
        match bucket {
            BucketIdentity::Basic(index) if self.basic => {
                self.valid.get(*index).copied().unwrap_or(false)
            }
            BucketIdentity::Unbucketed => self.basic && self.valid.is_empty(),
            BucketIdentity::Derived(index) if !self.basic => {
                self.valid.get(*index).copied().unwrap_or(false)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DerivedKey {
    labels: Vec<String>,
    buckets: Vec<BucketIdentity>,
    hits: u64,
}

/// A derived coverage item (14.4/14.5): a cross over the group's items
/// or a transition over one item's consecutive samples. Each sampling
/// event records one combination — the crossed items' bucket labels,
/// or the base item's previous→current labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverDerivedData {
    pub(crate) kind: CoverItemKind,
    pub(crate) options: ItemOptions,
    pub(crate) collect: bool,
    /// None preserves the source domain. Some retains these basic-bucket
    /// tuples; an empty set excludes the entire node, including composites.
    pub(crate) allowed: Option<BTreeSet<Vec<usize>>>,
    explicit_goal: bool,
    explicit_weight: bool,
    radix: Option<CoverageRadix>,
    /// Required observations per derived combination; zero is ungraded.
    pub goal: u64,
    /// Weight in the group's per-type grade.
    pub weight: u64,
    keys: Vec<DerivedKey>,
    /// The 14.4/14.5 default names: `cross_a__b` and
    /// `transition__base`.
    pub name: String,
    /// The crossed item names, or the single base item for a
    /// transition.
    pub sources: Vec<String>,
    pub samples: u64,
    /// Each observed combination (rendered, e.g. `low→high` or
    /// `(low, high)`) with its hits.
    pub combos: Vec<(String, u64)>,
    /// The total combination count when gradeable: the cross product
    /// of the sources' bucket counts (transitions: n², every ordered
    /// pair of the base's buckets — Table 44 is an image in the local
    /// copy, so this v1 reading follows the bucket model). `None` when
    /// any source is unbucketed.
    pub total_combos: Option<u64>,
}

impl CoverDerivedData {
    /// The derived item's grade: the fraction of combinations observed
    /// reaching the hit goal; `None` when ungradeable or the goal is zero.
    pub fn grade(&self) -> Option<f64> {
        let total = self.total_combos?;
        if total == 0 || self.goal == 0 {
            return None;
        }
        let covered = self
            .combos
            .iter()
            .filter(|(_, hits)| *hits >= self.goal)
            .count();
        Some(covered as f64 / total as f64)
    }

    /// Bucket identities parallel to the observed `combos` array.
    /// Basic buckets are `basic:<index>`, nested derived buckets are
    /// `derived:<index>`, and unbucketed/outside observations are named
    /// explicitly.
    pub fn bucket_identities(&self) -> Vec<Vec<String>> {
        self.keys
            .iter()
            .map(|key| key.buckets.iter().map(BucketIdentity::label).collect())
            .collect()
    }

    fn record(&mut self, labels: Vec<String>, buckets: Vec<BucketIdentity>) -> usize {
        let index = self
            .keys
            .iter()
            .position(|key| key.labels == labels && key.buckets == buckets);
        if let Some(index) = index {
            self.keys[index].hits += 1;
            index
        } else {
            self.keys.push(DerivedKey {
                labels,
                buckets,
                hits: 1,
            });
            self.keys.len() - 1
        }
    }
}

/// One coverage group's collected data (a type's base group merged with
/// its `is also` extensions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverGroupData {
    pub(crate) options: GroupOptions,
    /// The containing unit's path for per-unit-instance collection.
    /// None identifies the type-level schema/collection.
    pub unit_instance: Option<String>,
    pub(crate) unit_owner: Option<usize>,
    pub name: String,
    /// The sampling event as a dotted path, when it resolves to one.
    pub event_path: Option<String>,
    pub items: Vec<CoverItemData>,
    /// Derived items (crosses and transitions, 14.4/14.5).
    pub derived: Vec<CoverDerivedData>,
    pub samples: u64,
    /// Each item's containing-bucket label (or raw value) at the last
    /// sampling event — the transition source (14.5's previous-value).
    last_values: BTreeMap<String, Observation>,
    prior_values: BTreeMap<String, Observation>,
    round_items: BTreeSet<String>,
}

impl CoverGroupData {
    /// Start a sampling round before recording item values and crosses.
    /// Sources omitted in this round cannot contribute stale cross values.
    pub fn begin_sample(&mut self) {
        self.samples += 1;
        self.round_items.clear();
    }

    pub(crate) fn is_reported(&self) -> bool {
        !self.options.hidden && (self.options.unit_scope.is_none() || self.unit_owner.is_some())
    }

    /// Unsampled allowed combinations for one derived item, using the
    /// group's basic-item domains. Returns `None` when a source is not a
    /// finite basic-item domain or the combination space exceeds the
    /// browser serialization bound.
    pub fn derived_unsampled_bucket_identities(
        &self,
        derived_index: usize,
    ) -> Option<Vec<Vec<String>>> {
        let derived = self.derived.get(derived_index)?;
        let mut domains: Vec<Vec<usize>> = Vec::new();
        for source in &derived.sources {
            let item = self.items.iter().find(|item| item.name == *source)?;
            if item.buckets.is_empty() {
                return None;
            }
            domains.push((0..item.buckets.len()).collect());
        }
        if derived.kind == CoverItemKind::Transition {
            if domains.len() != 1 {
                return None;
            }
            domains.push(domains[0].clone());
        }
        let mut total = 1usize;
        for domain in &domains {
            total = total.checked_mul(domain.len())?;
            if total > 65_536 {
                return None;
            }
        }
        let mut observed = BTreeSet::new();
        for key in &derived.keys {
            let mut indices = Vec::with_capacity(key.buckets.len());
            for bucket in &key.buckets {
                let BucketIdentity::Basic(index) = bucket else {
                    return None;
                };
                indices.push(*index);
            }
            observed.insert(indices);
        }
        let mut unsampled = Vec::new();
        for combination in cartesian_indices(&domains) {
            if let Some(allowed) = &derived.allowed
                && !allowed.contains(&combination)
            {
                continue;
            }
            if observed.contains(&combination) {
                continue;
            }
            unsampled.push(
                combination
                    .into_iter()
                    .map(|index| format!("basic:{index}"))
                    .collect(),
            );
        }
        Some(unsampled)
    }
    /// The group's grade (14.3/14.4.2). With no `per_instance` items:
    /// the weighted average of the gradeable items' (basic and derived)
    /// grades. With `per_instance` items: "the grade of the cover
    /// group is the weighted grades of all the per_instance items" —
    /// one weighted unit per instance (per valid bucket), plus the
    /// per_type data as one bucket (14.4.2's "sum of all valid buckets
    /// for all the per_instance items +1 (the per_type bucket)"), whose
    /// grade is the weighted average of the per_type items' grades. `None` when
    /// nothing is gradeable.
    pub fn grade(&self) -> Option<f64> {
        // The same weighted per-type aggregate participates whether or
        // not this group also contains per-instance basic items.
        let mut per_type_sum = 0.0;
        let mut per_type_weight = 0.0;
        for item in self
            .items
            .iter()
            .filter(|item| !item.options.hidden && !item.per_instance)
        {
            if let Some(grade) = item.grade() {
                per_type_sum += grade * item.weight as f64;
                per_type_weight += item.weight as f64;
            }
        }
        for item in self.derived.iter().filter(|item| !item.options.hidden) {
            if let Some(grade) = item.grade() {
                per_type_sum += grade * item.weight as f64;
                per_type_weight += item.weight as f64;
            }
        }
        let per_type_grade = (per_type_weight > 0.0).then_some(per_type_sum / per_type_weight);
        let mut weighted_sum = 0.0;
        let mut weight_total = 0.0;
        let mut has_instances = false;
        for item in self
            .items
            .iter()
            .filter(|item| !item.options.hidden && item.per_instance)
        {
            for bucket in item
                .buckets
                .iter()
                .filter(|bucket| !bucket.excluded && bucket.goal > 0)
            {
                has_instances = true;
                let grade = if bucket.hits >= bucket.goal { 1.0 } else { 0.0 };
                weighted_sum += grade * item.weight as f64;
                weight_total += item.weight as f64;
            }
        }
        if !has_instances {
            return per_type_grade;
        }
        if let Some(grade) = per_type_grade {
            weighted_sum += grade;
            weight_total += 1.0;
        }
        (weight_total > 0.0).then_some(weighted_sum / weight_total)
    }

    /// The per-instance units (14.4.2) of the group's `per_instance`
    /// items, in item-then-bucket order.
    pub fn instances(&self) -> Vec<CoverInstanceData> {
        let mut instances = Vec::new();
        for item in &self.items {
            if item.options.hidden || !item.per_instance {
                continue;
            }
            for bucket in item.buckets.iter().filter(|bucket| !bucket.excluded) {
                instances.push(CoverInstanceData {
                    name: format!("{}=={}", item.name, bucket.label),
                    hits: bucket.hits,
                    goal: bucket.goal,
                    weight: item.weight,
                });
            }
        }
        instances
    }

    /// Record a basic item and its dependent transitions. Call
    /// `begin_sample` before the round and `record_crosses` afterwards.
    /// Library callers manage expression filters; the interpreter evaluates
    /// them in owner frames at each produced source observation.
    pub fn sample(&mut self, item_name: &str, value: &crate::interp::Value) {
        self.sample_basic(item_name, value);
        self.record_transitions_from(item_name);
        self.refresh_derived();
    }

    pub(crate) fn sample_basic(&mut self, item_name: &str, value: &crate::interp::Value) {
        let Some(item) = self.items.iter().find(|item| item.name == item_name) else {
            return;
        };
        let as_int = match &item.enum_domain {
            Some(domain) => domain.ordinal(value),
            None => value_to_int(value),
        };
        let index = item.buckets.iter().position(|bucket| {
            if bucket.real_bounds().is_some() {
                let number = match value {
                    crate::interp::Value::Real(number) => *number,
                    crate::interp::Value::Int(number) => *number as f64,
                    _ => return false,
                };
                bucket.contains_real(number)
            } else {
                as_int.is_some_and(|value| bucket.contains(value))
            }
        });
        let bucket = if item.buckets.is_empty() {
            BucketIdentity::Unbucketed
        } else {
            index.map_or(BucketIdentity::Outside, BucketIdentity::Basic)
        };
        let label = index
            .map(|index| item.buckets[index].label.clone())
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| render_value(value));
        let numeric_label_bounds = match index.map(|index| &item.buckets[index]) {
            Some(bucket) if bucket.numeric_label => Some(bucket.intervals()),
            None if matches!(value, crate::interp::Value::Int(_)) => {
                as_int.map(|value| vec![(value, value)])
            }
            _ => None,
        };
        self.remember(
            item_name,
            Observation {
                scalar: ScalarSample::capture(value),
                label,
                numeric_label_bounds,
                bucket,
            },
        );
        let item = self
            .items
            .iter_mut()
            .find(|item| item.name == item_name)
            .expect("sampled item exists");
        item.samples += 1;
        if let Some(index) = index {
            item.buckets[index].hits += 1;
        } else {
            item.ungradeable_hits += 1;
        }
    }

    fn remember(&mut self, name: &str, observation: Observation) {
        if let Some(previous) = self.last_values.insert(name.to_owned(), observation) {
            self.prior_values.insert(name.to_owned(), previous);
        } else {
            self.prior_values.remove(name);
        }
        self.round_items.insert(name.to_owned());
    }

    pub(crate) fn transitions_from(&self, source: &str) -> Vec<usize> {
        self.derived
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.kind == CoverItemKind::Transition
                    && item.sources.first().is_some_and(|name| name == source)
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn record_transitions_from(&mut self, source: &str) {
        let mut pending: BTreeSet<_> = self.transitions_from(source).into_iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(index) = pending.pop_first() {
            if !seen.insert(index) {
                continue;
            }
            if let Some(name) = self.record_transition(index) {
                pending.extend(self.transitions_from(&name));
            }
        }
    }

    /// Scalar inputs to a ready derived observation. Composite inputs are
    /// omitted; validation admits only constant predicates over those nodes.
    pub(crate) fn derived_bindings(
        &self,
        index: usize,
    ) -> Option<Vec<(String, crate::interp::Value)>> {
        let item = self.derived.get(index)?;
        if self.round_items.contains(&item.name)
            || !item
                .sources
                .iter()
                .all(|source| self.round_items.contains(source))
        {
            return None;
        }
        let mut bindings = Vec::new();
        for source in &item.sources {
            let current = self.last_values.get(source)?;
            if let Some(value) = &current.scalar {
                bindings.push((source.clone(), value.value()));
            }
            if item.kind == CoverItemKind::Transition {
                let previous = self.prior_values.get(source)?;
                if let Some(value) = &previous.scalar {
                    bindings.push((format!("prev_{source}"), value.value()));
                }
            }
        }
        Some(bindings)
    }

    pub(crate) fn record_transition(&mut self, index: usize) -> Option<String> {
        let item = self.derived.get(index)?;
        if item.kind != CoverItemKind::Transition
            || !item.collect
            || self.round_items.contains(&item.name)
        {
            return None;
        }
        let source = item.sources.first()?;
        if !self.round_items.contains(source) {
            return None;
        }
        let previous = self.prior_values.get(source)?.clone();
        let current = self.last_values.get(source)?.clone();
        Some(self.record_derived(index, vec![previous, current]))
    }

    pub(crate) fn record_cross(&mut self, index: usize) -> Option<String> {
        let item = self.derived.get(index)?;
        if item.kind != CoverItemKind::Cross
            || !item.collect
            || self.round_items.contains(&item.name)
            || !item
                .sources
                .iter()
                .all(|source| self.round_items.contains(source))
        {
            return None;
        }
        let observations: Option<Vec<_>> = item
            .sources
            .iter()
            .map(|source| self.last_values.get(source).cloned())
            .collect();
        Some(self.record_derived(index, observations?))
    }

    fn record_derived(&mut self, index: usize, observations: Vec<Observation>) -> String {
        let item = &mut self.derived[index];
        let labels: Vec<_> = observations
            .iter()
            .map(|value| match (item.radix, &value.numeric_label_bounds) {
                (Some(radix), Some(parts)) => radix.format_intervals(parts),
                _ => value.label.clone(),
            })
            .collect();
        let buckets = observations.into_iter().map(|value| value.bucket).collect();
        let rendered = render_combination(item.kind, &labels);
        let label = if item.kind == CoverItemKind::Transition {
            format!("({rendered})")
        } else {
            rendered
        };
        let bucket = BucketIdentity::Derived(item.record(labels, buckets));
        let name = item.name.clone();
        self.remember(
            &name,
            Observation {
                scalar: None,
                label,
                numeric_label_bounds: None,
                bucket,
            },
        );
        name
    }

    /// Recompute nested validity and possible-combination counts in declaration
    /// order. Stable key indices retain history across changing unit masks.
    pub(crate) fn refresh_derived(&mut self) {
        let mut summaries: BTreeMap<String, SourceSummary> = self
            .items
            .iter()
            .map(|item| {
                let valid: Vec<_> = item.buckets.iter().map(|bucket| !bucket.excluded).collect();
                let total = (!valid.is_empty())
                    .then(|| valid.iter().filter(|valid| **valid).count() as u64);
                (
                    item.name.clone(),
                    SourceSummary {
                        total,
                        basic: true,
                        valid,
                    },
                )
            })
            .collect();
        for item in &mut self.derived {
            let sources: Option<Vec<_>> = item
                .sources
                .iter()
                .map(|name| summaries.get(name))
                .collect();
            item.total_combos = sources.as_ref().and_then(|sources| {
                if item.kind == CoverItemKind::Transition {
                    let count = sources.first()?.total?;
                    count.checked_mul(count)
                } else if sources.iter().any(|source| source.total == Some(0)) {
                    Some(0)
                } else {
                    sources
                        .iter()
                        .try_fold(1u64, |total, source| total.checked_mul(source.total?))
                }
            });
            if let Some(allowed) = &item.allowed {
                item.total_combos = Some(allowed.len() as u64);
            }
            let mut valid = Vec::new();
            item.samples = 0;
            item.combos.clear();
            for key in &item.keys {
                let retained = item.allowed.as_ref().is_none_or(|allowed| {
                    let coordinates: Option<Vec<_>> = key
                        .buckets
                        .iter()
                        .map(|bucket| match bucket {
                            BucketIdentity::Basic(index) => Some(*index),
                            _ => None,
                        })
                        .collect();
                    coordinates.is_some_and(|coordinates| allowed.contains(&coordinates))
                });
                let allowed = retained
                    && sources.as_ref().is_some_and(|sources| {
                        key.buckets.iter().enumerate().all(|(position, bucket)| {
                            let source = if item.kind == CoverItemKind::Transition {
                                sources.first()
                            } else {
                                sources.get(position)
                            };
                            source.is_some_and(|source| source.accepts(bucket))
                        })
                    });
                valid.push(allowed);
                if allowed {
                    item.samples += key.hits;
                    item.combos
                        .push((render_combination(item.kind, &key.labels), key.hits));
                }
            }
            summaries.insert(
                item.name.clone(),
                SourceSummary {
                    total: item.total_combos,
                    basic: false,
                    valid,
                },
            );
        }
    }

    /// Complete the round's crosses in declaration order, including descendants
    /// of newly produced crosses and transitions. Sources must be fresh.
    pub fn record_crosses(&mut self) {
        for index in 0..self.derived.len() {
            if let Some(name) = self.record_cross(index) {
                self.record_transitions_from(&name);
            }
        }
        self.refresh_derived();
    }
}

fn value_to_int(value: &crate::interp::Value) -> Option<i128> {
    match value {
        crate::interp::Value::Int(value) => Some(*value),
        crate::interp::Value::Bool(true) => Some(1),
        crate::interp::Value::Bool(false) => Some(0),
        _ => None,
    }
}

fn render_value(value: &crate::interp::Value) -> String {
    match value {
        crate::interp::Value::Int(value) => format!("{value}"),
        crate::interp::Value::Bool(value) => format!("{value}"),
        crate::interp::Value::Enum { name, .. } => name.clone(),
        crate::interp::Value::Str(value) => format!("{value:?}"),
        crate::interp::Value::Real(value) => value.to_string(),
        _ => "?".to_owned(),
    }
}

/// One type's coverage groups (the type's own groups after merging its
/// `is also`/`empty` extensions).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypeCoverage {
    pub type_name: String,
    pub groups: Vec<CoverGroupData>,
    /// Cross-instance aggregates requested by
    /// `covers.set_cross_instance_collection()`. Filled only in the
    /// report view a run returns; see `docs/RUNTIME_CONFIG.md`.
    pub cross_instance: Vec<CrossInstanceData>,
}

/// One cross-instance aggregate: a basic item of a per-unit-instance
/// group, summed over the unit instances whose report label matches a
/// pattern. A report view only; it does not enter any grade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossInstanceData {
    pub group: String,
    /// The item schema with hits, samples and ungradeable hits summed
    /// over the matching instances. A bucket stays only when at least
    /// one matching instance keeps it (or no instance matched).
    pub item: CoverItemData,
    /// The pattern as given to the call.
    pub pattern: String,
    /// The report labels of the instances that contributed, in group
    /// order.
    pub instances: Vec<String>,
}

/// The coverage hierarchy configuration (LANG-16): the state recorded by
/// `covers.set_per_inst_for_struct()`, `covers.set_unicov_hier()` and
/// `covers.set_cross_instance_collection()`. The semantics are this
/// implementation's choices, documented in `docs/RUNTIME_CONFIG.md`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoverageHierarchy {
    /// Type name -> unit type name whose instances split the type's
    /// cover groups that declare no `per_unit_instance`.
    pub per_inst_for_struct: BTreeMap<String, String>,
    /// Unit instance e path (at the call) -> the hierarchy path that
    /// labels the unit's per-unit-instance coverage in reports.
    pub unicov_hier: BTreeMap<String, String>,
    /// Enabled cross-instance aggregates as (`"type.group.item"`,
    /// pattern) pairs, in the order they were first enabled.
    pub cross_instance: Vec<(String, String)>,
}

fn cartesian_indices(domains: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut combinations = vec![Vec::new()];
    for domain in domains {
        let mut next = Vec::new();
        for prefix in &combinations {
            for value in domain {
                let mut combination = prefix.clone();
                combination.push(*value);
                next.push(combination);
            }
        }
        combinations = next;
    }
    combinations
}

impl TypeCoverage {
    /// The groups of the type that sample on the emitted event path.
    pub fn groups_sampling(&self, event_path: &str) -> Vec<&CoverGroupData> {
        self.groups
            .iter()
            .filter(|group| group.event_path.as_deref() == Some(event_path))
            .collect()
    }

    /// Read collected hit counts without changing the coverage mode.
    ///
    /// This is the report-side counterpart of `count_only`: collection may
    /// be paused or disabled, but callers can still consume the counts that
    /// were recorded. Basic buckets and derived combination labels are
    /// returned in collection order. Hidden groups/items are included; use
    /// the ordinary report view when visibility filtering is required.
    pub fn counts(&self) -> Vec<CoverageCount> {
        let mut counts = Vec::new();
        for group in &self.groups {
            for item in &group.items {
                for bucket in &item.buckets {
                    counts.push(CoverageCount {
                        group: group.name.clone(),
                        item: item.name.clone(),
                        bucket: Some(bucket.label.clone()),
                        hits: bucket.hits,
                    });
                }
            }
            for derived in &group.derived {
                for (label, hits) in &derived.combos {
                    counts.push(CoverageCount {
                        group: group.name.clone(),
                        item: derived.name.clone(),
                        bucket: Some(label.clone()),
                        hits: *hits,
                    });
                }
            }
        }
        counts
    }
}

/// One collected count read through [`TypeCoverage::counts`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageCount {
    pub group: String,
    pub item: String,
    pub bucket: Option<String>,
    pub hits: u64,
}

/// Coverage schema options: enablement (14.2) and default integer
/// bucket count (14.3). The interpreter exposes the corresponding
/// runtime options through `set_config(cover, ...)` (29.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageConfig {
    /// With this option disabled, the builder produces no groups.
    /// The builder default constructs an enabled schema;
    /// runtime execution separately starts with collection disabled
    /// until `set_config(cover, mode, normal)` enables it.
    pub mode: bool,
    /// Default integer bucket count when no ranges are specified
    /// (14.3); 0 leaves the item without default buckets
    /// (ungradeable).
    pub max_int_buckets: u64,
    /// Default hit goal, overridden by group, item and range settings.
    pub at_least: u64,
    /// Report illegal observations immediately instead of at check time.
    pub check_illegal_immediately: bool,
}

impl Default for CoverageConfig {
    fn default() -> Self {
        Self {
            mode: true,
            max_int_buckets: 16,
            at_least: 1,
            check_illegal_immediately: false,
        }
    }
}

/// Build the coverage data model from the elaborated types' recorded
/// cover groups: one [`TypeCoverage`] per type that declares (or
/// extends) groups, extensions merged into their base by name (14.6),
/// in any declaration order. Uses the default [`CoverageConfig`].
pub fn build(elaborated: &crate::elab::Elaborated) -> Vec<TypeCoverage> {
    build_with_config(elaborated, &CoverageConfig::default())
}

/// [`build`] with explicit 14.9 coverage configuration options.
pub fn build_with_config(
    elaborated: &crate::elab::Elaborated,
    config: &CoverageConfig,
) -> Vec<TypeCoverage> {
    build_types(&elaborated.types, &elaborated.names, config)
}

pub(crate) fn build_types(
    types: &[crate::elab::ElaboratedType],
    names: &crate::resolve::ResolveModel,
    config: &CoverageConfig,
) -> Vec<TypeCoverage> {
    // 14.2's NOTE (see [`CoverageConfig::mode`]).
    if !config.mode {
        return Vec::new();
    }
    let mut result: Vec<TypeCoverage> = Vec::new();
    for ty in types {
        if ty.covers.is_empty() {
            continue;
        }
        let mut groups: Vec<CoverGroupData> = Vec::new();
        // Pass 1: base groups and empty placeholders, in source order.
        for decl in &ty.covers {
            if decl.is_also {
                continue;
            }
            let options = group_options(ty, &decl.name).unwrap_or_default();
            let items: Vec<CoverItemData> = decl
                .items
                .iter()
                .filter_map(|item| build_item(item, config, &options, ty, types, names))
                .collect();
            let derived = build_derived(decl, config);
            groups.push(CoverGroupData {
                options,
                unit_instance: None,
                unit_owner: None,
                name: decl.name.clone(),
                event_path: group_event_path(decl),
                items,
                derived,
                samples: 0,
                last_values: BTreeMap::new(),
                prior_values: BTreeMap::new(),
                round_items: BTreeSet::new(),
            });
        }
        // Pass 2: merge every extension's items into its base by name
        // (an `is also` declared before its base still finds it here).
        for decl in &ty.covers {
            if !decl.is_also && !decl.empty {
                continue;
            }
            if let Some(base) = groups
                .iter_mut()
                .find(|group| group.name == decl.name && group.event_path == group_event_path(decl))
            {
                let options = &base.options;
                base.items.extend(
                    decl.items
                        .iter()
                        .filter_map(|item| build_item(item, config, options, ty, types, names)),
                );
                base.derived.extend(build_derived(decl, config));
            }
        }
        // Group defaults (14.9.3/14.9.4) apply where an item has no
        // override; explicit range goals retain the highest precedence.
        // Later group declarations replace earlier group defaults.
        for group in groups.iter_mut() {
            let matching: Vec<&CoverGroupDecl> = ty
                .covers
                .iter()
                .filter(|decl| {
                    decl.name == group.name && group.event_path == group_event_path(decl)
                })
                .collect();
            let mut group_at_least: Option<u64> = None;
            let mut group_weight: Option<u64> = None;
            for decl in &matching {
                for entry in &decl.options {
                    if let Ok(Some(value)) = coverage_goal(entry) {
                        group_at_least = Some(value);
                    }
                    if let Ok(Some(value)) = coverage_weight(entry) {
                        group_weight = Some(value);
                    }
                }
            }
            if group_at_least.is_none() && group_weight.is_none() {
                continue;
            }
            for item in &mut group.derived {
                if !item.explicit_goal
                    && let Some(goal) = group_at_least
                {
                    item.goal = goal;
                }
                if !item.explicit_weight
                    && let Some(weight) = group_weight
                {
                    item.weight = weight;
                }
            }
            for decl in &matching {
                for entry in &decl.items {
                    if entry.kind != CoverItemKind::Item {
                        continue;
                    }
                    let Some(name) = entry.names.first().map(|(name, _)| name.clone()) else {
                        continue;
                    };
                    let Some(item) = group.items.iter_mut().find(|item| item.name == name) else {
                        continue;
                    };
                    if let Some(goal) = group_at_least
                        && coverage_goal(&entry.using).ok().flatten().is_none()
                    {
                        for bucket in item
                            .buckets
                            .iter_mut()
                            .filter(|bucket| !bucket.explicit_goal)
                        {
                            bucket.goal = goal;
                        }
                    }
                    if let Some(weight) = group_weight
                        && coverage_weight(&entry.using).ok().flatten().is_none()
                    {
                        item.weight = weight;
                    }
                }
            }
        }
        // Extensions can add a source after a derived declaration was
        // first built. Recompute totals against the final group schema.
        for group in &mut groups {
            group.refresh_derived();
        }
        result.push(TypeCoverage {
            type_name: ty.name.clone(),
            groups,
            cross_instance: Vec::new(),
        });
    }
    result
}

/// Synthesize a group's derived items (14.4/14.5) from its recorded
/// cross/transition entries; final graph totals are computed after merging.
fn derived_name(entry: &CoverItemDecl) -> String {
    derived_name_option(&entry.using)
        .ok()
        .flatten()
        .unwrap_or_else(|| match entry.kind {
            CoverItemKind::Transition => format!(
                "transition__{}",
                entry.names.first().map_or("", |(name, _)| name)
            ),
            _ => format!(
                "cross_{}",
                entry
                    .names
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .collect::<Vec<_>>()
                    .join("__")
            ),
        })
}

fn build_derived(decl: &CoverGroupDecl, config: &CoverageConfig) -> Vec<CoverDerivedData> {
    decl.items
        .iter()
        .filter(|entry| entry.kind != CoverItemKind::Item)
        .map(|entry| CoverDerivedData {
            kind: entry.kind,
            options: item_options(entry).unwrap_or_default(),
            collect: true,
            allowed: None,
            explicit_goal: coverage_goal(&entry.using).ok().flatten().is_some(),
            explicit_weight: coverage_weight(&entry.using).ok().flatten().is_some(),
            radix: coverage_radix(&entry.using).ok().flatten(),
            goal: coverage_goal(&entry.using)
                .ok()
                .flatten()
                .unwrap_or(config.at_least),
            weight: coverage_weight(&entry.using).ok().flatten().unwrap_or(1),
            keys: Vec::new(),
            name: derived_name(entry),
            sources: entry.names.iter().map(|(name, _)| name.clone()).collect(),
            samples: 0,
            combos: Vec::new(),
            total_combos: None,
        })
        .collect()
}

fn render_combination(kind: CoverItemKind, labels: &[String]) -> String {
    if kind == CoverItemKind::Transition {
        format!("{}→{}", labels[0], labels[1])
    } else {
        format!("({})", labels.join(", "))
    }
}

/// The group's sampling event as a dotted path (`cover_trans`,
/// `sys.done`), when the recorded expression is a plain path.
fn group_event_path(decl: &CoverGroupDecl) -> Option<String> {
    fn dotted(expr: &Expr, out: &mut Vec<String>) -> bool {
        match expr {
            Expr::Ident { name, .. } => {
                out.push(name.clone());
                true
            }
            Expr::MemberAccess { object, name, .. } => match dotted(object, out) {
                true => {
                    out.push(name.clone());
                    true
                }
                false => false,
            },
            _ => false,
        }
    }
    let mut segments = Vec::new();
    if dotted(&decl.event, &mut segments) {
        Some(segments.join("."))
    } else {
        None
    }
}

/// Build one item's data: explicit `ranges` buckets when the recorded
/// `using` tokens carry them, the 14.3 defaults otherwise.
fn build_item(
    item: &CoverItemDecl,
    config: &CoverageConfig,
    group_options: &GroupOptions,
    owner: &crate::elab::ElaboratedType,
    types: &[crate::elab::ElaboratedType],
    names: &crate::resolve::ResolveModel,
) -> Option<CoverItemData> {
    if item.kind != CoverItemKind::Item {
        // Cross/transition schemas are built separately below.
        return None;
    }
    let name = item
        .names
        .first()
        .map(|(name, _)| name.clone())
        .unwrap_or_default();
    // Item defaults apply after range construction (14.3). Per-instance
    // grading and weights use the existing collection model (14.3.2).
    let at_least = coverage_goal(&item.using)
        .ok()
        .flatten()
        .unwrap_or(config.at_least);
    let per_instance = coverage_per_instance(&item.using)
        .ok()
        .flatten()
        .unwrap_or(group_options.per_instance);
    let weight = coverage_weight(&item.using).ok().flatten().unwrap_or(1);
    let radix = coverage_radix(&item.using)
        .ok()
        .flatten()
        .unwrap_or(group_options.radix);
    let enum_domain = coverage_enum(item, owner, types, names);
    let scalar_type = coverage_scalar_item_type(item, owner, types, names);
    let real = matches!(
        &scalar_type,
        Some(TypeExpr::Scalar {
            base: ScalarBase::Real,
            ..
        })
    );
    let ranges = match parse_ranges(&item.using, radix, enum_domain.as_ref(), real) {
        Ok(ranges) => ranges,
        Err(_) => {
            return Some(CoverItemData {
                options: item_options(item).unwrap_or_default(),
                enum_domain,
                name,
                buckets: Vec::new(),
                ungradeable_hits: 0,
                samples: 0,
                note: Some("invalid or unsupported coverage ranges"),
                per_instance,
                weight,
            });
        }
    };
    let (mut buckets, note) = if ranges.is_empty() {
        // 14.3 defaults: integers grade over the first `max_int_buckets`
        // values (16 unless the 14.9 configuration option says
        // otherwise) — a sized item's possible-value count caps the
        // bucket count at 2^width (a `uint(bits: 2)` has four possible
        // values, so four buckets); booleans over their two values;
        // anything else has no default bucket set and is ungradeable.
        match &scalar_type {
            Some(ty) if type_is_bool(ty) => (bool_buckets(), None),
            Some(ty) if type_is_int(ty) => {
                let buckets = match declared_int_width(ty) {
                    Some(bits) => {
                        let possible = 1u128 << bits.min(100) as u32;
                        let count = possible.min(config.max_int_buckets as u128) as u64;
                        default_int_buckets(count, radix)
                    }
                    None => default_int_buckets(config.max_int_buckets, radix),
                };
                let note = if buckets.is_empty() {
                    Some("max_int_buckets is 0: no default buckets")
                } else {
                    None
                };
                (buckets, note)
            }
            _ if enum_domain.is_some() => {
                let domain = enum_domain.as_ref().expect("guarded enum domain");
                let buckets = domain
                    .names
                    .iter()
                    .enumerate()
                    .map(|(ordinal, name)| CoverBucket {
                        excluded: false,
                        explicit_goal: false,
                        numeric_label: false,
                        real_bounds_bits: None,
                        label: name.clone(),
                        lo: ordinal as i128,
                        hi: ordinal as i128,
                        goal: 1,
                        hits: 0,
                        parts: Vec::new(),
                        real_parts: Vec::new(),
                    })
                    .collect::<Vec<_>>();
                (buckets, None)
            }
            _ => {
                let note = match &scalar_type {
                    Some(TypeExpr::Scalar {
                        base: crate::ast::ScalarBase::Real,
                        ..
                    }) => "real item without ranges: values recorded, not graded",
                    Some(TypeExpr::Scalar {
                        base: crate::ast::ScalarBase::String,
                        ..
                    }) => "string item has no finite bucket domain: values recorded, not graded",
                    _ => "no ranges clause: values are recorded, not graded",
                };
                (Vec::new(), Some(note))
            }
        }
    } else {
        (ranges, None)
    };
    for bucket in buckets.iter_mut().filter(|bucket| !bucket.explicit_goal) {
        bucket.goal = at_least;
    }
    Some(CoverItemData {
        options: item_options(item).unwrap_or_default(),
        enum_domain,
        name,
        buckets,
        ungradeable_hits: 0,
        samples: 0,
        note,
        per_instance,
        weight,
    })
}

/// A bare flag enables per-bucket grading, and an explicit FALSE
/// overrides an inherited group default.
fn coverage_per_instance(tokens: &[Token]) -> Result<Option<bool>, crate::diagnostic::Diagnostic> {
    coverage_flag(
        tokens,
        "per_instance",
        "per_instance expects a flag or Boolean literal (14.4.2)",
    )
}

fn coverage_flag(
    tokens: &[Token],
    name: &str,
    message: &str,
) -> Result<Option<bool>, crate::diagnostic::Diagnostic> {
    let Some(entry) = option_entry(tokens, name) else {
        return Ok(None);
    };
    if entry.len() == 1 {
        return Ok(Some(true));
    }
    if let Ok(mut expr) = crate::parser::parse_expression_tokens(option_expression(entry)) {
        while let Expr::Paren { expr: inner, .. } = expr {
            expr = *inner;
        }
        match expr {
            Expr::BoolLiteral { value, .. } => return Ok(Some(value)),
            Expr::Ident { name, .. } if name == "true" => return Ok(Some(true)),
            Expr::Ident { name, .. } if name == "false" => return Ok(Some(false)),
            _ => {}
        }
    }
    Err(option_error(entry, message))
}

/// Use the complete top-level option expression, never a matching word in
/// another option's nested expression or a valid prefix of an invalid value.
fn derived_name_option(tokens: &[Token]) -> Result<Option<String>, crate::diagnostic::Diagnostic> {
    option_entry(tokens, "name")
        .map(|entry| {
            let value = option_expression(entry);
            if value.is_empty() {
                return Err(option_error(
                    entry,
                    "coverage derived name requires a supported constant string (14.4-14.5)",
                ));
            }
            constant_string(
                value,
                "coverage derived name requires a supported constant string (14.4-14.5)",
            )
        })
        .transpose()
}

fn bool_buckets() -> Vec<CoverBucket> {
    vec![
        CoverBucket {
            excluded: false,
            explicit_goal: false,
            numeric_label: false,
            real_bounds_bits: None,
            label: "FALSE".to_owned(),
            lo: 0,
            hi: 0,
            goal: 1,
            hits: 0,
            parts: Vec::new(),
            real_parts: Vec::new(),
        },
        CoverBucket {
            excluded: false,
            explicit_goal: false,
            numeric_label: false,
            real_bounds_bits: None,
            label: "TRUE".to_owned(),
            lo: 1,
            hi: 1,
            goal: 1,
            hits: 0,
            parts: Vec::new(),
            real_parts: Vec::new(),
        },
    ]
}

/// The 14.3 default integer buckets: one bucket per value, "for only
/// the first 16 possible values (0 through 15)" — the count being the
/// `max_int_buckets` coverage configuration option's default (14.9).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum CoverageRadix {
    #[default]
    Decimal,
    Hexadecimal,
    Binary,
}

impl CoverageRadix {
    fn format_range(self, lo: i128, hi: i128) -> String {
        if lo == hi {
            self.format(lo)
        } else {
            format!("{}..{}", self.format(lo), self.format(hi))
        }
    }

    /// One interval keeps the plain `lo..hi` label. A union is bracketed
    /// like its source (`[0, 3..5]`) so cross and transition labels, which
    /// join source labels with commas, stay unambiguous.
    fn format_intervals(self, parts: &[(i128, i128)]) -> String {
        bracket_union(
            parts
                .iter()
                .map(|(lo, hi)| self.format_range(*lo, *hi))
                .collect(),
        )
    }

    fn format(self, value: i128) -> String {
        let magnitude = value.unsigned_abs();
        let sign = if value < 0 { "-" } else { "" };
        match self {
            Self::Decimal => value.to_string(),
            Self::Hexadecimal => format!("{sign}0x{magnitude:x}"),
            Self::Binary => format!("{sign}0b{magnitude:b}"),
        }
    }
}

fn coverage_radix(
    tokens: &[Token],
) -> Result<Option<CoverageRadix>, crate::diagnostic::Diagnostic> {
    let Some(entry) = option_entry(tokens, "radix") else {
        return Ok(None);
    };
    let word = match option_expression(entry) {
        [token] => token_word(token),
        _ => None,
    };
    match word {
        Some("DEC") => Ok(Some(CoverageRadix::Decimal)),
        Some("HEX") => Ok(Some(CoverageRadix::Hexadecimal)),
        Some("BIN") => Ok(Some(CoverageRadix::Binary)),
        _ => Err(option_error(
            entry,
            "coverage radix must be DEC, HEX or BIN (14.6)",
        )),
    }
}

fn default_int_buckets(max: u64, radix: CoverageRadix) -> Vec<CoverBucket> {
    (0..max)
        .map(|value| CoverBucket {
            excluded: false,
            explicit_goal: false,
            numeric_label: true,
            real_bounds_bits: None,
            label: radix.format(i128::from(value)),
            lo: value as i128,
            hi: value as i128,
            goal: 1,
            hits: 0,
            parts: Vec::new(),
            real_parts: Vec::new(),
        })
        .collect()
}

fn type_is_bool(ty: &TypeExpr) -> bool {
    matches!(
        ty,
        TypeExpr::Scalar {
            base: ScalarBase::Bool,
            ..
        }
    )
}

/// The declared bit width of an integer scalar type, when it is a
/// literal (`uint(bits: 2)` → 2). The default bucket count of a sized
/// item caps at the type's possible-value count.
fn declared_int_width(ty: &TypeExpr) -> Option<i128> {
    let TypeExpr::Scalar {
        width: Some(width_expr),
        ..
    } = ty
    else {
        return None;
    };
    let Expr::IntLiteral { text, .. } = width_expr.as_ref() else {
        return None;
    };
    match crate::interp::parse_int_literal(text) {
        Some(bits) if bits > 0 => Some(bits),
        _ => None,
    }
}

fn type_is_int(ty: &TypeExpr) -> bool {
    matches!(
        ty,
        TypeExpr::Scalar {
            base: ScalarBase::Uint
                | ScalarBase::Int
                | ScalarBase::Longint
                | ScalarBase::Longuint
                | ScalarBase::Bit
                | ScalarBase::Byte
                | ScalarBase::Nibble,
            ..
        }
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CoverageEnum {
    type_name: String,
    names: Vec<String>,
}

impl CoverageEnum {
    pub(crate) fn value_at(&self, ordinal: i128) -> Option<crate::interp::Value> {
        let name = self.names.get(usize::try_from(ordinal).ok()?)?;
        Some(crate::interp::Value::Enum {
            type_name: self.type_name.clone(),
            name: name.clone(),
        })
    }

    fn ordinal(&self, value: &crate::interp::Value) -> Option<i128> {
        let crate::interp::Value::Enum { type_name, name } = value else {
            return None;
        };
        if type_name != &self.type_name {
            return None;
        }
        self.names
            .iter()
            .position(|known| known == name)
            .map(|index| index as i128)
    }

    fn bound(&self, tokens: &[Token]) -> Result<i128, crate::diagnostic::Diagnostic> {
        if let [token] = tokens
            && let Some(name) = token_word(token)
            && let Some(index) = self.names.iter().position(|known| known == name)
        {
            return Ok(index as i128);
        }
        Err(option_error(
            tokens,
            "coverage range bound must name a member of the item's enumeral type (14.3)",
        ))
    }

    fn label(&self, lo: i128, hi: i128) -> String {
        let first = &self.names[lo as usize];
        if lo == hi {
            first.clone()
        } else {
            format!("{first}..{}", self.names[hi as usize])
        }
    }
}

fn coverage_enum(
    item: &CoverItemDecl,
    owner: &crate::elab::ElaboratedType,
    types: &[crate::elab::ElaboratedType],
    resolved: &crate::resolve::ResolveModel,
) -> Option<CoverageEnum> {
    let mut ty = coverage_item_type(item, owner, resolved)?;
    for _ in 0..=64 {
        match ty {
            TypeExpr::InlineEnum { names, .. } if !names.is_empty() => {
                return Some(CoverageEnum {
                    type_name: crate::interp::inline_enum_key(names),
                    names: names.clone(),
                });
            }
            TypeExpr::Named { name, .. } => {
                let declared = resolved.composed_type(types, name)?;
                if !declared.enumerals.is_empty() {
                    return Some(CoverageEnum {
                        type_name: name.clone(),
                        names: declared
                            .enumerals
                            .iter()
                            .map(|entry| entry.name.clone())
                            .collect(),
                    });
                }
                ty = declared.underlying.as_ref()?;
            }
            _ => return None,
        }
    }
    None
}

fn coverage_item_type<'a>(
    item: &'a CoverItemDecl,
    owner: &'a crate::elab::ElaboratedType,
    names: &crate::resolve::ResolveModel,
) -> Option<&'a TypeExpr> {
    item.ty.as_ref().or_else(|| {
        let (name, _) = item.names.first()?;
        names
            .pending_field_index(&owner.name, name)
            .and_then(|position| owner.fields.get(position))
            .map(|field| &field.ty)
    })
}

fn coverage_scalar_item_type(
    item: &CoverItemDecl,
    owner: &crate::elab::ElaboratedType,
    types: &[crate::elab::ElaboratedType],
    resolved: &crate::resolve::ResolveModel,
) -> Option<TypeExpr> {
    let mut ty = coverage_item_type(item, owner, resolved)?;
    for _ in 0..=64 {
        match ty {
            TypeExpr::Scalar { .. } => {
                return Some(
                    constants::scalar_type(types, resolved, &owner.name, ty)
                        .unwrap_or_else(|| ty.clone()),
                );
            }
            TypeExpr::Named { name, .. } => {
                ty = resolved
                    .composed_type(types, name)
                    .filter(|entry| entry.kind == crate::ast::DeclarationKind::Type)?
                    .underlying
                    .as_ref()?;
            }
            _ => return None,
        }
    }
    None
}

/// Integral and enumeral range construction (14.3). Width, name and hit goal are
/// positional parameters; unsupported forms are diagnosed, never guessed.
fn parse_ranges(
    using: &[Token],
    radix: CoverageRadix,
    enum_domain: Option<&CoverageEnum>,
    real: bool,
) -> Result<Vec<CoverBucket>, crate::diagnostic::Diagnostic> {
    let Some(tokens) = option_value(using, "ranges") else {
        return Ok(Vec::new());
    };
    if tokens.len() < 2
        || !token_kind_is(&tokens[0], "{")
        || !token_kind_is(tokens.last().unwrap(), "}")
    {
        return Err(option_error(
            tokens,
            "coverage ranges must be a braced list (14.3)",
        ));
    }
    let mut buckets = Vec::new();
    for entry in split_parameters(&tokens[1..tokens.len() - 1], ";") {
        if entry.is_empty() {
            continue;
        }
        if entry.len() < 4
            || token_word(&entry[0]) != Some("range")
            || !token_kind_is(&entry[1], "(")
            || !token_kind_is(entry.last().unwrap(), ")")
        {
            return Err(option_error(
                entry,
                "expected range(...) in coverage ranges (14.3)",
            ));
        }
        let parameters = split_parameters(&entry[2..entry.len() - 1], ",");
        if parameters.is_empty()
            || parameters.len() > 4
            || parameters.iter().any(|parameter| parameter.is_empty())
        {
            return Err(option_error(
                entry,
                "range expects one to four nonempty parameters (14.3)",
            ));
        }
        let bounds = parameters[0];
        if bounds.len() < 3
            || !token_kind_is(&bounds[0], "[")
            || !token_kind_is(bounds.last().unwrap(), "]")
        {
            return Err(option_error(
                bounds,
                "coverage range bounds must use brackets (14.3)",
            ));
        }
        // A bracketed bound list may join several values or intervals with
        // commas (`[0, 3..5]`); the bucket covers their union (COV-12).
        let pieces: Vec<Vec<&[Token]>> = split_parameters(&bounds[1..bounds.len() - 1], ",")
            .into_iter()
            .map(|piece| split_parameters(piece, ".."))
            .collect();
        if pieces
            .iter()
            .any(|piece| piece.len() > 2 || piece.iter().any(|bound| bound.is_empty()))
        {
            return Err(option_error(
                parameters[0],
                "coverage ranges require one value or two finite bounds (14.3)",
            ));
        }
        let name = parameters
            .get(1)
            .map(|tokens| {
                constant_string(
                    tokens,
                    "coverage range name requires a supported constant string (14.3)",
                )
            })
            .transpose()?
            .unwrap_or_default();
        let goal = parameters
            .get(3)
            .filter(|tokens| !is_undef(tokens))
            .map(|tokens| unsigned_goal(tokens))
            .transpose()?;
        if real {
            let width = parameters
                .get(2)
                .filter(|tokens| !is_undef(tokens))
                .map(|tokens| {
                    let width = real_range_bound(tokens)?;
                    if width <= 0.0 {
                        return Err(option_error(
                            tokens,
                            "coverage range bucket width must be positive (14.3)",
                        ));
                    }
                    if !name.is_empty() {
                        return Err(option_error(
                            tokens,
                            "subdivided coverage ranges require an empty name (14.3)",
                        ));
                    }
                    Ok(width)
                })
                .transpose()?;
            let mut parts = Vec::with_capacity(pieces.len());
            for piece in &pieces {
                let lo = real_range_bound(piece[0])?;
                let hi = match piece.get(1) {
                    Some(end) => real_range_bound(end)?,
                    None => lo,
                };
                if lo > hi {
                    return Err(option_error(
                        parameters[0],
                        "coverage range lower bound exceeds upper bound (14.3)",
                    ));
                }
                parts.push((lo, hi));
            }
            // Canonical union (COV-13): ascending, with overlapping or
            // touching closed parts merged. Reals have no adjacency, so
            // `[0..1, 1..2]` merges but `[0..1, 2..3]` stays two parts.
            parts.sort_unstable_by(|left, right| left.0.total_cmp(&right.0));
            let mut merged: Vec<(f64, f64)> = Vec::with_capacity(parts.len());
            for (lo, hi) in parts {
                match merged.last_mut() {
                    Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
                    _ => merged.push((lo, hi)),
                }
            }
            if width.is_none() && merged.len() > 1 {
                // One bucket covering the whole union.
                if buckets.len() >= 65_536 {
                    return Err(option_error(
                        entry,
                        "coverage ranges exceed the 65536 bucket construction limit (14.3)",
                    ));
                }
                let label = if name.is_empty() {
                    bracket_union(
                        merged
                            .iter()
                            .map(|(lo, hi)| {
                                if lo == hi {
                                    lo.to_string()
                                } else {
                                    format!("{lo}..{hi}")
                                }
                            })
                            .collect(),
                    )
                } else {
                    name.clone()
                };
                let (first, last) = (merged[0].0, merged[merged.len() - 1].1);
                buckets.push(CoverBucket {
                    excluded: false,
                    explicit_goal: goal.is_some(),
                    numeric_label: false,
                    real_bounds_bits: Some((first.to_bits(), last.to_bits(), true)),
                    label,
                    lo: 0,
                    hi: 0,
                    goal: goal.unwrap_or(1),
                    hits: 0,
                    parts: Vec::new(),
                    real_parts: merged
                        .iter()
                        .map(|(lo, hi)| (lo.to_bits(), hi.to_bits()))
                        .collect(),
                });
                continue;
            }
            // A width (or a single part) subdivides each part separately,
            // so every resulting bucket stays a single interval.
            for (lo, hi) in merged {
                let mut start = lo;
                // Compute every boundary from the original lower bound so
                // rounding does not accumulate across the subdivision.
                for step in 1.. {
                    if buckets.len() >= 65_536 {
                        return Err(option_error(
                            entry,
                            "coverage ranges exceed the 65536 bucket construction limit (14.3)",
                        ));
                    }
                    let end = width.map_or(hi, |width| width.mul_add(f64::from(step), lo).min(hi));
                    if start < hi && end <= start {
                        return Err(option_error(
                            entry,
                            "real coverage range width cannot advance at this precision (14.3)",
                        ));
                    }
                    let inclusive = end == hi;
                    let label = if !name.is_empty() {
                        name.clone()
                    } else if start == end {
                        start.to_string()
                    } else if inclusive {
                        format!("{start}..{end}")
                    } else {
                        format!("{start}..<{end}")
                    };
                    buckets.push(CoverBucket {
                        excluded: false,
                        explicit_goal: goal.is_some(),
                        numeric_label: false,
                        real_bounds_bits: Some((start.to_bits(), end.to_bits(), inclusive)),
                        label,
                        lo: 0,
                        hi: 0,
                        goal: goal.unwrap_or(1),
                        hits: 0,
                        parts: Vec::new(),
                        real_parts: Vec::new(),
                    });
                    if inclusive {
                        break;
                    }
                    start = end;
                }
            }
            continue;
        }
        let bound = |tokens: &[Token]| match enum_domain {
            Some(domain) => domain.bound(tokens),
            None => constant_integer(tokens),
        };
        let mut parts = Vec::with_capacity(pieces.len());
        for piece in &pieces {
            let lo = bound(piece[0])?;
            let hi = if piece.len() == 2 {
                bound(piece[1])?
            } else {
                lo
            };
            if lo > hi {
                return Err(option_error(
                    parameters[0],
                    "coverage range lower bound exceeds upper bound (14.3)",
                ));
            }
            parts.push((lo, hi));
        }
        // Canonical union: ascending, with overlapping or adjacent parts
        // merged, so membership and labels do not depend on source order.
        parts.sort_unstable();
        let mut merged: Vec<(i128, i128)> = Vec::with_capacity(parts.len());
        for (lo, hi) in parts {
            match merged.last_mut() {
                Some(last) if last.1.checked_add(1).is_none_or(|next| lo <= next) => {
                    last.1 = last.1.max(hi);
                }
                _ => merged.push((lo, hi)),
            }
        }
        let width = match parameters.get(2) {
            None => None,
            Some(tokens) if is_undef(tokens) => None,
            Some(tokens) => {
                let width = constant_integer(tokens)?;
                if width <= 0 {
                    return Err(option_error(
                        tokens,
                        "coverage range bucket width must be positive (14.3)",
                    ));
                }
                if !name.is_empty() {
                    return Err(option_error(
                        tokens,
                        "subdivided coverage ranges require an empty name (14.3)",
                    ));
                }
                Some(width)
            }
        };
        let Some(width) = width else {
            // One bucket covering the whole union.
            if buckets.len() >= 65_536 {
                return Err(option_error(
                    entry,
                    "coverage ranges exceed the 65536 bucket construction limit (14.3)",
                ));
            }
            let label = if !name.is_empty() {
                name.clone()
            } else if let Some(domain) = enum_domain {
                bracket_union(
                    merged
                        .iter()
                        .map(|(lo, hi)| domain.label(*lo, *hi))
                        .collect(),
                )
            } else {
                radix.format_intervals(&merged)
            };
            buckets.push(CoverBucket {
                excluded: false,
                explicit_goal: goal.is_some(),
                numeric_label: name.is_empty() && enum_domain.is_none(),
                real_bounds_bits: None,
                label,
                lo: merged[0].0,
                hi: merged[merged.len() - 1].1,
                goal: goal.unwrap_or(1),
                hits: 0,
                parts: if merged.len() > 1 { merged } else { Vec::new() },
                real_parts: Vec::new(),
            });
            continue;
        };
        // A width subdivides each part of the union separately, so every
        // subdivided bucket stays a single interval.
        for (lo, hi) in merged {
            let count = hi
                .abs_diff(lo)
                .checked_div(width as u128)
                .and_then(|count| count.checked_add(1));
            let Some(count) =
                count.filter(|count| *count <= 65_536 && *count + buckets.len() as u128 <= 65_536)
            else {
                return Err(option_error(
                    entry,
                    "coverage ranges exceed the 65536 bucket construction limit (14.3)",
                ));
            };
            let mut start = lo;
            for _ in 0..count {
                let end = start.checked_add(width - 1).unwrap_or(i128::MAX).min(hi);
                let label = match enum_domain {
                    Some(domain) => domain.label(start, end),
                    None => radix.format_range(start, end),
                };
                buckets.push(CoverBucket {
                    excluded: false,
                    explicit_goal: goal.is_some(),
                    numeric_label: enum_domain.is_none(),
                    real_bounds_bits: None,
                    label,
                    lo: start,
                    hi: end,
                    goal: goal.unwrap_or(1),
                    hits: 0,
                    parts: Vec::new(),
                    real_parts: Vec::new(),
                });
                if end == hi {
                    break;
                }
                start = end + 1;
            }
        }
    }
    if buckets.is_empty() {
        return Err(option_error(
            tokens,
            "coverage ranges require at least one range (14.3)",
        ));
    }
    Ok(buckets)
}

fn bracket_union(parts: Vec<String>) -> String {
    match <[String; 1]>::try_from(parts) {
        Ok([single]) => single,
        Err(parts) => format!("[{}]", parts.join(", ")),
    }
}

fn split_parameters<'a>(tokens: &'a [Token], separator: &str) -> Vec<&'a [Token]> {
    let mut result = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (index, token) in tokens.iter().enumerate() {
        if depth == 0 && token_kind_is(token, separator) {
            result.push(&tokens[start..index]);
            start = index + 1;
        } else if let TokenKind::Punctuation(symbol) = &token.kind {
            match symbol.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    if start < tokens.len() || separator != ";" {
        result.push(&tokens[start..]);
    }
    result
}

fn is_undef(tokens: &[Token]) -> bool {
    matches!(tokens, [token] if token_word(token) == Some("UNDEF"))
}

fn real_range_bound(tokens: &[Token]) -> Result<f64, crate::diagnostic::Diagnostic> {
    fn evaluate(expr: &Expr) -> Option<f64> {
        match expr {
            Expr::RealLiteral { text, .. } => text.replace('_', "").parse().ok(),
            Expr::IntLiteral { text, .. } | Expr::BitLiteral { text, .. } => {
                crate::interp::parse_int_literal(text).map(|value| value as f64)
            }
            Expr::Paren { expr, .. }
            | Expr::Unary {
                op: crate::ast::UnaryOp::Plus,
                expr,
                ..
            } => evaluate(expr),
            Expr::Unary {
                op: crate::ast::UnaryOp::Negate,
                expr,
                ..
            } => evaluate(expr).map(|value| -value),
            _ => None,
        }
    }
    crate::parser::parse_expression_tokens(tokens)
        .ok()
        .and_then(|expr| evaluate(&expr))
        .filter(|value| value.is_finite())
        .ok_or_else(|| {
            option_error(
                tokens,
                "real coverage range bounds require finite numeric constants (14.3)",
            )
        })
}

fn constant_integer(tokens: &[Token]) -> Result<i128, crate::diagnostic::Diagnostic> {
    fn evaluate(expr: &Expr) -> Option<i128> {
        use crate::ast::{BinaryOp, UnaryOp};
        match expr {
            Expr::IntLiteral { text, .. } | Expr::BitLiteral { text, .. } => {
                crate::interp::parse_int_literal(text)
            }
            Expr::Ident { name, .. } => match name.as_str() {
                "MAX_UINT" => Some(u32::MAX as i128),
                "MAX_INT" => Some(i32::MAX as i128),
                "MAX_LONGUINT" => Some(u64::MAX as i128),
                "MAX_LONGINT" => Some(i64::MAX as i128),
                "MIN_INT" => Some(i32::MIN as i128),
                "MIN_LONGINT" => Some(i64::MIN as i128),
                _ => None,
            },
            Expr::Paren { expr, .. } => evaluate(expr),
            Expr::Unary { op, expr, .. } => {
                let value = evaluate(expr)?;
                match op {
                    UnaryOp::Plus => Some(value),
                    UnaryOp::Negate => value.checked_neg(),
                    _ => None,
                }
            }
            Expr::Binary { op, lhs, rhs, .. } => {
                let (lhs, rhs) = (evaluate(lhs)?, evaluate(rhs)?);
                match op {
                    BinaryOp::Add => lhs.checked_add(rhs),
                    BinaryOp::Sub => lhs.checked_sub(rhs),
                    BinaryOp::Mul => lhs.checked_mul(rhs),
                    BinaryOp::Div => lhs.checked_div(rhs),
                    BinaryOp::Mod => lhs.checked_rem(rhs),
                    _ => None,
                }
            }
            _ => None,
        }
    }
    crate::parser::parse_expression_tokens(tokens).ok().and_then(|expr| evaluate(&expr))
        .ok_or_else(|| option_error(tokens, "coverage range parameters require supported constant integers without overflow (14.3)"))
}

fn constant_string(
    tokens: &[Token],
    message: &str,
) -> Result<String, crate::diagnostic::Diagnostic> {
    fn evaluate(expr: &Expr) -> Option<String> {
        match expr {
            Expr::StringLiteral { value, .. } => {
                let value = crate::interp::unescape(value);
                (value.len() <= constants::MAX_STRING_BYTES).then_some(value)
            }
            Expr::Paren { expr, .. } => evaluate(expr),
            Expr::Binary {
                op: crate::ast::BinaryOp::Add,
                lhs,
                rhs,
                ..
            } => {
                let mut value = evaluate(lhs)?;
                let rhs = evaluate(rhs)?;
                if value.len().checked_add(rhs.len())? > constants::MAX_STRING_BYTES {
                    return None;
                }
                value.push_str(&rhs);
                Some(value)
            }
            _ => None,
        }
    }
    crate::parser::parse_expression_tokens(tokens)
        .ok()
        .and_then(|expr| evaluate(&expr))
        .ok_or_else(|| option_error(tokens, message))
}

fn unsigned_goal(tokens: &[Token]) -> Result<u64, crate::diagnostic::Diagnostic> {
    u64::try_from(constant_integer(tokens)?).map_err(|_| {
        option_error(
            tokens,
            "coverage hit goals must be nonnegative u64 values (14.3)",
        )
    })
}

fn coverage_goal(tokens: &[Token]) -> Result<Option<u64>, crate::diagnostic::Diagnostic> {
    option_value(tokens, "at_least")
        .map(unsigned_goal)
        .transpose()
}

fn coverage_weight(tokens: &[Token]) -> Result<Option<u64>, crate::diagnostic::Diagnostic> {
    option_value(tokens, "weight")
        .map(|tokens| {
            constant_integer(tokens)
                .ok()
                .and_then(|value| u64::try_from(value).ok())
                .ok_or_else(|| {
                    option_error(
                        tokens,
                        "coverage weights require nonnegative constant u64 values (14.3-14.5)",
                    )
                })
        })
        .transpose()
}

fn token_word(token: &Token) -> Option<&str> {
    match &token.kind {
        TokenKind::Identifier(word) | TokenKind::Keyword(word) => Some(word.as_str()),
        _ => None,
    }
}

fn token_kind_is(token: &Token, symbol: &str) -> bool {
    matches!(&token.kind, TokenKind::Punctuation(p) if p == symbol)
}

/// Split only top-level option separators; calls and range bodies keep
/// their internal commas/semicolons and their original source spans.
fn option_value<'a>(tokens: &'a [Token], name: &str) -> Option<&'a [Token]> {
    option_entry(tokens, name).map(option_expression)
}

fn option_expression(entry: &[Token]) -> &[Token] {
    if entry.get(1).is_some_and(|token| token_kind_is(token, "=")) {
        &entry[2..]
    } else {
        &entry[1..]
    }
}

fn option_entry<'a>(tokens: &'a [Token], name: &str) -> Option<&'a [Token]> {
    option_entries(tokens)
        .filter(|part| part.first().and_then(token_word) == Some(name))
        .last()
}

fn option_entries(tokens: &[Token]) -> impl Iterator<Item = &[Token]> {
    let mut depth = 0usize;
    tokens
        .split(move |token| {
            let TokenKind::Punctuation(symbol) = &token.kind else {
                return false;
            };
            match symbol.as_str() {
                "," | ";" if depth == 0 => return true,
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                _ => {}
            }
            false
        })
        .filter(|part| !part.is_empty())
}

fn validate_option_names(
    tokens: &[Token],
    kind: Option<CoverItemKind>,
) -> Result<(), crate::diagnostic::Diagnostic> {
    let context = match kind {
        None => "group",
        Some(CoverItemKind::Item) => "item",
        Some(CoverItemKind::Cross) => "cross",
        Some(CoverItemKind::Transition) => "transition",
    };
    for entry in option_entries(tokens) {
        let Some(name) = token_word(&entry[0]) else {
            return Err(option_error(
                entry,
                "expected a coverage option name (14.2-14.5)",
            ));
        };
        let supported = match name {
            "at_least" | "weight" | "radix" | "when" | "no_collect" | "instance_no_collect" => true,
            "ignore" | "illegal" | "instance_ignore" | "instance_illegal" => kind.is_some(),
            "per_unit_instance" => kind.is_none(),
            "per_instance" => matches!(kind, None | Some(CoverItemKind::Item)),
            "ranges" => kind == Some(CoverItemKind::Item),
            "name" => matches!(kind, Some(CoverItemKind::Cross | CoverItemKind::Transition)),
            _ => false,
        };
        if !supported {
            return Err(option_error(
                entry,
                &format!("unsupported coverage {context} option '{name}' (14.2-14.5)"),
            ));
        }
    }
    Ok(())
}

fn option_error(tokens: &[Token], message: &str) -> crate::diagnostic::Diagnostic {
    let position = tokens
        .first()
        .map(|token| token.start)
        .unwrap_or(crate::lexer::Position {
            byte: 0,
            line: 1,
            column: 1,
        });
    crate::diagnostic::Diagnostic::new("E0224", message, position, position)
}

fn option_expr(
    tokens: &[Token],
    name: &str,
) -> Result<Option<Expr>, crate::diagnostic::Diagnostic> {
    let Some(value) = option_value(tokens, name) else {
        return Ok(None);
    };
    crate::parser::parse_expression_tokens(value)
        .map(Some)
        .map_err(|diagnostic| {
            let mut diagnostic = diagnostic;
            diagnostic.code = "E0224";
            diagnostic
        })
}

fn hidden_option(tokens: &[Token]) -> Result<bool, crate::diagnostic::Diagnostic> {
    Ok(coverage_flag(
        tokens,
        "no_collect",
        "no_collect expects a flag or Boolean literal (14.2)",
    )?
    .unwrap_or(false))
}

pub(crate) fn item_options(
    item: &CoverItemDecl,
) -> Result<ItemOptions, crate::diagnostic::Diagnostic> {
    validate_option_names(&item.using, Some(item.kind))?;
    Ok(ItemOptions {
        ignore: option_expr(&item.using, "ignore")?,
        illegal: option_expr(&item.using, "illegal")?,
        instance_ignore: option_expr(&item.using, "instance_ignore")?,
        instance_illegal: option_expr(&item.using, "instance_illegal")?,
        hidden: hidden_option(&item.using)?,
        when: option_expr(&item.using, "when")?,
        instance_no_collect: option_expr(&item.using, "instance_no_collect")?,
    })
}

pub(crate) fn group_options(
    ty: &crate::elab::ElaboratedType,
    name: &str,
) -> Result<GroupOptions, crate::diagnostic::Diagnostic> {
    let mut options = GroupOptions::default();
    let mut scope_frozen = false;
    for decl in ty.covers.iter().filter(|decl| decl.name == name) {
        for entry in &decl.options {
            validate_option_names(entry, None)?;
            if let Some(scope_entry) = option_entry(entry, "per_unit_instance") {
                let value = option_expression(scope_entry);
                let scope = if scope_entry.len() == 1 {
                    if ty.kind != crate::ast::DeclarationKind::Unit {
                        return Err(option_error(
                            entry,
                            "per_unit_instance requires a unit type in a struct (14.2)",
                        ));
                    }
                    ty.name.clone()
                } else if value.len() == 1 {
                    token_word(&value[0])
                        .ok_or_else(|| {
                            option_error(entry, "per_unit_instance expects a unit type name (14.2)")
                        })?
                        .to_owned()
                } else {
                    return Err(option_error(
                        entry,
                        "per_unit_instance expects a unit type name (14.2)",
                    ));
                };
                if scope_frozen && options.unit_scope.as_ref() != Some(&scope) {
                    return Err(option_error(
                        entry,
                        "per_unit_instance cannot change after instance coverage options (14.2.2)",
                    ));
                }
                options.unit_scope = Some(scope);
            }
            coverage_goal(entry)?;
            coverage_weight(entry)?;
            if let Some(radix) = coverage_radix(entry)? {
                options.radix = radix;
            }
            if let Some(per_instance) = coverage_per_instance(entry)? {
                options.per_instance = per_instance;
            }
            options.hidden |= hidden_option(entry)?;
            if let Some(expr) = option_expr(entry, "when")? {
                options.when = Some(expr);
            }
            if let Some(expr) = option_expr(entry, "instance_no_collect")? {
                options.instance_no_collect = Some(expr);
                scope_frozen = true;
            }
        }
        if decl.items.iter().any(|item| {
            ["instance_no_collect", "instance_ignore", "instance_illegal"]
                .iter()
                .any(|name| option_value(&item.using, name).is_some())
        }) {
            scope_frozen = true;
        }
    }
    Ok(options)
}

/// Source order makes the derived graph acyclic (14.4/14.5). The
/// expanded scalar-component cap bounds nested rendered tuples, separately
/// from the possible bucket count (which can be much larger or unbounded).
fn validate_source_graph(
    ty: &crate::elab::ElaboratedType,
    group: &str,
) -> Vec<crate::diagnostic::Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut widths = BTreeMap::<String, usize>::new();
    let declarations = ty
        .covers
        .iter()
        .filter(|decl| decl.name == group && !decl.is_also)
        .chain(
            ty.covers
                .iter()
                .filter(|decl| decl.name == group && decl.is_also),
        );
    for item in declarations.flat_map(|decl| &decl.items) {
        let error = |message: String, span: crate::ast::Span| {
            crate::diagnostic::Diagnostic::new("E0224", message, span.0, span.1)
        };
        let (name, width) = if item.kind == CoverItemKind::Item {
            if item.names.len() != 1 {
                diagnostics.push(error(
                    "basic coverage item requires exactly one name (14.3)".to_owned(),
                    item.span,
                ));
            }
            (
                item.names
                    .first()
                    .map_or(String::new(), |(name, _)| name.clone()),
                1,
            )
        } else {
            if let Err(diagnostic) = derived_name_option(&item.using) {
                diagnostics.push(diagnostic);
                continue;
            }
            if (item.kind == CoverItemKind::Cross && item.names.len() < 2)
                || (item.kind == CoverItemKind::Transition && item.names.len() != 1)
            {
                diagnostics.push(error(
                    "cross requires at least two sources and transition requires one (14.4-14.5)"
                        .to_owned(),
                    item.span,
                ));
            }
            let mut width = Some(0usize);
            for (source, span) in &item.names {
                if let Some(source_width) = widths.get(source) {
                    width = width.and_then(|width| width.checked_add(*source_width));
                } else {
                    diagnostics.push(error(format!("coverage source '{source}' must be defined earlier in this group (14.4-14.5)"), *span));
                }
            }
            if item.kind == CoverItemKind::Transition {
                width = width.and_then(|width| width.checked_mul(2));
            }
            let width = width.filter(|width| *width <= 65_536);
            if width.is_none() {
                diagnostics.push(error(
                    "coverage source graph exceeds the 65536 scalar-component limit (14.4-14.5)"
                        .to_owned(),
                    item.span,
                ));
            }
            (derived_name(item), width.unwrap_or(65_536))
        };
        if widths.insert(name.clone(), width).is_some() {
            diagnostics.push(error(
                format!("duplicate coverage item name '{name}' (14.3-14.5)"),
                item.span,
            ));
        }
    }
    diagnostics
}

/// Structural coverage option checks run on the composed type view,
/// so inherited and extended groups use the same scope as execution.
pub(crate) fn validate_types(
    types: &[crate::elab::ElaboratedType],
    names: &crate::resolve::ResolveModel,
    defines: &BTreeMap<String, Expr>,
) -> Vec<crate::diagnostic::Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut constants: BTreeSet<String> = defines.keys().cloned().collect();
    for ty in types {
        constants.extend(ty.enumerals.iter().map(|value| value.name.clone()));
    }
    constants.extend(
        [
            "MAX_INT",
            "MIN_INT",
            "MAX_UINT",
            "MAX_LONGINT",
            "MIN_LONGINT",
            "MAX_LONGUINT",
        ]
        .map(str::to_owned),
    );
    for ty in types {
        let mut seen = BTreeSet::new();
        for decl in &ty.covers {
            if !seen.insert(&decl.name) {
                continue;
            }
            diagnostics.extend(validate_source_graph(ty, &decl.name));
            let options = match group_options(ty, &decl.name) {
                Ok(options) => options,
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    continue;
                }
            };
            if let Some(scope) = &options.unit_scope {
                if names
                    .composed_type(types, scope)
                    .is_none_or(|ty| ty.kind != crate::ast::DeclarationKind::Unit)
                {
                    diagnostics.push(crate::diagnostic::Diagnostic::new(
                        "E0224",
                        format!("coverage unit type '{scope}' is not a declared unit (14.2)"),
                        decl.name_span.0,
                        decl.name_span.1,
                    ));
                }
            } else if options.instance_no_collect.is_some() {
                diagnostics.push(crate::diagnostic::Diagnostic::new(
                    "E0224",
                    "instance_no_collect requires per_unit_instance (14.2.2)",
                    decl.name_span.0,
                    decl.name_span.1,
                ));
            }
            for item in ty
                .covers
                .iter()
                .filter(|group| group.name == decl.name)
                .flat_map(|group| &group.items)
            {
                if let Err(diagnostic) = coverage_goal(&item.using) {
                    diagnostics.push(diagnostic);
                }
                if let Err(diagnostic) = coverage_weight(&item.using) {
                    diagnostics.push(diagnostic);
                }
                if let Err(diagnostic) = coverage_radix(&item.using) {
                    diagnostics.push(diagnostic);
                }
                if item.kind == CoverItemKind::Item
                    && let Err(diagnostic) = coverage_per_instance(&item.using)
                {
                    diagnostics.push(diagnostic);
                }
                if item.kind == CoverItemKind::Item
                    && let Some(tokens) = option_value(&item.using, "ranges")
                {
                    let scalar_type = coverage_scalar_item_type(item, ty, types, names);
                    let unsupported = match &scalar_type {
                        Some(TypeExpr::Scalar {
                            base: ScalarBase::String,
                            ..
                        }) => Some("coverage ranges are not permitted for string items (14.3)"),
                        _ => None,
                    };
                    if let Some(message) = unsupported {
                        diagnostics.push(option_error(tokens, message));
                    } else if let Err(diagnostic) = parse_ranges(
                        &item.using,
                        CoverageRadix::default(),
                        coverage_enum(item, ty, types, names).as_ref(),
                        matches!(
                            scalar_type,
                            Some(TypeExpr::Scalar {
                                base: ScalarBase::Real,
                                ..
                            })
                        ),
                    ) {
                        diagnostics.push(diagnostic);
                    }
                }
                if let Ok(effect_options) = item_options(item)
                    && let Some((name, _)) = item.names.first()
                {
                    let mut inputs = BTreeSet::new();
                    if item.kind == CoverItemKind::Item {
                        inputs.insert(name.clone());
                    } else {
                        for (source, _) in &item.names {
                            let basic = ty
                                .covers
                                .iter()
                                .filter(|group| group.name == decl.name)
                                .flat_map(|group| &group.items)
                                .any(|candidate| {
                                    candidate.kind == CoverItemKind::Item
                                        && candidate
                                            .names
                                            .first()
                                            .is_some_and(|(name, _)| name == source)
                                });
                            if basic {
                                inputs.insert(source.clone());
                                if item.kind == CoverItemKind::Transition {
                                    inputs.insert(format!("prev_{source}"));
                                }
                            }
                        }
                    }
                    for (effect, per_unit, option) in [
                        (&effect_options.ignore, false, "ignore"),
                        (&effect_options.illegal, false, "illegal"),
                        (&effect_options.instance_ignore, true, "instance_ignore"),
                        (&effect_options.instance_illegal, true, "instance_illegal"),
                    ] {
                        if let Some(expr) = effect {
                            if per_unit && options.unit_scope.is_none() {
                                // Point at the effective entry, which a
                                // `using also` override may have supplied.
                                let entry =
                                    option_entry(&item.using, option).unwrap_or(&item.using);
                                diagnostics.push(option_error(entry, "instance_ignore/instance_illegal require per_unit_instance (14.3.4)"));
                            } else if let Err(diagnostic) = validate_effect(
                                expr,
                                &inputs,
                                item.kind != CoverItemKind::Item,
                                per_unit,
                                &constants,
                            ) {
                                diagnostics.push(diagnostic);
                            }
                        }
                    }
                }
                match item_options(item) {
                    Err(diagnostic) => diagnostics.push(diagnostic),
                    Ok(item_options)
                        if item_options.instance_no_collect.is_some()
                            && options.unit_scope.is_none() =>
                    {
                        diagnostics.push(option_error(
                            option_entry(&item.using, "instance_no_collect").unwrap_or(&item.using),
                            "item instance_no_collect requires per_unit_instance (14.3.4)",
                        ));
                    }
                    _ => {}
                }
            }
        }
    }
    diagnostics
}

/// Hide presentation-only data after collection, preserving hidden
/// source items internally for derived sampling and grading.
pub(crate) fn for_report(
    coverage: &[TypeCoverage],
    cross_instance: &[(String, String)],
    matches: impl Fn(&str, &str) -> bool,
) -> Vec<TypeCoverage> {
    let mut result = coverage.to_vec();
    for (spec, pattern) in cross_instance {
        if let Some((entry_index, aggregate)) =
            cross_instance_aggregate(coverage, spec, pattern, &matches)
        {
            result[entry_index].cross_instance.push(aggregate);
        }
    }
    for entry in &mut result {
        entry.groups.retain(CoverGroupData::is_reported);
        for group in &mut entry.groups {
            group.derived.retain(|item| !item.options.hidden);
            group.items.retain(|item| !item.options.hidden);
            for item in &mut group.items {
                item.buckets.retain(|bucket| !bucket.excluded);
            }
        }
    }
    result
}

/// Split `"type.group.item"`: the type is before the first dot and the
/// item after the last, so a dotted group name stays whole.
pub(crate) fn split_item_spec(spec: &str) -> Option<(&str, &str, &str)> {
    let (type_name, rest) = spec.split_once('.')?;
    let (group, item) = rest.rsplit_once('.')?;
    (!type_name.is_empty() && !group.is_empty() && !item.is_empty())
        .then_some((type_name, group, item))
}

/// One `set_cross_instance_collection` aggregate over the presented
/// unit instances of the group whose label matches the pattern. Returns
/// the entry index and the aggregate, or `None` when the schema no
/// longer has the item.
fn cross_instance_aggregate(
    coverage: &[TypeCoverage],
    spec: &str,
    pattern: &str,
    matches: &impl Fn(&str, &str) -> bool,
) -> Option<(usize, CrossInstanceData)> {
    let (type_name, group_name, item_name) = split_item_spec(spec)?;
    let entry_index = coverage
        .iter()
        .position(|entry| entry.type_name == type_name)?;
    let entry = &coverage[entry_index];
    let mut item = entry
        .groups
        .iter()
        .find(|group| group.name == group_name && group.unit_owner.is_none())?
        .items
        .iter()
        .find(|item| item.name == item_name)?
        .clone();
    item.samples = 0;
    item.ungradeable_hits = 0;
    for bucket in &mut item.buckets {
        bucket.hits = 0;
    }
    let mut kept = vec![false; item.buckets.len()];
    let mut instances = Vec::new();
    for group in entry.groups.iter().filter(|group| {
        group.name == group_name && group.unit_owner.is_some() && group.is_reported()
    }) {
        let Some(label) = &group.unit_instance else {
            continue;
        };
        if !matches(pattern, label) {
            continue;
        }
        let Some(source) = group
            .items
            .iter()
            .find(|source| source.name == item_name && !source.options.hidden)
        else {
            continue;
        };
        // Instance groups clone the schema, so buckets align; a
        // mismatch would mean a rebuilt schema and is skipped.
        if source.buckets.len() != item.buckets.len() {
            continue;
        }
        instances.push(label.clone());
        item.samples += source.samples;
        item.ungradeable_hits += source.ungradeable_hits;
        for (index, bucket) in source.buckets.iter().enumerate() {
            item.buckets[index].hits += bucket.hits;
            kept[index] |= !bucket.excluded;
        }
    }
    if instances.is_empty() {
        kept = item.buckets.iter().map(|bucket| !bucket.excluded).collect();
    }
    let mut kept = kept.into_iter();
    item.buckets.retain(|_| kept.next().unwrap_or(false));
    for bucket in &mut item.buckets {
        bucket.excluded = false;
    }
    Some((
        entry_index,
        CrossInstanceData {
            group: group_name.to_owned(),
            item,
            pattern: pattern.to_owned(),
            instances,
        },
    ))
}

fn validate_effect(
    expr: &Expr,
    allowed: &BTreeSet<String>,
    derived: bool,
    per_unit: bool,
    constants: &BTreeSet<String>,
) -> Result<(), crate::diagnostic::Diagnostic> {
    let invalid = || {
        crate::diagnostic::Diagnostic::new(
            "E0224",
            if derived {
                "derived coverage predicates require scalar sources, constants and permitted inst fields (14.4-14.5)"
            } else {
                "ignore/illegal predicates require their item, constants and permitted inst fields (14.3)"
            },
            expr.span().0,
            expr.span().1,
        )
    };
    match expr {
        Expr::Ident { name, .. }
            if allowed.contains(name)
                || constants.contains(name)
                || (per_unit && name == "inst") =>
        {
            Ok(())
        }
        Expr::IntLiteral { .. }
        | Expr::BitLiteral { .. }
        | Expr::RealLiteral { .. }
        | Expr::StringLiteral { .. }
        | Expr::BoolLiteral { .. } => Ok(()),
        Expr::Paren { expr, .. } | Expr::Unary { expr, .. } => {
            validate_effect(expr, allowed, derived, per_unit, constants)
        }
        Expr::Binary { lhs, rhs, .. } => {
            validate_effect(lhs, allowed, derived, per_unit, constants)?;
            validate_effect(rhs, allowed, derived, per_unit, constants)
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => {
            validate_effect(cond, allowed, derived, per_unit, constants)?;
            validate_effect(then_expr, allowed, derived, per_unit, constants)?;
            validate_effect(else_expr, allowed, derived, per_unit, constants)
        }
        Expr::MemberAccess { object, .. } if per_unit && inst_path(object) => {
            validate_effect(object, allowed, derived, per_unit, constants)
        }
        Expr::Index { base, index, .. } if per_unit && inst_path(base) => {
            validate_effect(base, allowed, derived, per_unit, constants)?;
            validate_effect(index, allowed, derived, per_unit, constants)
        }
        Expr::ListConcat { items, .. } | Expr::BitConcat { items, .. } => {
            for expr in items {
                validate_effect(expr, allowed, derived, per_unit, constants)?;
            }
            Ok(())
        }
        Expr::InSet { element, set, .. } => {
            validate_effect(element, allowed, derived, per_unit, constants)?;
            for expr in inset_expressions(set) {
                validate_effect(expr, allowed, derived, per_unit, constants)?;
            }
            Ok(())
        }
        _ => Err(invalid()),
    }
}

fn inst_path(expr: &Expr) -> bool {
    match expr {
        Expr::Ident { name, .. } => name == "inst",
        Expr::MemberAccess { object, .. }
        | Expr::Index { base: object, .. }
        | Expr::Paren { expr: object, .. } => inst_path(object),
        _ => false,
    }
}

fn inset_expressions(set: &crate::ast::InSetExpr) -> Vec<&Expr> {
    set.sub_exprs()
}

pub(crate) fn uses_item(expr: &Expr, item: &str) -> bool {
    match expr {
        Expr::Ident { name, .. } => name == item,
        Expr::Paren { expr, .. }
        | Expr::Unary { expr, .. }
        | Expr::MemberAccess { object: expr, .. } => uses_item(expr, item),
        Expr::Binary { lhs, rhs, .. } => uses_item(lhs, item) || uses_item(rhs, item),
        Expr::Index { base, index, .. } => uses_item(base, item) || uses_item(index, item),
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => uses_item(cond, item) || uses_item(then_expr, item) || uses_item(else_expr, item),
        Expr::ListConcat { items, .. } | Expr::BitConcat { items, .. } => {
            items.iter().any(|expr| uses_item(expr, item))
        }
        Expr::InSet { element, set, .. } => {
            uses_item(element, item)
                || inset_expressions(set)
                    .iter()
                    .any(|expr| uses_item(expr, item))
        }
        _ => false,
    }
}

fn bare_item(expr: &Expr, item: &str) -> bool {
    match expr {
        Expr::Ident { name, .. } => name == item,
        Expr::Paren { expr, .. } => bare_item(expr, item),
        _ => false,
    }
}

pub(crate) type Intervals = Vec<(i128, i128)>;
pub(crate) type EffectEval<'a> = dyn FnMut(&Expr, Option<i128>) -> Result<crate::interp::Value, crate::diagnostic::Diagnostic>
    + 'a;

/// Exact scalar predicate classification for comparisons/membership and
/// Boolean compositions, with bounded enumeration for other pure shapes.
pub(crate) fn effect_intervals(
    expr: &Expr,
    item: &str,
    domain: (i128, i128),
    prototype: &crate::interp::Value,
    budget: &mut usize,
    evaluate: &mut EffectEval<'_>,
) -> Result<Intervals, crate::diagnostic::Diagnostic> {
    use crate::{
        ast::{BinaryOp, UnaryOp},
        interp::{
            Value, canonical_set, complement_interval_set, intersect_interval_sets,
            union_interval_sets,
        },
    };
    let error = |message| {
        crate::diagnostic::Diagnostic::new("E0402", message, expr.span().0, expr.span().1)
    };
    let boolean = |value: Value| match value {
        Value::Bool(value) => Ok(value),
        _ => Err(error(
            "coverage ignore/illegal predicate expects a Boolean value (14.3)",
        )),
    };
    let scalar = |value: Value| match (prototype, value) {
        (Value::Int(_), Value::Int(value)) => Ok(value),
        (Value::Bool(_), Value::Bool(value)) => Ok(i128::from(value)),
        (Value::Real(_), Value::Real(value)) if value.is_finite() => {
            Ok(real_ordinal(if value == 0.0 { 0.0 } else { value }))
        }
        (Value::Real(_), Value::Int(value)) => Ok(real_ordinal(value as f64)),
        _ => Err(error(
            "coverage effect comparison requires compatible scalar values (14.3)",
        )),
    };
    if !uses_item(expr, item) {
        return Ok(if boolean(evaluate(expr, None)?)? {
            vec![domain]
        } else {
            Vec::new()
        });
    }
    match expr {
        Expr::Paren { expr, .. } => {
            return effect_intervals(expr, item, domain, prototype, budget, evaluate);
        }
        Expr::Unary {
            op: UnaryOp::Not,
            expr,
            ..
        } => {
            return Ok(complement_interval_set(
                &effect_intervals(expr, item, domain, prototype, budget, evaluate)?,
                domain,
            ));
        }
        Expr::Binary { op, lhs, rhs, .. }
            if matches!(
                op,
                BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::Imply
            ) =>
        {
            let left = effect_intervals(lhs, item, domain, prototype, budget, evaluate)?;
            let active = if *op == BinaryOp::LogicalOr {
                complement_interval_set(&left, domain)
            } else {
                left.clone()
            };
            let mut right = Vec::new();
            for subdomain in active {
                right = union_interval_sets(
                    &right,
                    &effect_intervals(rhs, item, subdomain, prototype, budget, evaluate)?,
                );
            }
            return Ok(match op {
                BinaryOp::LogicalAnd => right,
                BinaryOp::LogicalOr => union_interval_sets(&left, &right),
                _ => union_interval_sets(&complement_interval_set(&left, domain), &right),
            });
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
            ) =>
        {
            let pair = if bare_item(lhs, item) && !uses_item(rhs, item) {
                Some((rhs.as_ref(), true))
            } else if bare_item(rhs, item) && !uses_item(lhs, item) {
                Some((lhs.as_ref(), false))
            } else {
                None
            };
            if let Some((constant, left)) = pair {
                if matches!(prototype, Value::Bool(_))
                    && !matches!(op, BinaryOp::Eq | BinaryOp::NotEq)
                {
                    return Err(error(
                        "Boolean coverage effects support equality comparisons (14.3)",
                    ));
                }
                let value = scalar(evaluate(constant, None)?)?;
                let first = if matches!(prototype, Value::Real(_)) && value == 0 {
                    real_ordinal(-0.0)
                } else {
                    value
                };
                let set = match (op, left) {
                    (BinaryOp::Eq, _) => vec![(first, value)],
                    (BinaryOp::NotEq, _) => complement_interval_set(&[(first, value)], domain),
                    (BinaryOp::Lt, true) | (BinaryOp::Gt, false) => first
                        .checked_sub(1)
                        .map(|hi| vec![(i128::MIN, hi)])
                        .unwrap_or_default(),
                    (BinaryOp::Le, true) | (BinaryOp::Ge, false) => vec![(i128::MIN, value)],
                    (BinaryOp::Gt, true) | (BinaryOp::Lt, false) => value
                        .checked_add(1)
                        .map(|lo| vec![(lo, i128::MAX)])
                        .unwrap_or_default(),
                    _ => vec![(first, i128::MAX)],
                };
                return Ok(intersect_interval_sets(&set, &[domain]));
            }
        }
        Expr::InSet { element, set, .. }
            if !matches!(prototype, Value::Real(_))
                && bare_item(element, item)
                && !inset_expressions(set)
                    .iter()
                    .any(|expr| uses_item(expr, item)) =>
        {
            // A mixed literal (`[3, 7 .. 9]`) is the union of its parts.
            let parts: Vec<&crate::ast::InSetExpr> = match set {
                crate::ast::InSetExpr::Union(parts) => parts.iter().collect(),
                other => vec![other],
            };
            let mut values = Vec::new();
            for part in parts {
                match part {
                    crate::ast::InSetExpr::Items(items) => {
                        for expr in items {
                            let value = scalar(evaluate(expr, None)?)?;
                            values.push((value, value));
                        }
                    }
                    crate::ast::InSetExpr::Range(lo, hi) => {
                        values.push((scalar(evaluate(lo, None)?)?, scalar(evaluate(hi, None)?)?))
                    }
                    crate::ast::InSetExpr::Expr(expr) => match evaluate(expr, None)? {
                        Value::Set(intervals) => values.extend(intervals),
                        Value::List(list) => {
                            for value in list.items.borrow().iter() {
                                let value = scalar(value.clone())?;
                                values.push((value, value));
                            }
                        }
                        _ => {
                            return Err(error(
                                "coverage membership effects require a set or list (14.3)",
                            ));
                        }
                    },
                    crate::ast::InSetExpr::Union(_) => {
                        return Err(error("nested set unions are not a set literal form"));
                    }
                }
            }
            let set = canonical_set(values);
            return Ok(intersect_interval_sets(&set, &[domain]));
        }
        _ => {}
    }
    if matches!(prototype, Value::Real(_)) {
        let mut pending = vec![domain];
        let mut matched = Vec::new();
        while let Some((lo, hi)) = pending.pop() {
            *budget = budget.checked_sub(1).ok_or_else(|| {
                error(
                    "real coverage predicates exceed the 65536 region classification limit (14.3)",
                )
            })?;
            let domains = BTreeMap::from([(item.to_owned(), ScalarDomain::Real(lo, hi))]);
            match prove_predicate(expr, &domains, &mut |expr| evaluate(expr, Some(lo)))? {
                Some(true) => matched.push((lo, hi)),
                Some(false) => {}
                None if lo == hi => {
                    if boolean(evaluate(expr, Some(lo))?)? {
                        matched.push((lo, hi));
                    }
                }
                None => {
                    let mid = lo + (hi - lo) / 2;
                    pending.push((mid + 1, hi));
                    pending.push((lo, mid));
                }
            }
        }
        return Ok(canonical_set(matched));
    }
    if domain.1.abs_diff(domain.0) >= *budget as u128 {
        return Err(error(
            "wide arithmetic coverage predicates exceed the 65536 value classification limit (14.3)",
        ));
    }
    let mut result = Vec::new();
    let mut start = None;
    let mut value = domain.0;
    loop {
        *budget -= 1;
        if boolean(evaluate(expr, Some(value))?)? {
            if start.is_none() {
                start = Some(value);
            }
        } else if let Some(lo) = start.take() {
            result.push((lo, value - 1));
        }
        if value == domain.1 {
            break;
        }
        value += 1;
    }
    if let Some(lo) = start {
        result.push((lo, domain.1));
    }
    Ok(result)
}
