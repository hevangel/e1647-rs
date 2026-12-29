//! Value uses of method bodies, constraints and temporal and coverage
//! expressions (TS-01).
//!
//! The interpreter keeps one flat frame per method, `on` block or `exec`
//! block: a local stays bound after the block that declared it, so it
//! shadows a field of the same name from the point its declaration has
//! run. [`Frame`] follows that lifetime rule, not lexical block scoping.
//! Where a declaration may or may not have run, a use keeps every binding
//! it can reach and is ambiguous. `for each` items and `evaluate` results
//! are the exceptions the runtime restores.
//!
//! The type pass drives the frame while it walks each composed body, so a
//! body shared by several receiver types (inheritance, `when` views,
//! template instances) gets its bindings per receiver. [`UseTable`] holds
//! the result.

use super::{Binding, BindingId, BindingKind, Namespace, ResolveModel};
use crate::ast::Span;
use std::collections::BTreeMap;

/// What one value use binds to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UseTarget {
    Resolved(BindingId),
    /// Several declarations can supply the value at this point.
    Ambiguous(Vec<BindingId>),
    /// No declaration is known statically, for the stated reason.
    Unresolved(&'static str),
}

/// A name no declaration, define or predefined name supplies. The
/// interpreter reports it as `E0401` when it is evaluated.
pub const UNKNOWN_NAME: &str = "no declaration, define or predefined name";
/// Declared only in a subtype view: the determinants decide at run time.
pub const SUBTYPE_ONLY: &str = "declared only in a `when` or `like` subtype of the receiver";
/// A member of a value whose type the pass does not infer.
pub const UNKNOWN_RECEIVER: &str = "the receiver's type is not statically known";
/// A member of a list, scalar or other built-in value.
pub const BUILTIN_MEMBER: &str = "predefined member of a built-in value";
/// A member a known receiver type does not declare.
pub const NO_MEMBER: &str = "the receiver type declares no such member";
/// An HDL object or port value access (`name$`).
pub const HDL_ACCESS: &str = "HDL signal access";

/// A coverage item written without an expression whose name is no field.
pub const NO_ITEM_FIELD: &str = "a coverage item that names no field";
/// A name in the body of a template as declared, which has no composed
/// instance to supply its members.
pub const TEMPLATE_BODY: &str = "in a template's own body, outside any instance";

/// One value use of one composed body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueUse {
    pub name: String,
    pub span: Span,
    /// The composed type whose copy of the body this is: the `me` type, or
    /// the owner of a static body; `None` outside both.
    pub receiver: Option<String>,
    pub target: UseTarget,
}

type SiteKey = (String, usize, usize);

/// Every value use of one program and the bindings the declaration model
/// does not hold (predefined names, loop items, coverage sources). Their
/// [`BindingId`]s continue after the model's.
#[derive(Debug, Clone, Default)]
pub struct UseTable {
    base: usize,
    /// Local, parameter and enumerand bindings by declaration site.
    sites: BTreeMap<SiteKey, BindingId>,
    predefined: BTreeMap<String, BindingId>,
    added: Vec<Binding>,
    uses: Vec<ValueUse>,
    /// The position of each recorded use in `uses`.
    recorded: BTreeMap<(Option<String>, usize, usize, String), usize>,
}

impl UseTable {
    pub fn new(names: &ResolveModel) -> Self {
        let mut sites = BTreeMap::new();
        let mut predefined = BTreeMap::new();
        for binding in names.bindings() {
            if binding.kind == BindingKind::Define {
                predefined.entry(binding.name.clone()).or_insert(binding.id);
            }
            if matches!(binding.kind, BindingKind::Value | BindingKind::Enumerand) {
                let (start, end) = binding.span;
                sites
                    .entry((binding.name.clone(), start.byte, end.byte))
                    .or_insert(binding.id);
            }
        }
        Self {
            base: names.bindings.len(),
            sites,
            predefined,
            ..Self::default()
        }
    }

    pub fn uses(&self) -> &[ValueUse] {
        &self.uses
    }

    /// A binding of the model or one this table added.
    pub fn binding<'a>(&'a self, names: &'a ResolveModel, id: BindingId) -> Option<&'a Binding> {
        match (id.0 as usize).checked_sub(self.base) {
            Some(added) => self.added.get(added),
            None => names.binding(id),
        }
    }

    fn add(&mut self, kind: BindingKind, name: &str, span: Span) -> BindingId {
        let id = BindingId((self.base + self.added.len()) as u32);
        self.added.push(Binding {
            id,
            kind,
            namespace: Namespace::Value,
            name: name.to_owned(),
            span,
            declaring_scope: super::ScopeId(0),
            type_expr: None,
        });
        id
    }

    /// The binding declared at `span`: the model's when it has one.
    pub fn declared(&mut self, name: &str, span: Span) -> BindingId {
        let key = (name.to_owned(), span.0.byte, span.1.byte);
        if let Some(&id) = self.sites.get(&key) {
            return id;
        }
        let id = self.add(BindingKind::Value, name, span);
        self.sites.insert(key, id);
        id
    }

    /// The one binding of a predefined name, define or capture variable.
    pub fn predefined(&mut self, kind: BindingKind, name: &str) -> BindingId {
        if let Some(&id) = self.predefined.get(name) {
            return id;
        }
        let origin = crate::lexer::Position {
            byte: 0,
            line: 1,
            column: 1,
        };
        let id = self.add(kind, name, (origin, origin));
        self.predefined.insert(name.to_owned(), id);
        id
    }

    /// Add the declaration layer's references to the sites no composed
    /// body covers: constants elaboration folds (`define`, `const` and
    /// `static` initializers, subtype ranges) and unmaterialized template
    /// bodies.
    pub fn add_declaration_uses(&mut self, names: &ResolveModel) {
        let covered: std::collections::BTreeSet<(String, usize)> = self
            .uses
            .iter()
            .map(|used| (used.name.clone(), used.span.0.byte))
            .collect();
        for reference in names.references() {
            let value = matches!(reference.namespace, Namespace::Value | Namespace::Method);
            // A qualified use is recorded under its member name.
            let name = reference
                .name
                .rsplit_once("::")
                .map_or(reference.name.as_str(), |(_, member)| member);
            if !value || covered.contains(&(name.to_owned(), reference.span.0.byte)) {
                continue;
            }
            let target = match &reference.resolution {
                super::Resolution::Resolved(id) => UseTarget::Resolved(*id),
                super::Resolution::Ambiguous(ids) => UseTarget::Ambiguous(ids.clone()),
                super::Resolution::Unresolved => {
                    if let Some(&id) = self.predefined.get(name) {
                        UseTarget::Resolved(id)
                    } else if matches!(name, "MAX_LONGINT" | "MIN_LONGINT" | "MAX_LONGUINT")
                        || crate::interp::predefined_constant(name).is_some()
                        || matches!(name, "NULL" | "TEST_DONE")
                        || crate::builtins::is_builtin_routine(name)
                    {
                        UseTarget::Resolved(self.predefined(BindingKind::Predefined, name))
                    } else {
                        UseTarget::Unresolved(UNKNOWN_NAME)
                    }
                }
            };
            self.record(None, name, reference.span, target);
        }
    }

    /// Whether any body copy has bound this site.
    pub fn is_bound(&self, name: &str, byte: usize) -> bool {
        self.recorded
            .keys()
            .any(|(_, start, _, used)| *start == byte && used == name)
    }

    /// Record a use once per body copy; the first traversal wins.
    pub fn record(&mut self, receiver: Option<&str>, name: &str, span: Span, target: UseTarget) {
        let receiver = receiver.map(str::to_owned);
        let key = (receiver.clone(), span.0.byte, span.1.byte, name.to_owned());
        if let std::collections::btree_map::Entry::Vacant(entry) = self.recorded.entry(key) {
            entry.insert(self.uses.len());
            self.uses.push(ValueUse {
                name: name.to_owned(),
                span,
                receiver,
                target,
            });
        }
    }
}

impl UseTable {
    /// The context chose one of the declarations of a shared enumerand.
    /// A use that bound to anything else (a local, a member) keeps it.
    pub(crate) fn supply_enumerand(
        &mut self,
        receiver: Option<&str>,
        name: &str,
        span: Span,
        id: BindingId,
    ) {
        let key = (
            receiver.map(str::to_owned),
            span.0.byte,
            span.1.byte,
            name.to_owned(),
        );
        if let Some(&position) = self.recorded.get(&key)
            && let UseTarget::Ambiguous(ids) = &self.uses[position].target
            && ids.contains(&id)
        {
            self.uses[position].target = UseTarget::Resolved(id);
        }
    }
}

/// The local bindings one name can have at a point of a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub bindings: Vec<BindingId>,
    /// Every path to this point has run one of the declarations. Otherwise
    /// the name can still reach a member or enumerand.
    pub definite: bool,
}

/// The locals of the running body.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frame {
    slots: BTreeMap<String, Slot>,
}

impl Frame {
    pub fn get(&self, name: &str) -> Option<&Slot> {
        self.slots.get(name)
    }

    /// A declaration that has run: it replaces any earlier one.
    pub fn define(&mut self, name: &str, binding: BindingId) {
        let slot = Slot {
            bindings: vec![binding],
            definite: true,
        };
        self.slots.insert(name.to_owned(), slot);
    }

    /// Any of `bindings` has certainly run (a proven guard).
    pub fn prove(&mut self, name: &str, bindings: &[BindingId]) {
        let slot = Slot {
            bindings: bindings.to_vec(),
            definite: true,
        };
        self.slots.insert(name.to_owned(), slot);
    }

    /// A declaration that may have run.
    pub fn may_define(&mut self, name: &str, binding: BindingId) {
        let slot = self.slots.entry(name.to_owned()).or_insert(Slot {
            bindings: Vec::new(),
            definite: false,
        });
        if !slot.bindings.contains(&binding) {
            slot.bindings.push(binding);
        }
    }

    /// Merge the state of another path that reaches the same point.
    pub fn join(&mut self, other: &Frame) {
        for (name, slot) in &mut self.slots {
            if !other.slots.contains_key(name) {
                slot.definite = false;
            }
        }
        for (name, theirs) in &other.slots {
            match self.slots.get_mut(name) {
                Some(slot) => {
                    slot.definite &= theirs.definite;
                    for binding in &theirs.bindings {
                        if !slot.bindings.contains(binding) {
                            slot.bindings.push(*binding);
                        }
                    }
                }
                None => {
                    let mut slot = theirs.clone();
                    slot.definite = false;
                    self.slots.insert(name.clone(), slot);
                }
            }
        }
    }

    /// Put back a binding the runtime restores after a `for` item or an
    /// `evaluate` result.
    pub fn restore(&mut self, name: &str, slot: Option<Slot>) {
        match slot {
            Some(slot) => self.slots.insert(name.to_owned(), slot),
            None => self.slots.remove(name),
        };
    }
}
