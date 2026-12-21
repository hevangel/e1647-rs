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

use crate::ast::{Declaration, DeclarationKind, Member, Span, TypeExpr};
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
    /// Member scope associated with a type declaration's binding.
    binding_scopes: BTreeMap<BindingId, ScopeId>,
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
            binding_scopes: BTreeMap::new(),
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

    /// Member scope attached to a type binding, if the model has one.
    pub fn scope_of_binding(&self, id: BindingId) -> Option<ScopeId> {
        self.binding_scopes.get(&id).copied()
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

impl ResolveModel {
    /// Build a shadow scope graph from parsed declarations. This is the
    /// TS-01 slice-2 cross-check entry point: it records the names that
    /// the current parser/checker already expose without changing any
    /// execution path.
    pub fn from_declarations(declarations: &[Declaration]) -> Self {
        let mut model = Self::new();
        for declaration in declarations {
            let binding_kind = match declaration.kind {
                DeclarationKind::Type | DeclarationKind::NumericType => BindingKind::Type,
                DeclarationKind::Interface | DeclarationKind::MethodType => BindingKind::Type,
                DeclarationKind::Annotation { .. } => BindingKind::Type,
                DeclarationKind::Struct | DeclarationKind::Unit => BindingKind::Type,
                DeclarationKind::Extend => BindingKind::Type,
            };
            let scope = model.push_scope(model.root(), ScopeKind::Type);
            let binding = model.declare(
                model.root(),
                Namespace::Type,
                binding_kind,
                &declaration.name,
                declaration.name_span,
                declaration.underlying.clone(),
            );
            model.binding_scopes.insert(binding, scope);
            for member in &declaration.members {
                declare_member(&mut model, scope, member);
            }
        }
        model
    }
}

fn declare_member(model: &mut ResolveModel, scope: ScopeId, member: &Member) {
    match member {
        Member::Field(field) => {
            model.declare(
                scope,
                Namespace::Value,
                if field.is_static {
                    BindingKind::Static
                } else {
                    BindingKind::Value
                },
                &field.name,
                field.name_span,
                Some(field.ty.clone()),
            );
        }
        Member::Method(method) => {
            model.declare(
                scope,
                Namespace::Method,
                BindingKind::Method,
                &method.name,
                method.name_span,
                method.return_type.clone(),
            );
        }
        Member::Event(event) => {
            model.declare(
                scope,
                Namespace::Value,
                BindingKind::Event,
                &event.name,
                event.name_span,
                None,
            );
        }
        Member::Port(port) => {
            model.declare(
                scope,
                Namespace::Value,
                BindingKind::Value,
                &port.name,
                port.name_span,
                None,
            );
        }
        Member::Enumeral(enumeral) => {
            model.declare(
                scope,
                Namespace::Value,
                BindingKind::Value,
                &enumeral.name,
                enumeral.name_span,
                None,
            );
        }
        Member::Define { name, span, .. } => {
            model.declare(
                scope,
                Namespace::Value,
                BindingKind::Value,
                name,
                *span,
                None,
            );
        }
        Member::When(when) => {
            let nested = model.push_scope(scope, ScopeKind::Type);
            for member in &when.members {
                declare_member(model, nested, member);
            }
        }
        _ => {}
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

    #[test]
    fn builds_shadow_scopes_from_parsed_declarations() {
        let parsed = crate::parser::parse(
            "struct counter { value: uint; static total: uint; bump(): uint is { return 1; }; };",
        );
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let model = ResolveModel::from_declarations(&parsed.declarations);
        let ty = model.resolve(model.root(), Namespace::Type, "counter");
        let Resolution::Resolved(ty_id) = ty else {
            panic!("counter type should resolve: {ty:?}");
        };
        let ty_scope = model
            .bindings()
            .find(|binding| binding.id == ty_id)
            .map(|binding| binding.declaring_scope)
            .expect("type binding");
        assert_eq!(ty_scope, model.root());
        let type_scope = model.scope_of_binding(ty_id).expect("type member scope");
        assert_eq!(model.scope_kind(type_scope), Some(ScopeKind::Type));
        assert!(matches!(
            model.resolve(type_scope, Namespace::Value, "value"),
            Resolution::Resolved(_)
        ));
        assert!(matches!(
            model.resolve(type_scope, Namespace::Method, "bump"),
            Resolution::Resolved(_)
        ));
        let static_binding = model
            .bindings()
            .find(|binding| binding.name == "total")
            .expect("static binding");
        assert_eq!(static_binding.kind, BindingKind::Static);
    }
}
