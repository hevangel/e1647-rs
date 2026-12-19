//! Shadow name-resolution model (TS-01, migration slice 1).
//!
//! This module is intentionally not wired into the parser, checker or
//! interpreter yet. It defines the stable binding/scope identity model
//! from `spec/NAME_RESOLUTION.md` so the cross-check tests can compare it
//! against the existing distributed lookups before any execution path
//! adopts it.
//!
//! Nothing here resolves e source by itself. Callers build a
//! [`ResolveModel`], declare bindings in scopes, and resolve references
//! against the scope graph. The result is explicit: resolved, ambiguous,
//! or unresolved.

use crate::ast::{Span, TypeExpr};
use std::collections::BTreeMap;

/// Stable identity of a declaration within one resolved program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BindingId(pub u32);

/// Stable identity of a lexical/type/module scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeId(pub u32);

/// Stable identity of a name reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReferenceId(pub u32);

/// The namespace a reference is resolved in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Namespace {
    Type,
    Value,
    Method,
}

/// The declaration category behind a binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingKind {
    Type,
    Value,
    Method,
    Event,
    Static,
    Template,
}

/// The kind of scope in the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeKind {
    Module,
    Type,
    Method,
    Block,
    Static,
}

/// One declaration in the shadow model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub id: BindingId,
    pub kind: BindingKind,
    pub namespace: Namespace,
    pub name: String,
    pub span: Span,
    pub declaring_scope: ScopeId,
    pub type_expr: Option<TypeExpr>,
}

/// One name-reference resolution attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub id: ReferenceId,
    pub name: String,
    pub span: Span,
    pub scope: ScopeId,
    pub namespace: Namespace,
    pub resolution: Resolution,
}

/// The explicit outcome of resolving a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    Resolved(BindingId),
    Ambiguous(Vec<BindingId>),
    Unresolved,
}

#[derive(Debug, Clone)]
struct Scope {
    parent: Option<ScopeId>,
    kind: ScopeKind,
    bindings: BTreeMap<(Namespace, String), Vec<BindingId>>,
}

/// The shadow scope graph and binding tables.
#[derive(Debug, Clone)]
pub struct ResolveModel {
    scopes: Vec<Scope>,
    bindings: Vec<Binding>,
    references: Vec<Reference>,
}

impl ResolveModel {
    /// Create a model with one module root scope.
    pub fn new() -> Self {
        Self {
            scopes: vec![Scope {
                parent: None,
                kind: ScopeKind::Module,
                bindings: BTreeMap::new(),
            }],
            bindings: Vec::new(),
            references: Vec::new(),
        }
    }

    pub fn root(&self) -> ScopeId {
        ScopeId(0)
    }

    pub fn push_scope(&mut self, parent: ScopeId, kind: ScopeKind) -> ScopeId {
        let id = ScopeId(self.scopes.len() as u32);
        self.scopes.push(Scope {
            parent: Some(parent),
            kind,
            bindings: BTreeMap::new(),
        });
        id
    }

    pub fn scope_kind(&self, scope: ScopeId) -> Option<ScopeKind> {
        self.scopes.get(scope.0 as usize).map(|scope| scope.kind)
    }

    /// Declare a binding in `scope`. Multiple declarations with the same
    /// namespace/name remain visible so resolution can report ambiguity.
    pub fn declare(
        &mut self,
        scope: ScopeId,
        namespace: Namespace,
        kind: BindingKind,
        name: impl Into<String>,
        span: Span,
        type_expr: Option<TypeExpr>,
    ) -> BindingId {
        let name = name.into();
        let id = BindingId(self.bindings.len() as u32);
        self.bindings.push(Binding {
            id,
            kind,
            namespace,
            name: name.clone(),
            span,
            declaring_scope: scope,
            type_expr,
        });
        self.scopes[scope.0 as usize]
            .bindings
            .entry((namespace, name))
            .or_default()
            .push(id);
        id
    }

    pub fn binding(&self, id: BindingId) -> Option<&Binding> {
        self.bindings.get(id.0 as usize)
    }

    /// Resolve a name from `scope` outward. A scope with multiple matching
    /// declarations is ambiguous; an inner scope shadows an outer one.
    pub fn resolve(&self, scope: ScopeId, namespace: Namespace, name: &str) -> Resolution {
        let mut current = Some(scope);
        while let Some(scope_id) = current {
            let scope = &self.scopes[scope_id.0 as usize];
            if let Some(candidates) = scope.bindings.get(&(namespace, name.to_owned())) {
                return match candidates.as_slice() {
                    [] => Resolution::Unresolved,
                    [only] => Resolution::Resolved(*only),
                    many => Resolution::Ambiguous(many.to_vec()),
                };
            }
            current = scope.parent;
        }
        Resolution::Unresolved
    }

    /// Record a reference and its resolution in the reference table.
    pub fn reference(
        &mut self,
        scope: ScopeId,
        namespace: Namespace,
        name: impl Into<String>,
        span: Span,
    ) -> ReferenceId {
        let name = name.into();
        let resolution = self.resolve(scope, namespace, &name);
        let id = ReferenceId(self.references.len() as u32);
        self.references.push(Reference {
            id,
            name,
            span,
            scope,
            namespace,
            resolution,
        });
        id
    }

    pub fn reference_result(&self, id: ReferenceId) -> Option<&Reference> {
        self.references.get(id.0 as usize)
    }

    pub fn bindings(&self) -> impl Iterator<Item = &Binding> {
        self.bindings.iter()
    }

    pub fn references(&self) -> impl Iterator<Item = &Reference> {
        self.references.iter()
    }
}

impl Default for ResolveModel {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Position;

    fn pos(column: usize) -> Position {
        Position {
            byte: column,
            line: 1,
            column,
        }
    }

    fn span(column: usize) -> Span {
        (pos(column), pos(column + 1))
    }

    #[test]
    fn inner_scope_shadows_outer_scope() {
        let mut model = ResolveModel::new();
        let outer = model.declare(
            model.root(),
            Namespace::Value,
            BindingKind::Value,
            "x",
            span(1),
            None,
        );
        let block = model.push_scope(model.root(), ScopeKind::Block);
        let inner = model.declare(
            block,
            Namespace::Value,
            BindingKind::Value,
            "x",
            span(2),
            None,
        );
        assert_eq!(
            model.resolve(block, Namespace::Value, "x"),
            Resolution::Resolved(inner)
        );
        assert_eq!(
            model.resolve(model.root(), Namespace::Value, "x"),
            Resolution::Resolved(outer)
        );
    }

    #[test]
    fn duplicate_names_are_ambiguous() {
        let mut model = ResolveModel::new();
        let a = model.declare(
            model.root(),
            Namespace::Type,
            BindingKind::Type,
            "pkt",
            span(1),
            None,
        );
        let b = model.declare(
            model.root(),
            Namespace::Type,
            BindingKind::Type,
            "pkt",
            span(2),
            None,
        );
        assert_eq!(
            model.resolve(model.root(), Namespace::Type, "pkt"),
            Resolution::Ambiguous(vec![a, b])
        );
    }

    #[test]
    fn namespaces_do_not_collide() {
        let mut model = ResolveModel::new();
        let ty = model.declare(
            model.root(),
            Namespace::Type,
            BindingKind::Type,
            "counter",
            span(1),
            None,
        );
        let value = model.declare(
            model.root(),
            Namespace::Value,
            BindingKind::Value,
            "counter",
            span(2),
            None,
        );
        assert_eq!(
            model.resolve(model.root(), Namespace::Type, "counter"),
            Resolution::Resolved(ty)
        );
        assert_eq!(
            model.resolve(model.root(), Namespace::Value, "counter"),
            Resolution::Resolved(value)
        );
    }

    #[test]
    fn references_record_resolution() {
        let mut model = ResolveModel::new();
        let method = model.push_scope(model.root(), ScopeKind::Method);
        let param = model.declare(
            method,
            Namespace::Value,
            BindingKind::Value,
            "p",
            span(3),
            None,
        );
        let reference = model.reference(method, Namespace::Value, "p", span(4));
        assert_eq!(
            model.reference_result(reference).map(|r| &r.resolution),
            Some(&Resolution::Resolved(param))
        );
        let missing = model.reference(method, Namespace::Value, "missing", span(5));
        assert_eq!(
            model.reference_result(missing).map(|r| &r.resolution),
            Some(&Resolution::Unresolved)
        );
    }
}
