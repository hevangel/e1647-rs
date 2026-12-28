//! Shadow name-resolution model (TS-01, migration slice 1).
//!
//! The model defines the stable binding/scope identity from
//! `spec/NAME_RESOLUTION.md`. The checker takes its declared-type universe
//! from it; the interpreter does not consume it yet, and cross-check tests
//! compare it against the remaining distributed lookups.
//!
//! Nothing here resolves e source by itself. Callers build a
//! [`ResolveModel`], declare bindings in scopes, and resolve references
//! against the scope graph. The result is explicit: resolved, ambiguous,
//! or unresolved.

use crate::ast::{
    Declaration, DeclarationKind, Expr, InSetExpr, Member, MethodDecl, Span, Stmt, TableElem,
    TypeExpr,
};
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
    /// Event members of a composed type (a separate namespace from fields).
    Event,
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
    Enumerand,
    /// A predefined name, keyword variable or capture (value uses).
    Predefined,
    /// A `define` constant (value uses).
    Define,
}

/// Where a type-namespace reference was written. Only type positions and
/// template names produce resolver-owned diagnostics; `like` and `extend`
/// targets keep their checker messages (interface and annotation cases).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeRefSite {
    /// A field, parameter, return, local, cover item or base-type position.
    Position,
    /// The name of a template instantiation (`name of (...)`).
    Template,
    /// A `like` clause base.
    Like,
    /// An `extend` target.
    ExtendTarget,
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct Scope {
    parent: Option<ScopeId>,
    kind: ScopeKind,
    bindings: BTreeMap<(Namespace, String), Vec<BindingId>>,
}

/// The shadow scope graph and binding tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolveModel {
    scopes: Vec<Scope>,
    bindings: Vec<Binding>,
    references: Vec<Reference>,
    /// Member scope associated with a type declaration's binding.
    binding_scopes: BTreeMap<BindingId, ScopeId>,
    /// `like` base link: derived type scope to base type scope.
    like_links: BTreeMap<ScopeId, ScopeId>,
    /// Module-wide enumerand index (bare names without a type context).
    enumerands: BTreeMap<String, Vec<BindingId>>,
    /// Method scopes by `(owning type scope, method name)`; each holds the
    /// parameters, and block scopes below it hold locals and loop bindings.
    method_scopes: BTreeMap<(ScopeId, String), Vec<ScopeId>>,
    /// Local-variable type annotations awaiting reference recording once
    /// every module-scope declaration is known.
    pending_local_types: Vec<(ScopeId, TypeExpr, usize)>,
    /// Expression uses awaiting resolution until every scope is complete.
    pending_uses: Vec<(PendingUse, usize)>,
    /// Declaration kind of each type scope (`type` vs `struct` and so on).
    scope_decl_kinds: BTreeMap<ScopeId, DeclarationKind>,
    /// Loaded files as module scopes (empty for a single-file build).
    modules: Vec<ModuleInfo>,
    /// The module whose declaration the build is currently walking.
    current_module: usize,
    /// Module of each reference, parallel to `references`.
    reference_modules: Vec<usize>,
    /// Non-default write sites of type references (absent: `Position`).
    type_ref_sites: BTreeMap<ReferenceId, TypeRefSite>,
    /// Name of the type declaration behind each type scope.
    type_scope_names: BTreeMap<ScopeId, String>,
    /// Module that declared each type binding.
    binding_modules: BTreeMap<BindingId, usize>,
    /// The nested scope of each `when` view, by owning scope and the
    /// view's start byte, so uses inside the view resolve in it.
    when_scopes: BTreeMap<(ScopeId, usize), ScopeId>,
    /// Name index over the composed types (one entry per type name, the
    /// first of that name), used by the interpreter's lookups without
    /// allocating a key.
    composed: BTreeMap<String, ComposedType>,
    /// Static registry entries by owner name.
    composed_statics: BTreeMap<String, StaticMembers>,
    /// Enumerands of the composed `type` declarations by name, one entry
    /// per declaring type in elaborated order, with the owning type.
    composed_enumerands: BTreeMap<String, Vec<(BindingId, String)>>,
    /// Enumerands of inline field enumerals (`f: [a, b]`) by name: the
    /// composed type and field position of the first field listing it.
    composed_inline_enumerands: BTreeMap<String, (usize, usize)>,
    /// The first composed type with a static method of each name.
    static_method_owners: BTreeMap<String, String>,
    /// Template declarations by name: the position of the first one in
    /// the declaration list the model was built from.
    templates: BTreeMap<String, usize>,
    /// Declaration positions, block members and modules (TS-12).
    declarations: declarations::DeclarationIndex,
    /// Composed types indexed while elaboration produces them (TS-12).
    pending: BTreeMap<String, declarations::PendingType>,
}

/// One composed type's binding, its position in the elaborated type list
/// and its members by namespace and name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ComposedType {
    binding: BindingId,
    index: usize,
    fields: MemberIndex,
    methods: MemberIndex,
    events: MemberIndex,
    ports: MemberIndex,
    /// Position of the first method of each name without an extension
    /// modifier.
    prototypes: BTreeMap<String, usize>,
    /// Enumerand name to binding and declaration-order position (empty
    /// unless this is a `type` declaration).
    enumerands: MemberIndex,
}

/// One owner's static registry entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct StaticMembers {
    fields: MemberIndex,
    methods: MemberIndex,
    events: MemberIndex,
    prototypes: BTreeMap<String, usize>,
}

/// Member name to its binding and position in the declaring list (the
/// first declaration of that name).
type MemberIndex = BTreeMap<String, (BindingId, usize)>;

/// One loaded file in the module graph: its direct imports (module
/// indices) and the type bindings it declares.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ModuleInfo {
    file: String,
    imports: Vec<usize>,
}

/// An identifier or `Type::member` use recorded while scopes were still
/// being built.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PendingUse {
    Scoped {
        scope: ScopeId,
        namespace: Namespace,
        name: String,
        span: Span,
        /// Method/block-scope bindings declared at or after this byte are
        /// not yet visible (a local is visible only after its declaration).
        cutoff: usize,
    },
    Static {
        type_name: String,
        member: String,
        span: Span,
    },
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
            like_links: BTreeMap::new(),
            enumerands: BTreeMap::new(),
            method_scopes: BTreeMap::new(),
            pending_local_types: Vec::new(),
            type_ref_sites: BTreeMap::new(),
            pending_uses: Vec::new(),
            scope_decl_kinds: BTreeMap::new(),
            modules: Vec::new(),
            current_module: 0,
            reference_modules: Vec::new(),
            binding_modules: BTreeMap::new(),
            type_scope_names: BTreeMap::new(),
            when_scopes: BTreeMap::new(),
            composed: BTreeMap::new(),
            composed_statics: BTreeMap::new(),
            composed_enumerands: BTreeMap::new(),
            composed_inline_enumerands: BTreeMap::new(),
            static_method_owners: BTreeMap::new(),
            templates: BTreeMap::new(),
            declarations: Default::default(),
            pending: BTreeMap::new(),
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
        self.reference_modules.push(self.current_module);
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
    /// Build the scope graph from parsed declarations in one pass.
    ///
    /// Base declarations enter the module scope first (so source order does
    /// not matter), `extend` blocks contribute their members to the base
    /// type's scope, `like` bases are linked for inherited member lookup,
    /// enumerands are indexed, and every type-position name in field types,
    /// method signatures and `like` clauses is recorded as a reference.
    pub fn from_declarations(declarations: &[Declaration]) -> Self {
        Self::build(declarations, &vec![0; declarations.len()], Vec::new())
    }

    /// Build from an import-loaded program: one module scope per loaded
    /// file, with its declarations and import edges. The type universe is
    /// still the merged one (as the checker sees it); the module layer
    /// adds per-file visibility queries such as
    /// [`Self::resolve_type_in_module`].
    pub fn from_loaded(loaded: &crate::imports::Loaded) -> Self {
        let mut decl_modules = vec![0; loaded.declarations.len()];
        for (index, module) in loaded.modules.iter().enumerate() {
            for slot in &mut decl_modules[module.declarations.clone()] {
                *slot = index;
            }
        }
        let index_of = |file: &str| loaded.modules.iter().position(|m| m.file == file);
        let modules = loaded
            .modules
            .iter()
            .map(|module| ModuleInfo {
                file: module.file.clone(),
                imports: module
                    .imports
                    .iter()
                    .filter_map(|file| index_of(file))
                    .collect(),
            })
            .collect();
        Self::build(&loaded.declarations, &decl_modules, modules)
    }

    fn build(
        declarations: &[Declaration],
        decl_modules: &[usize],
        modules: Vec<ModuleInfo>,
    ) -> Self {
        let mut model = Self::new();
        model.modules = modules;
        model.declarations = declarations::DeclarationIndex::build(declarations, decl_modules);
        let mut scopes: Vec<ScopeId> = Vec::with_capacity(declarations.len());
        // Slice 1: base declarations (module scope, order independent).
        for (position, (declaration, &module)) in declarations.iter().zip(decl_modules).enumerate()
        {
            model.current_module = module;
            if !declaration.template_params.is_empty() && declaration.template_extend.is_none() {
                let entry = model.templates.entry(declaration.name.clone());
                entry.or_insert(position);
            }
            let scope = if declaration.kind == DeclarationKind::Extend {
                // Resolved in slice 2 once every base type is declared.
                ScopeId(u32::MAX)
            } else {
                let scope = model.push_scope(model.root(), ScopeKind::Type);
                let kind = if declaration.template_params.is_empty() {
                    BindingKind::Type
                } else {
                    BindingKind::Template
                };
                let binding = model.declare(
                    model.root(),
                    Namespace::Type,
                    kind,
                    &declaration.name,
                    declaration.name_span,
                    declaration.underlying.clone(),
                );
                model.binding_scopes.insert(binding, scope);
                model.binding_modules.insert(binding, module);
                model
                    .type_scope_names
                    .insert(scope, declaration.name.clone());
                model.scope_decl_kinds.insert(scope, declaration.kind);
                scope
            };
            scopes.push(scope);
        }
        // Slice 2: extend targets, `like` links, members.
        for ((declaration, base_scope), &module) in
            declarations.iter().zip(&mut scopes).zip(decl_modules)
        {
            model.current_module = module;
            if declaration.kind == DeclarationKind::Extend {
                match model.resolve(model.root(), Namespace::Type, &declaration.name) {
                    Resolution::Resolved(id) => {
                        *base_scope = model.binding_scopes[&id];
                    }
                    Resolution::Ambiguous(ids) => {
                        *base_scope = model.binding_scopes[&ids[0]];
                    }
                    Resolution::Unresolved => {
                        // Detached scope keeps the members visible to
                        // reference recording; the extend target itself is
                        // an unresolved type reference.
                        *base_scope = model.push_scope(model.root(), ScopeKind::Type);
                    }
                }
                // `extend global` targets the predefined global struct
                // (LANG-06), which has no declaration to bind to.
                if declaration.name != "global" {
                    let id = model.reference(
                        model.root(),
                        Namespace::Type,
                        &declaration.name,
                        declaration.name_span,
                    );
                    model.type_ref_sites.insert(id, TypeRefSite::ExtendTarget);
                }
            }
            let scope = *base_scope;
            for param in &declaration.template_params {
                model.declare(
                    scope,
                    Namespace::Type,
                    BindingKind::Template,
                    &param.name,
                    param.name_span,
                    None,
                );
            }
            if let Some(like) = &declaration.like {
                let span = declaration.like_span.unwrap_or(declaration.name_span);
                let reference = model.reference(model.root(), Namespace::Type, like, span);
                model.type_ref_sites.insert(reference, TypeRefSite::Like);
                if let Some(Resolution::Resolved(base)) = model
                    .reference_result(reference)
                    .map(|r| r.resolution.clone())
                    && let Some(&base_scope) = model.binding_scopes.get(&base)
                    && base_scope != scope
                {
                    model.like_links.entry(scope).or_insert(base_scope);
                }
            }
            if let Some(TypeExpr::InlineEnum { names, span }) = &declaration.underlying {
                for name in names {
                    model.declare_enumerand(scope, name, *span);
                }
            }
            for member in &declaration.members {
                declare_member(&mut model, scope, member);
            }
        }
        // Slice 3: type-position references, now that scopes are complete.
        for (scope, ty, module) in std::mem::take(&mut model.pending_local_types) {
            model.current_module = module;
            reference_type(&mut model, scope, &ty);
        }
        for ((declaration, scope), &module) in declarations.iter().zip(&scopes).zip(decl_modules) {
            model.current_module = module;
            // `type n: other;` and `numeric_type n: impl_struct;` name a
            // base type (5.8.4); both are type-position references.
            if matches!(
                declaration.kind,
                DeclarationKind::Type | DeclarationKind::NumericType
            ) && let Some(underlying) = &declaration.underlying
            {
                reference_type(&mut model, *scope, underlying);
            }
            if let Some((low, high)) = &declaration.subtype_range {
                use_expr(&mut model, *scope, low, None);
                use_expr(&mut model, *scope, high, None);
            }
            for member in &declaration.members {
                reference_member_types(&mut model, *scope, member);
                use_member_exprs(&mut model, *scope, member);
            }
        }
        // Slice 4: expression uses, resolved against the finished graph.
        for (pending, module) in std::mem::take(&mut model.pending_uses) {
            model.current_module = module;
            match pending {
                PendingUse::Scoped {
                    scope,
                    namespace,
                    name,
                    span,
                    cutoff,
                } => {
                    let resolution = model.resolve_use(scope, namespace, &name, cutoff);
                    model.push_reference(scope, namespace, name, span, resolution);
                }
                PendingUse::Static {
                    type_name,
                    member,
                    span,
                } => {
                    let resolution =
                        match model.resolve_declared(&type_name, Namespace::Value, &member) {
                            Resolution::Unresolved => {
                                model.resolve_declared(&type_name, Namespace::Method, &member)
                            }
                            found => found,
                        };
                    model.push_reference(
                        model.root(),
                        Namespace::Value,
                        format!("{type_name}::{member}"),
                        span,
                        resolution,
                    );
                }
            }
        }
        model.current_module = 0;
        model
    }

    /// Number of loaded files modelled as modules (0 for a single-file
    /// build from [`Self::from_declarations`]).
    pub fn module_count(&self) -> usize {
        self.modules.len()
    }

    pub fn module_file(&self, module: usize) -> Option<&str> {
        self.modules.get(module).map(|m| m.file.as_str())
    }

    /// Direct imports of a module, as module indices.
    pub fn module_imports(&self, module: usize) -> &[usize] {
        self.modules.get(module).map_or(&[], |m| &m.imports)
    }

    /// The module itself followed by every module it imports directly or
    /// transitively, nearest first; terminates on import cycles.
    pub fn module_closure(&self, module: usize) -> Vec<usize> {
        let mut out = vec![module];
        let mut next = 0;
        while next < out.len() {
            for &import in self.module_imports(out[next]) {
                if !out.contains(&import) {
                    out.push(import);
                }
            }
            next += 1;
        }
        out
    }

    /// The module that declared a type binding.
    pub fn module_of_type(&self, binding: BindingId) -> Option<usize> {
        self.binding_modules.get(&binding).copied()
    }

    /// Resolve a type name as seen from `module`: the module's own
    /// declarations shadow imported ones; otherwise the nearest import
    /// level that declares it decides, and several declarations at that
    /// level are ambiguous. A file that does not import the declaring
    /// file does not see the type, even though the merged program does.
    pub fn resolve_type_in_module(&self, module: usize, name: &str) -> Resolution {
        let global = match self.resolve_type(name) {
            Resolution::Resolved(id) => vec![id],
            Resolution::Ambiguous(ids) => ids,
            Resolution::Unresolved => Vec::new(),
        };
        let mut level = vec![module];
        let mut seen = vec![module];
        while !level.is_empty() {
            let found: Vec<BindingId> = global
                .iter()
                .copied()
                .filter(|id| {
                    self.module_of_type(*id)
                        .is_some_and(|owner| level.contains(&owner))
                })
                .collect();
            match found.as_slice() {
                [] => {}
                [only] => return Resolution::Resolved(*only),
                _ => return Resolution::Ambiguous(found),
            }
            let mut next = Vec::new();
            for &m in &level {
                for &import in self.module_imports(m) {
                    if !seen.contains(&import) {
                        seen.push(import);
                        next.push(import);
                    }
                }
            }
            level = next;
        }
        Resolution::Unresolved
    }

    /// Type references that resolve in the merged universe but whose
    /// declaring file the referencing file does not import (directly or
    /// transitively): `(module, reference)`. Empty for a single-file build.
    pub fn type_visibility_gaps(&self) -> Vec<(usize, &Reference)> {
        if self.modules.is_empty() {
            return Vec::new();
        }
        self.references
            .iter()
            .zip(&self.reference_modules)
            .filter(|(r, _)| r.namespace == Namespace::Type)
            .filter_map(|(r, &module)| {
                let Resolution::Resolved(id) = r.resolution else {
                    return None;
                };
                let owner = self.module_of_type(id)?;
                (!self.module_closure(module).contains(&owner)).then_some((module, r))
            })
            .collect()
    }

    fn push_reference(
        &mut self,
        scope: ScopeId,
        namespace: Namespace,
        name: String,
        span: Span,
        resolution: Resolution,
    ) {
        let id = ReferenceId(self.references.len() as u32);
        self.references.push(Reference {
            id,
            name,
            span,
            scope,
            namespace,
            resolution,
        });
        self.reference_modules.push(self.current_module);
    }

    /// Resolve an expression use from `scope` outward with sequential
    /// local visibility: in method and block scopes only bindings declared
    /// before `cutoff` count, and the latest such redeclaration shadows
    /// earlier ones. Type scopes continue up their `like` chain. A value
    /// name that no scope declares falls back to the module-wide
    /// enumerand index, as a bare enumerand does.
    pub fn resolve_use(
        &self,
        scope: ScopeId,
        namespace: Namespace,
        name: &str,
        cutoff: usize,
    ) -> Resolution {
        let key = (namespace, name.to_owned());
        let mut current = Some(scope);
        while let Some(scope_id) = current {
            let data = &self.scopes[scope_id.0 as usize];
            match data.kind {
                ScopeKind::Method | ScopeKind::Block => {
                    let visible = data.bindings.get(&key).and_then(|ids| {
                        ids.iter()
                            .rfind(|id| self.bindings[id.0 as usize].span.0.byte < cutoff)
                    });
                    if let Some(id) = visible {
                        return Resolution::Resolved(*id);
                    }
                }
                _ => {
                    let mut at = scope_id;
                    let mut seen = std::collections::BTreeSet::new();
                    while seen.insert(at) {
                        if let Some(ids) = self.scopes[at.0 as usize].bindings.get(&key) {
                            return match ids.as_slice() {
                                [only] => Resolution::Resolved(*only),
                                many => Resolution::Ambiguous(many.to_vec()),
                            };
                        }
                        match self.like_links.get(&at) {
                            Some(&parent) => at = parent,
                            None => break,
                        }
                    }
                }
            }
            current = data.parent;
        }
        if namespace == Namespace::Value {
            return self.resolve_enumerand(name);
        }
        Resolution::Unresolved
    }

    /// Value and method uses in expressions that resolved to nothing and
    /// are not predefined: informational only, not a diagnostic (many
    /// bare names are routines, `it`/`me` forms or enumerands of a type
    /// known only from context).
    pub fn unresolved_use_references(&self) -> Vec<&Reference> {
        self.references
            .iter()
            .filter(|r| {
                r.namespace != Namespace::Type
                    && r.resolution == Resolution::Unresolved
                    && !r.name.contains("::")
            })
            .collect()
    }

    /// The repeated base declarations of module-scope types, in binding order.
    fn duplicate_type_ids(&self) -> Vec<BindingId> {
        let mut ids: Vec<BindingId> = self
            .duplicate_bindings()
            .into_iter()
            .filter(|(scope, namespace, _, _)| {
                *scope == self.root() && *namespace == Namespace::Type
            })
            .flat_map(|(_, _, _, ids)| ids.iter().skip(1).copied())
            .collect();
        ids.sort();
        ids
    }

    /// Declaration kind of a type binding (`type`, `struct`, `unit`, ...).
    pub fn declaration_kind(&self, id: BindingId) -> Option<DeclarationKind> {
        self.binding_scopes
            .get(&id)
            .and_then(|scope| self.scope_decl_kinds.get(scope))
            .copied()
    }

    fn declare_enumerand(&mut self, scope: ScopeId, name: &str, span: Span) -> BindingId {
        let id = self.declare(
            scope,
            Namespace::Value,
            BindingKind::Enumerand,
            name,
            span,
            None,
        );
        self.enumerands.entry(name.to_owned()).or_default().push(id);
        id
    }

    /// Names of every type-namespace binding in the module scope.
    pub fn declared_type_names(&self) -> std::collections::BTreeSet<String> {
        self.scopes[0]
            .bindings
            .keys()
            .filter(|(namespace, _)| *namespace == Namespace::Type)
            .map(|(_, name)| name.clone())
            .collect()
    }

    /// Whether a type name binds at module scope (resolved or ambiguous;
    /// duplicates are reported separately as `E0201`).
    pub fn is_type_declared(&self, name: &str) -> bool {
        self.resolve_type(name) != Resolution::Unresolved
    }

    /// Resolve a type name at module scope.
    pub fn resolve_type(&self, name: &str) -> Resolution {
        self.resolve(self.root(), Namespace::Type, name)
    }

    fn type_scope(&self, name: &str) -> Option<ScopeId> {
        match self.resolve_type(name) {
            Resolution::Resolved(id) => self.binding_scopes.get(&id).copied(),
            _ => None,
        }
    }

    /// Resolve `name` as declared in the named type itself (including its
    /// `extend` blocks), not in a `like` parent: the `Type::member` rule.
    pub fn resolve_declared(
        &self,
        type_name: &str,
        namespace: Namespace,
        name: &str,
    ) -> Resolution {
        let Some(scope) = self.type_scope(type_name) else {
            return Resolution::Unresolved;
        };
        self.scopes[scope.0 as usize]
            .bindings
            .get(&(namespace, name.to_owned()))
            .map_or(Resolution::Unresolved, |ids| match ids.as_slice() {
                [only] => Resolution::Resolved(*only),
                many => Resolution::Ambiguous(many.to_vec()),
            })
    }

    /// Resolve `name` in the named type, then up its `like` chain (nearest
    /// declaration wins). Cycles in `like` terminate as unresolved.
    pub fn resolve_member(&self, type_name: &str, namespace: Namespace, name: &str) -> Resolution {
        let Some(mut scope) = self.type_scope(type_name) else {
            return Resolution::Unresolved;
        };
        let mut seen = std::collections::BTreeSet::new();
        while seen.insert(scope) {
            if let Some(ids) = self.scopes[scope.0 as usize]
                .bindings
                .get(&(namespace, name.to_owned()))
            {
                return match ids.as_slice() {
                    [only] => Resolution::Resolved(*only),
                    many => Resolution::Ambiguous(many.to_vec()),
                };
            }
            match self.like_links.get(&scope) {
                Some(&parent) => scope = parent,
                None => break,
            }
        }
        Resolution::Unresolved
    }

    /// A model holding only the composed layer (see
    /// [`Self::adopt_composed`]), for callers without the declarations.
    pub fn from_composed_types(types: &[crate::elab::ElaboratedType]) -> Self {
        let mut model = Self::new();
        model.adopt_composed(types);
        model
    }

    /// Add the composed types to this model: the name index the type
    /// checker and the interpreter query ([`Self::composed_type_index`],
    /// [`Self::composed_member_index`], [`Self::enumerand_ordinal`]).
    ///
    /// A composed type or member keeps the [`BindingId`] of the
    /// declaration it came from, so inherited members, `when` views and
    /// template instances share their declaration's identity. Only names
    /// with no declaration binding (elaboration-synthesized types and
    /// members) get new bindings, in scopes that name lookup never visits.
    /// Declaration-layer queries are therefore unchanged by this call.
    pub fn adopt_composed(&mut self, types: &[crate::elab::ElaboratedType]) {
        self.note_composed_types(types);
        let declared = DeclaredSpans::collect(self);
        let origin = crate::lexer::Position {
            byte: 0,
            line: 1,
            column: 1,
        };
        for (type_index, ty) in types.iter().enumerate() {
            let scope = self.push_scope(self.root(), ScopeKind::Type);
            let binding = match self.type_candidates(&ty.name).first() {
                Some(&found) => found,
                None => self.declare(
                    scope,
                    Namespace::Type,
                    BindingKind::Type,
                    &ty.name,
                    (origin, origin),
                    None,
                ),
            };
            let own = self.binding_scopes.get(&binding).copied();
            let mut composed = ComposedType {
                binding,
                index: type_index,
                fields: MemberIndex::new(),
                methods: MemberIndex::new(),
                events: MemberIndex::new(),
                ports: MemberIndex::new(),
                prototypes: BTreeMap::new(),
                enumerands: MemberIndex::new(),
            };
            let adopt = |model: &mut Self,
                         namespace: Namespace,
                         kind: BindingKind,
                         name: &str,
                         span: Span,
                         type_expr: Option<&TypeExpr>| {
                declared.find(own, kind, name, span).unwrap_or_else(|| {
                    model.declare(scope, namespace, kind, name, span, type_expr.cloned())
                })
            };
            if ty.kind == DeclarationKind::Type {
                for (position, enumeral) in ty.enumerals.iter().enumerate() {
                    if composed.enumerands.contains_key(&enumeral.name) {
                        continue;
                    }
                    let id = adopt(
                        self,
                        Namespace::Value,
                        BindingKind::Enumerand,
                        &enumeral.name,
                        enumeral.name_span,
                        None,
                    );
                    composed
                        .enumerands
                        .insert(enumeral.name.clone(), (id, position));
                    self.composed_enumerands
                        .entry(enumeral.name.clone())
                        .or_default()
                        .push((id, ty.name.clone()));
                }
            }
            for (position, field) in ty.fields.iter().enumerate() {
                let id = adopt(
                    self,
                    Namespace::Value,
                    BindingKind::Value,
                    &field.name,
                    field.name_span,
                    Some(&field.ty),
                );
                let entry = composed.fields.entry(field.name.clone());
                entry.or_insert((id, position));
                if let TypeExpr::InlineEnum { names, .. } = &field.ty {
                    for name in names {
                        let entry = self.composed_inline_enumerands.entry(name.clone());
                        entry.or_insert((type_index, position));
                    }
                }
            }
            for (position, method) in ty.methods.iter().enumerate() {
                let id = adopt(
                    self,
                    Namespace::Method,
                    BindingKind::Method,
                    &method.name,
                    method.name_span,
                    None,
                );
                let entry = composed.methods.entry(method.name.clone());
                entry.or_insert((id, position));
                if method.is_static {
                    let entry = self.static_method_owners.entry(method.name.clone());
                    entry.or_insert_with(|| ty.name.clone());
                }
                if method.modifier.is_none() {
                    let entry = composed.prototypes.entry(method.name.clone());
                    entry.or_insert(position);
                }
            }
            for (position, event) in ty.events.iter().enumerate() {
                let id = adopt(
                    self,
                    Namespace::Event,
                    BindingKind::Event,
                    &event.name,
                    event.name_span,
                    None,
                );
                let entry = composed.events.entry(event.name.clone());
                entry.or_insert((id, position));
            }
            for (position, port) in ty.ports.iter().enumerate() {
                let id = adopt(
                    self,
                    Namespace::Value,
                    BindingKind::Value,
                    &port.name,
                    port.name_span,
                    None,
                );
                let entry = composed.ports.entry(port.name.clone());
                entry.or_insert((id, position));
            }
            self.composed.entry(ty.name.clone()).or_insert(composed);
        }
    }

    /// Add the static registries to the composed layer: each type's static
    /// fields, methods and events, indexed apart from instance members and keeping
    /// their declaration bindings.
    pub fn declare_composed_statics(
        &mut self,
        fields: &BTreeMap<String, Vec<crate::ast::Field>>,
        methods: &BTreeMap<String, Vec<MethodDecl>>,
        events: &BTreeMap<String, Vec<crate::ast::EventDecl>>,
    ) {
        let declared = DeclaredSpans::collect(self);
        let owners: std::collections::BTreeSet<&String> = fields
            .keys()
            .chain(methods.keys())
            .chain(events.keys())
            .collect();
        for owner in owners {
            let scope = self.push_scope(self.root(), ScopeKind::Static);
            let own = self.type_scope(owner);
            for (position, field) in fields.get(owner).into_iter().flatten().enumerate() {
                let found = declared.find(own, BindingKind::Static, &field.name, field.name_span);
                let id = found.unwrap_or_else(|| {
                    self.declare(
                        scope,
                        Namespace::Value,
                        BindingKind::Static,
                        &field.name,
                        field.name_span,
                        Some(field.ty.clone()),
                    )
                });
                let statics = self.composed_statics.entry(owner.clone()).or_default();
                let entry = statics.fields.entry(field.name.clone());
                entry.or_insert((id, position));
            }
            for (position, method) in methods.get(owner).into_iter().flatten().enumerate() {
                // Static methods are declared as methods in their type.
                let found = declared.find(own, BindingKind::Method, &method.name, method.name_span);
                let id = found.unwrap_or_else(|| {
                    self.declare(
                        scope,
                        Namespace::Method,
                        BindingKind::Static,
                        &method.name,
                        method.name_span,
                        None,
                    )
                });
                let statics = self.composed_statics.entry(owner.clone()).or_default();
                let entry = statics.methods.entry(method.name.clone());
                entry.or_insert((id, position));
                if method.modifier.is_none() {
                    let entry = statics.prototypes.entry(method.name.clone());
                    entry.or_insert(position);
                }
            }
            for (position, event) in events.get(owner).into_iter().flatten().enumerate() {
                let found = declared.find(own, BindingKind::Event, &event.name, event.name_span);
                let id = found.unwrap_or_else(|| {
                    self.declare(
                        scope,
                        Namespace::Event,
                        BindingKind::Event,
                        &event.name,
                        event.name_span,
                        None,
                    )
                });
                let statics = self.composed_statics.entry(owner.clone()).or_default();
                let entry = statics.events.entry(event.name.clone());
                entry.or_insert((id, position));
            }
        }
    }

    /// The binding of a composed member (the first of that name), the
    /// identity shared with the declaration it came from.
    pub fn composed_member_binding(
        &self,
        type_name: &str,
        namespace: Namespace,
        name: &str,
    ) -> Option<BindingId> {
        Some(self.composed_member(type_name, namespace, name)?.0)
    }

    fn composed_member(
        &self,
        type_name: &str,
        namespace: Namespace,
        name: &str,
    ) -> Option<(BindingId, usize)> {
        let composed = self.composed.get(type_name)?;
        let members = match namespace {
            Namespace::Value => &composed.fields,
            Namespace::Method => &composed.methods,
            Namespace::Event => &composed.events,
            Namespace::Type => return None,
        };
        members.get(name).copied()
    }

    /// Position of the first port named `name` in the `ports` list of the
    /// first composed type `type_name`. Ports are indexed apart from
    /// fields.
    pub fn composed_port_index(&self, type_name: &str, name: &str) -> Option<usize> {
        Some(self.composed.get(type_name)?.ports.get(name)?.1)
    }

    /// Index (in the elaborated type list) of the first composed type
    /// named `name`.
    pub fn composed_type_index(&self, name: &str) -> Option<usize> {
        Some(self.composed.get(name)?.index)
    }

    /// The type binding of the first composed type named `name`.
    pub fn composed_type_binding(&self, name: &str) -> Option<BindingId> {
        Some(self.composed.get(name)?.binding)
    }

    /// Index of the first member named `name` in the given namespace of
    /// the first composed type `type_name`: a position in that type's
    /// `fields` (value), `methods` (method) or `events` (event) list.
    /// Members are looked up in the named type only; inherited members
    /// are already folded into the composed lists.
    pub fn composed_member_index(
        &self,
        type_name: &str,
        namespace: Namespace,
        name: &str,
    ) -> Option<usize> {
        Some(self.composed_member(type_name, namespace, name)?.1)
    }

    /// Position of the static member `name` declared by `type_name` itself
    /// in its static field (value), method or event registry.
    pub fn composed_static_index(
        &self,
        type_name: &str,
        namespace: Namespace,
        name: &str,
    ) -> Option<usize> {
        let statics = self.composed_statics.get(type_name)?;
        let members = match namespace {
            Namespace::Value => &statics.fields,
            Namespace::Method => &statics.methods,
            Namespace::Event => &statics.events,
            Namespace::Type => return None,
        };
        Some(members.get(name)?.1)
    }

    /// The first composed field whose inline enumeral list holds `name`,
    /// as `(type position, field position)`.
    pub fn inline_enumerand_field(&self, name: &str) -> Option<(usize, usize)> {
        self.composed_inline_enumerands.get(name).copied()
    }

    /// Whether a template is declared under this name.
    pub fn is_template(&self, name: &str) -> bool {
        self.templates.contains_key(name)
    }

    /// The binding of the static field `name` declared by `type_name`.
    pub fn composed_static_binding(&self, type_name: &str, name: &str) -> Option<BindingId> {
        Some(self.composed_statics.get(type_name)?.fields.get(name)?.0)
    }

    /// The binding of the static method `name` declared by `type_name`.
    pub fn composed_static_method_binding(&self, type_name: &str, name: &str) -> Option<BindingId> {
        Some(self.composed_statics.get(type_name)?.methods.get(name)?.0)
    }

    /// The binding of the static event `name` declared by `type_name`.
    pub fn composed_static_event_binding(&self, type_name: &str, name: &str) -> Option<BindingId> {
        Some(self.composed_statics.get(type_name)?.events.get(name)?.0)
    }

    /// The binding of the port `name` of the composed type.
    pub fn composed_port_binding(&self, type_name: &str, name: &str) -> Option<BindingId> {
        Some(self.composed.get(type_name)?.ports.get(name)?.0)
    }

    /// Every composed `type` enumerand binding of `name`, in elaborated
    /// order.
    pub fn composed_enumerand_bindings(&self, name: &str) -> Vec<BindingId> {
        self.composed_enumerands
            .get(name)
            .into_iter()
            .flatten()
            .map(|(id, _)| *id)
            .collect()
    }

    /// The type that declares an enumerand binding.
    pub fn enumerand_owner(&self, id: BindingId) -> Option<&str> {
        let binding = self.binding(id)?;
        if binding.kind != BindingKind::Enumerand {
            return None;
        }
        self.type_scope_names
            .get(&binding.declaring_scope)
            .map(String::as_str)
    }

    /// The composed `type` a bare enumerand names when nothing supplies a
    /// type: `None` when no type declares it or several do, so no caller
    /// picks one of several silently.
    pub fn enumerand_type_name(&self, name: &str) -> Option<&str> {
        match self.composed_enumerands.get(name)?.as_slice() {
            [(_, owner)] => Some(owner),
            _ => None,
        }
    }

    /// The composed `type` a bare enumerand binds to where `expected` is the
    /// type the context asks for: that type when it declares the name,
    /// otherwise the first declaring type (positions with no context are
    /// reported as `E0741` by the type pass).
    pub fn bind_enumerand(&self, name: &str, expected: Option<&str>) -> Option<&str> {
        let owners = self.composed_enumerands.get(name)?;
        expected
            .and_then(|wanted| owners.iter().find(|(_, owner)| owner == wanted))
            .or_else(|| owners.first())
            .map(|(_, owner)| owner.as_str())
    }

    /// Whether several composed `type`s declare this enumerand.
    pub fn is_enumerand_ambiguous(&self, name: &str) -> bool {
        self.composed_enumerands
            .get(name)
            .is_some_and(|owners| owners.len() > 1)
    }

    /// Whether the named composed `type` declares at least one enumerand.
    pub fn is_enumeral_type(&self, name: &str) -> bool {
        self.composed
            .get(name)
            .is_some_and(|composed| !composed.enumerands.is_empty())
    }

    /// Every enumerand name declared anywhere in the module.
    pub fn enumerand_names(&self) -> std::collections::BTreeSet<&str> {
        self.enumerands.keys().map(String::as_str).collect()
    }

    /// Every enumerand name the composed `type`s declare.
    pub fn composed_enumerand_names(&self) -> impl Iterator<Item = &str> {
        self.composed_enumerands.keys().map(String::as_str)
    }

    /// The composed `type`s declaring this enumerand, in elaborated order.
    pub fn composed_enumerand_owners<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a str> {
        self.composed_enumerands
            .get(name)
            .into_iter()
            .flatten()
            .map(|(_, owner)| owner.as_str())
    }

    /// Resolve a bare enumerand with no type context: unique across the
    /// module, ambiguous when several types declare it, else unresolved.
    pub fn resolve_enumerand(&self, name: &str) -> Resolution {
        match self.enumerands.get(name).map(Vec::as_slice) {
            None | Some([]) => Resolution::Unresolved,
            Some([only]) => Resolution::Resolved(*only),
            Some(many) => Resolution::Ambiguous(many.to_vec()),
        }
    }

    /// Resolve an enumerand written in the context of a known type.
    pub fn resolve_enumerand_in(&self, type_name: &str, name: &str) -> Resolution {
        match self.resolve_declared(type_name, Namespace::Value, name) {
            Resolution::Resolved(id)
                if self.binding(id).map(|b| b.kind) == Some(BindingKind::Enumerand) =>
            {
                Resolution::Resolved(id)
            }
            _ => Resolution::Unresolved,
        }
    }

    /// The template `name` (8.2) among `declarations`, which must be the
    /// list this model was built from. Template extensions are not
    /// templates.
    pub fn template_declaration<'d>(
        &self,
        declarations: &'d [Declaration],
        name: &str,
    ) -> Option<&'d Declaration> {
        declarations.get(*self.templates.get(name)?)
    }

    /// Every type-namespace binding with this name at module scope, in
    /// declaration order (one entry unless `E0201` applies).
    fn type_candidates(&self, name: &str) -> Vec<BindingId> {
        match self.resolve_type(name) {
            Resolution::Resolved(id) => vec![id],
            Resolution::Ambiguous(ids) => ids,
            Resolution::Unresolved => Vec::new(),
        }
    }

    /// Whether some declaration named `name` has a kind accepted by
    /// `accept` (the elaborator's `struct`/`unit` category checks).
    pub fn type_declared_as(&self, name: &str, accept: impl Fn(DeclarationKind) -> bool) -> bool {
        self.type_candidates(name)
            .into_iter()
            .any(|id| self.declaration_kind(id).is_some_and(&accept))
    }

    /// The underlying representation of the first `type` declaration
    /// named `name` (clause 5's record-only `type n: <type>` form).
    pub fn type_underlying(&self, name: &str) -> Option<&TypeExpr> {
        let id = self
            .type_candidates(name)
            .into_iter()
            .find(|id| self.declaration_kind(*id) == Some(DeclarationKind::Type))?;
        self.binding(id)?.type_expr.as_ref()
    }

    /// Whether some `type` declaration named `name` declares at least one
    /// enumerand (its own or through an `extend`).
    pub fn type_is_enumerated(&self, name: &str) -> bool {
        self.type_candidates(name).into_iter().any(|id| {
            self.declaration_kind(id) == Some(DeclarationKind::Type)
                && self.binding_scopes.get(&id).is_some_and(|scope| {
                    self.bindings
                        .iter()
                        .any(|b| b.kind == BindingKind::Enumerand && b.declaring_scope == *scope)
                })
        })
    }

    /// Whether some type named `name` declares the enumerand `word` itself
    /// (not through a `like` parent).
    pub fn type_has_enumerand(&self, name: &str, word: &str) -> bool {
        if let Some(composed) = self.composed.get(name) {
            return composed.enumerands.contains_key(word);
        }
        self.type_candidates(name).into_iter().any(|id| {
            self.binding_scopes.get(&id).is_some_and(|scope| {
                self.scopes[scope.0 as usize]
                    .bindings
                    .get(&(Namespace::Value, word.to_owned()))
                    .is_some_and(|ids| {
                        ids.iter().any(|candidate| {
                            self.binding(*candidate)
                                .is_some_and(|b| b.kind == BindingKind::Enumerand)
                        })
                    })
            })
        })
    }

    /// The declaration-order position of an enumerand within the first
    /// composed `type` named `type_name`, the numbering the runtime's set
    /// model uses (composed layer only).
    pub fn enumerand_ordinal(&self, type_name: &str, name: &str) -> Option<usize> {
        Some(self.composed.get(type_name)?.enumerands.get(name)?.1)
    }

    /// The first composed type whose method list holds a static method
    /// `name`, for the "call it as `Type::name`" hint.
    pub fn first_static_method_owner(&self, name: &str) -> Option<&str> {
        self.static_method_owners.get(name).map(String::as_str)
    }

    /// Position, in the composed type `type_name`'s method list, of the
    /// first method `name` declared without an extension modifier.
    pub fn composed_prototype_index(&self, type_name: &str, name: &str) -> Option<usize> {
        self.composed.get(type_name)?.prototypes.get(name).copied()
    }

    /// [`Self::composed_prototype_index`] for `owner`'s static methods.
    pub fn static_prototype_index(&self, owner: &str, name: &str) -> Option<usize> {
        self.composed_statics
            .get(owner)?
            .prototypes
            .get(name)
            .copied()
    }

    /// Method scopes declared for `method` in the named type itself
    /// (several when `is also`/`is first` extensions each add a body).
    pub fn method_scopes(&self, type_name: &str, method: &str) -> Vec<ScopeId> {
        self.type_scope(type_name)
            .and_then(|scope| self.method_scopes.get(&(scope, method.to_owned())))
            .cloned()
            .unwrap_or_default()
    }

    /// Direct block-scope children of `scope`, in declaration order.
    pub fn child_scopes(&self, scope: ScopeId) -> Vec<ScopeId> {
        self.scopes
            .iter()
            .enumerate()
            .filter(|(_, s)| s.parent == Some(scope))
            .map(|(index, _)| ScopeId(index as u32))
            .collect()
    }

    /// Type-position references that resolved to nothing and are not
    /// predefined types: the resolver's view of the unknown-type error.
    pub fn unresolved_type_references(&self) -> Vec<&Reference> {
        self.references
            .iter()
            .filter(|r| {
                r.namespace == Namespace::Type
                    && r.resolution == Resolution::Unresolved
                    && !crate::builtins::is_builtin_type(&r.name)
                    && !crate::builtins::is_builtin_base(&r.name)
                    && !crate::builtins::is_builtin_unit(&r.name)
                    && !crate::builtins::EXTENDABLE_BASES.contains(&r.name.as_str())
            })
            .collect()
    }

    /// Where the type reference was written.
    pub fn type_ref_site(&self, id: ReferenceId) -> TypeRefSite {
        self.type_ref_sites
            .get(&id)
            .copied()
            .unwrap_or(TypeRefSite::Position)
    }

    /// The unknown-type and unknown-template diagnostics (`E0203`) for
    /// type positions and template instantiations, with the messages the
    /// checker has always used. `like` and `extend` targets are left to
    /// the checker, whose interface and annotation cases differ.
    pub fn unknown_type_diagnostics(&self) -> Vec<crate::diagnostic::Diagnostic> {
        use crate::diagnostic::Diagnostic;
        self.references
            .iter()
            .filter(|r| r.namespace == Namespace::Type && r.resolution == Resolution::Unresolved)
            .filter_map(|r| {
                let message = match self.type_ref_site(r.id) {
                    TypeRefSite::Position if !crate::builtins::is_builtin_type(&r.name) => {
                        format!("unknown type '{}'", r.name)
                    }
                    TypeRefSite::Template => format!("unknown template '{}'", r.name),
                    _ => return None,
                };
                Some(Diagnostic::new("E0203", message, r.span.0, r.span.1))
            })
            .collect()
    }

    /// `E0201` for every base declaration that repeats an earlier module
    /// scope type name, in binding order. This is the resolver's report of
    /// an ambiguous module-scope type; `extend` blocks are not bindings,
    /// so legal repeated extensions never appear.
    pub fn duplicate_type_diagnostics(&self) -> Vec<crate::diagnostic::Diagnostic> {
        self.duplicate_type_ids()
            .into_iter()
            .filter_map(|id| self.binding(id))
            .map(|binding| {
                crate::diagnostic::Diagnostic::new(
                    "E0201",
                    format!("duplicate declaration '{}'", binding.name),
                    binding.span.0,
                    binding.span.1,
                )
            })
            .collect()
    }

    /// Names declared more than once in one scope and namespace, as
    /// `(scope kind, namespace, name, candidates)`. `extend` blocks add to
    /// the base scope, so a member repeated across them shows up here;
    /// method extensions (`is also`/`is first`) are the caller's concern.
    pub fn duplicate_bindings(&self) -> Vec<(ScopeId, Namespace, &str, &[BindingId])> {
        let mut out = Vec::new();
        for (index, scope) in self.scopes.iter().enumerate() {
            for ((namespace, name), ids) in &scope.bindings {
                if ids.len() > 1 {
                    out.push((
                        ScopeId(index as u32),
                        *namespace,
                        name.as_str(),
                        ids.as_slice(),
                    ));
                }
            }
        }
        out
    }
}

fn reference_type(model: &mut ResolveModel, scope: ScopeId, ty: &TypeExpr) {
    match ty {
        TypeExpr::Named { name, span } => {
            model.reference(scope, Namespace::Type, name, *span);
        }
        TypeExpr::List { element, .. } => reference_type(model, scope, element),
        TypeExpr::WhenQualified { base, .. } => reference_type(model, scope, base),
        TypeExpr::TemplateRef { name, args, span } => {
            let id = model.reference(scope, Namespace::Type, name, *span);
            model.type_ref_sites.insert(id, TypeRefSite::Template);
            for arg in args {
                reference_type(model, scope, arg);
            }
        }
        // `typeof(exp)` / `typeof_item(exp)` (5.9): the argument is an
        // ordinary expression whose names resolve in the declaring scope.
        TypeExpr::TypeOf { expr, .. } | TypeExpr::TypeOfItem { expr, .. } => {
            use_expr(model, scope, expr, None);
        }
        _ => {}
    }
}

/// Record the expression uses of members whose bodies are not statement
/// blocks: `keep` constraints, coverage groups (event, item types and
/// sampled expressions) and `expect`/`assume` rules (their operand
/// expressions and `else` failure actions). `bind` constraints name HDL
/// paths, not program names, so they are skipped. A `when` view's own
/// members live in a nested scope and are not recorded here.
fn use_member_exprs(model: &mut ResolveModel, scope: ScopeId, member: &Member) {
    match member {
        Member::Field(field) => {
            if let Some(init) = &field.init {
                use_expr(model, scope, init, None);
            }
        }
        Member::Define {
            value: Some(value), ..
        } => use_expr(model, scope, value, None),
        Member::Constraint(constraint) if !constraint.is_bind => {
            use_expr(model, scope, &constraint.expr, None);
        }
        Member::Cover(group) => {
            use_expr(model, scope, &group.event, None);
            for item in &group.items {
                if let Some(ty) = &item.ty {
                    reference_type(model, scope, ty);
                }
                if let Some(expr) = &item.expr {
                    use_expr(model, scope, expr, None);
                }
            }
        }
        Member::Expect(rule) => {
            use_temporal(model, scope, &rule.te, rule.span);
            for body in rule.te.exec_bodies() {
                let block = model.push_scope(scope, ScopeKind::Method);
                declare_block(model, block, body);
            }
            let block = model.push_scope(scope, ScopeKind::Method);
            declare_block(model, block, &rule.else_body);
        }
        Member::Event(event) => {
            for item in event.trigger.iter().flat_map(|trigger| &trigger.items) {
                use_event_path(model, scope, &item.path, event.span);
                if let Some(condition) = &item.condition {
                    use_expr(model, scope, condition, None);
                }
            }
        }
        Member::On(on) if on.type_qualified.is_none() => {
            use_event_path(model, scope, &on.path, on.span);
        }
        Member::When(when)
            if let Some(&nested) = model.when_scopes.get(&(scope, when.span.0.byte)) =>
        {
            for member in &when.members {
                use_member_exprs(model, nested, member);
            }
        }
        _ => {}
    }
}

/// The value expressions inside a temporal expression. Event
/// paths are uses of event names (see [`use_event_path`]); unknown forms
/// are skipped. `span` is the enclosing declaration or statement.
fn use_temporal(
    model: &mut ResolveModel,
    scope: ScopeId,
    te: &crate::ast::TemporalExpr,
    span: Span,
) {
    use crate::ast::TemporalExpr as T;
    match te {
        T::EventRef { path } => use_event_path(model, scope, path, span),
        T::True { expr } | T::EdgeSample { expr, .. } => use_expr(model, scope, expr, None),
        T::IndexedEventRef { target } => use_expr(model, scope, target, None),
        T::Sequence { items } => {
            for item in items {
                use_temporal(model, scope, item, span);
            }
        }
        T::Yield { lhs, rhs } => {
            use_temporal(model, scope, lhs, span);
            use_temporal(model, scope, rhs, span);
        }
        T::And(a, b) | T::Or(a, b) => {
            use_temporal(model, scope, a, span);
            use_temporal(model, scope, b, span);
        }
        T::Not(inner)
        | T::Fail(inner)
        | T::Eventually(inner)
        | T::Group(inner)
        | T::Detach(inner) => {
            use_temporal(model, scope, inner, span);
        }
        T::Exec { te, .. } => use_temporal(model, scope, te, span),
        T::Repeat { low, high, te, .. } => {
            for bound in [low, high].into_iter().flatten() {
                use_expr(model, scope, bound, None);
            }
            use_temporal(model, scope, te, span);
        }
        T::Sampled { te, event } => {
            use_temporal(model, scope, te, span);
            use_temporal(model, scope, event, span);
        }
        _ => {}
    }
}

/// A temporal event path: a bare name is a use of an event (or other
/// value) name in scope, `Type::event` is a qualified use, and a dotted
/// path records its root; later segments belong to the receiver's type and
/// are not resolved here. HDL (`$`) paths and the `sys`/`global` roots are
/// not scope names.
fn use_event_path(model: &mut ResolveModel, scope: ScopeId, path: &[String], span: Span) {
    let Some(root) = path.first() else {
        return;
    };
    if root.ends_with('$') || matches!(root.as_str(), "sys" | "global") {
        return;
    }
    if let Some((type_name, member)) = root.split_once("::") {
        model.pending_uses.push((
            PendingUse::Static {
                type_name: type_name.to_owned(),
                member: member.to_owned(),
                span,
            },
            model.current_module,
        ));
    } else {
        use_ident(model, scope, Namespace::Value, root, span, None);
    }
}

fn reference_member_types(model: &mut ResolveModel, scope: ScopeId, member: &Member) {
    match member {
        Member::Field(field) => reference_type(model, scope, &field.ty),
        Member::Method(method) => {
            for param in &method.params {
                if let Some(ty) = &param.ty {
                    reference_type(model, scope, ty);
                }
            }
            if let Some(ty) = &method.return_type {
                reference_type(model, scope, ty);
            }
        }
        Member::When(when) => {
            for member in &when.members {
                reference_member_types(model, scope, member);
            }
        }
        _ => {}
    }
}

/// Build the method scope: parameters, then locals and loop variables in
/// nested block scopes. A local declared in a block is visible to the
/// statements after it in that block and below, and shadows parameters,
/// outer locals and members of the owning type.
fn declare_method_scope(model: &mut ResolveModel, owner: ScopeId, method: &MethodDecl) {
    let scope = model.push_scope(owner, ScopeKind::Method);
    model
        .method_scopes
        .entry((owner, method.name.clone()))
        .or_default()
        .push(scope);
    for param in &method.params {
        model.declare(
            scope,
            Namespace::Value,
            BindingKind::Value,
            &param.name,
            param.name_span,
            param.ty.clone(),
        );
    }
    declare_block(model, scope, &method.body);
}

fn declare_local(
    model: &mut ResolveModel,
    scope: ScopeId,
    name: &str,
    span: Span,
    ty: Option<&TypeExpr>,
) {
    model.declare(
        scope,
        Namespace::Value,
        BindingKind::Value,
        name,
        span,
        ty.cloned(),
    );
}

fn use_ident(
    model: &mut ResolveModel,
    scope: ScopeId,
    namespace: Namespace,
    name: &str,
    span: Span,
    cutoff: Option<usize>,
) {
    if matches!(name, "me" | "self" | "null") {
        return;
    }
    model.pending_uses.push((
        PendingUse::Scoped {
            scope,
            namespace,
            name: name.to_owned(),
            span,
            cutoff: cutoff.unwrap_or(span.0.byte),
        },
        model.current_module,
    ));
}

fn use_set(model: &mut ResolveModel, scope: ScopeId, set: &InSetExpr, cutoff: Option<usize>) {
    for expr in set.sub_exprs() {
        use_expr(model, scope, expr, cutoff);
    }
}

/// Record the identifier and `Type::member` uses in `expr`. A member name
/// after `.` needs the receiver's type, so only the receiver is recorded.
/// `cutoff` overrides the visibility position of local bindings (used so
/// a declaration's own initializer does not see the declared name).
fn use_expr(model: &mut ResolveModel, scope: ScopeId, expr: &Expr, cutoff: Option<usize>) {
    match expr {
        Expr::Ident { name, span } => {
            use_ident(model, scope, Namespace::Value, name, *span, cutoff);
        }
        Expr::MemberAccess { object, .. } => use_expr(model, scope, object, cutoff),
        Expr::Call { callee, args, .. } => {
            match &**callee {
                Expr::Ident { name, span } => {
                    use_ident(model, scope, Namespace::Method, name, *span, cutoff);
                }
                other => use_expr(model, scope, other, cutoff),
            }
            for arg in args {
                use_expr(model, scope, arg, cutoff);
            }
        }
        Expr::Index { base, index, .. } => {
            use_expr(model, scope, base, cutoff);
            use_expr(model, scope, index, cutoff);
        }
        Expr::Binary { lhs, rhs, .. } => {
            use_expr(model, scope, lhs, cutoff);
            use_expr(model, scope, rhs, cutoff);
        }
        Expr::Unary { expr, .. } | Expr::Paren { expr, .. } => {
            use_expr(model, scope, expr, cutoff);
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => {
            use_expr(model, scope, cond, cutoff);
            use_expr(model, scope, then_expr, cutoff);
            use_expr(model, scope, else_expr, cutoff);
        }
        Expr::New { inits, .. } => {
            // The assignment targets name fields of the new instance, so
            // only the right-hand sides are uses in this scope.
            for init in inits {
                if let Stmt::Assign { value, .. } = init {
                    use_expr(model, scope, value, cutoff);
                }
            }
        }
        Expr::Select { arms, .. } => {
            for arm in arms {
                use_expr(model, scope, &arm.weight, cutoff);
            }
        }
        Expr::CastAs { expr, .. } => use_expr(model, scope, expr, cutoff),
        Expr::BitSlice {
            base, high, low, ..
        } => {
            use_expr(model, scope, base, cutoff);
            use_expr(model, scope, high, cutoff);
            use_expr(model, scope, low, cutoff);
        }
        Expr::InSet { element, set, .. } => {
            use_expr(model, scope, element, cutoff);
            use_set(model, scope, set, cutoff);
        }
        Expr::ListConcat { items, .. } | Expr::BitConcat { items, .. } => {
            for item in items {
                use_expr(model, scope, item, cutoff);
            }
        }
        Expr::IsA {
            expr,
            binding,
            span,
            ..
        } => {
            use_expr(model, scope, expr, cutoff);
            // The `(name)` binding is visible to the code after the test.
            if let Some(name) = binding {
                declare_local(model, scope, name, *span, None);
            }
        }
        Expr::InTable { tuple, rows, .. } => {
            for expr in tuple {
                use_expr(model, scope, expr, cutoff);
            }
            for row in rows {
                for elem in row {
                    match elem {
                        TableElem::Scalar(expr) => use_expr(model, scope, expr, cutoff),
                        TableElem::Set(set) => use_set(model, scope, set, cutoff),
                        TableElem::TypeSet { .. } => {}
                    }
                }
            }
        }
        Expr::Evaluate {
            var, body, span, ..
        } => {
            let block = model.push_scope(scope, ScopeKind::Block);
            declare_local(model, block, var.as_deref().unwrap_or("value"), *span, None);
            declare_block(model, block, body);
        }
        Expr::QualifiedField { base, .. } => use_expr(model, scope, base, cutoff),
        Expr::SetLiteral { items, .. } => use_set(model, scope, items, cutoff),
        Expr::StaticAccess {
            type_name,
            member,
            member_span,
            ..
        } => {
            model.pending_uses.push((
                PendingUse::Static {
                    type_name: type_name.clone(),
                    member: member.clone(),
                    span: *member_span,
                },
                model.current_module,
            ));
        }
        Expr::ChosenFrom { target, list, .. } => {
            use_expr(model, scope, target, cutoff);
            use_expr(model, scope, list, cutoff);
        }
        Expr::IntLiteral { .. }
        | Expr::RealLiteral { .. }
        | Expr::BitLiteral { .. }
        | Expr::BoolLiteral { .. }
        | Expr::StringLiteral { .. }
        | Expr::Formal { .. }
        | Expr::HdlPath { .. }
        | Expr::SetOfValues { .. }
        | Expr::AnnotationTypeRef { .. } => {}
    }
}

fn declare_block(model: &mut ResolveModel, scope: ScopeId, body: &[Stmt]) {
    for stmt in body {
        match stmt {
            Stmt::VarDecl {
                name,
                name_span,
                ty,
                init,
                ..
            } => {
                if let Some(init) = init {
                    use_expr(model, scope, init, Some(name_span.0.byte));
                }
                declare_local(model, scope, name, *name_span, ty.as_ref());
                if let Some(ty) = ty {
                    model
                        .pending_local_types
                        .push((scope, ty.clone(), model.current_module));
                }
            }
            Stmt::Assign { target, value, .. } | Stmt::RgfAssign { target, value, .. } => {
                use_expr(model, scope, target, None);
                use_expr(model, scope, value, None);
            }
            Stmt::ExprStmt { expr, .. }
            | Stmt::Gen { expr, .. }
            | Stmt::Emit { target: expr, .. }
            | Stmt::Start { call: expr, .. }
            | Stmt::Compute { call: expr, .. } => use_expr(model, scope, expr, None),
            Stmt::Wait { cycles, .. } => use_expr(model, scope, cycles, None),
            Stmt::WaitTemporal { te, span } | Stmt::Sync { te: Some(te), span } => {
                use_temporal(model, scope, te, *span);
                for body in te.exec_bodies() {
                    let block = model.push_scope(scope, ScopeKind::Method);
                    declare_block(model, block, body);
                }
            }
            Stmt::Return {
                value: Some(value), ..
            } => use_expr(model, scope, value, None),
            Stmt::Print { exprs, .. } => {
                for expr in exprs {
                    use_expr(model, scope, expr, None);
                }
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                use_expr(model, scope, cond, None);
                let block = model.push_scope(scope, ScopeKind::Block);
                declare_block(model, block, then_body);
                if let Some(else_body) = else_body {
                    let block = model.push_scope(scope, ScopeKind::Block);
                    declare_block(model, block, else_body);
                }
            }
            Stmt::While { cond, body, .. } => {
                use_expr(model, scope, cond, None);
                let block = model.push_scope(scope, ScopeKind::Block);
                declare_block(model, block, body);
            }
            Stmt::RepeatUntil { body, cond, .. } => {
                let block = model.push_scope(scope, ScopeKind::Block);
                declare_block(model, block, body);
                use_expr(model, scope, cond, None);
            }
            Stmt::Check {
                condition,
                else_body,
                ..
            } => {
                use_expr(model, scope, condition, None);
                let block = model.push_scope(scope, ScopeKind::Block);
                declare_block(model, block, else_body);
            }
            Stmt::ForEach {
                var,
                index_var,
                list,
                body,
                span,
                ..
            } => {
                // The list is evaluated outside the loop bindings.
                use_expr(model, scope, list, None);
                // `for each in list` binds the implicit `it`.
                let block = model.push_scope(scope, ScopeKind::Block);
                declare_local(model, block, var.as_deref().unwrap_or("it"), *span, None);
                if let Some(index) = index_var {
                    declare_local(model, block, index, *span, None);
                }
                declare_block(model, block, body);
            }
            Stmt::ForTo {
                var,
                from,
                to,
                body,
                span,
                ..
            } => {
                use_expr(model, scope, from, None);
                use_expr(model, scope, to, None);
                let block = model.push_scope(scope, ScopeKind::Block);
                declare_local(model, block, var, *span, None);
                declare_block(model, block, body);
            }
            Stmt::Case {
                scrutinee,
                arms,
                default,
                ..
            } => {
                use_expr(model, scope, scrutinee, None);
                for (alternatives, arm) in arms {
                    for alternative in alternatives {
                        use_expr(model, scope, alternative, None);
                    }
                    let block = model.push_scope(scope, ScopeKind::Block);
                    declare_block(model, block, arm);
                }
                if let Some(default) = default {
                    let block = model.push_scope(scope, ScopeKind::Block);
                    declare_block(model, block, default);
                }
            }
            _ => {}
        }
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
            if let TypeExpr::InlineEnum { names, span } = &field.ty {
                for name in names {
                    model.declare_enumerand(scope, name, *span);
                }
            }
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
            declare_method_scope(model, scope, method);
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
            model.declare_enumerand(scope, &enumeral.name, enumeral.name_span);
        }
        Member::Define { name, span, .. } => {
            model.declare(
                scope,
                Namespace::Value,
                BindingKind::Define,
                name,
                *span,
                None,
            );
        }
        Member::On(on) => {
            let block = model.push_scope(scope, ScopeKind::Method);
            declare_block(model, block, &on.body);
        }
        Member::When(when) => {
            let nested = model.push_scope(scope, ScopeKind::Type);
            model.when_scopes.insert((scope, when.span.0.byte), nested);
            for member in &when.members {
                declare_member(model, nested, member);
            }
        }
        _ => {}
    }
}

/// `(name, span start, span end, kind)` of a declaration.
type SpanKey = (String, usize, usize, u8);

/// Member bindings of the declaration layer, found by name and
/// declaration span.
struct DeclaredSpans {
    /// Each key's bindings, with its declaring scope. Spans of different imported files
    /// can coincide, hence the list.
    at: BTreeMap<SpanKey, Vec<(BindingId, ScopeId)>>,
    /// Each type scope's lineage: itself, then its `like` bases.
    likes: BTreeMap<ScopeId, ScopeId>,
    /// Enclosing scope of each scope (for `when` view members).
    parents: Vec<Option<ScopeId>>,
}

impl DeclaredSpans {
    /// Fields, statics and ports are one class; the composed lists do not
    /// say which of them a member was declared as.
    fn class(kind: BindingKind) -> u8 {
        match kind {
            BindingKind::Value | BindingKind::Static => 0,
            BindingKind::Method => 1,
            BindingKind::Event => 2,
            BindingKind::Enumerand => 3,
            BindingKind::Type | BindingKind::Template => 4,
            BindingKind::Predefined | BindingKind::Define => 5,
        }
    }

    fn collect(model: &ResolveModel) -> Self {
        let mut at: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for binding in &model.bindings {
            let key = (
                binding.name.clone(),
                binding.span.0.byte,
                binding.span.1.byte,
                Self::class(binding.kind),
            );
            at.entry(key)
                .or_default()
                .push((binding.id, binding.declaring_scope));
        }
        Self {
            at,
            likes: model.like_links.clone(),
            parents: model.scopes.iter().map(|scope| scope.parent).collect(),
        }
    }

    /// The declaration behind a member of the type whose scope is `own`:
    /// the one declared nearest in that type's lineage, else the only (or
    /// first) one with this name and span.
    fn find(
        &self,
        own: Option<ScopeId>,
        kind: BindingKind,
        name: &str,
        span: Span,
    ) -> Option<BindingId> {
        let key = (name.to_owned(), span.0.byte, span.1.byte, Self::class(kind));
        let found = self.at.get(&key)?;
        if found.len() > 1 {
            let mut at = own;
            let mut seen = std::collections::BTreeSet::new();
            while let Some(scope) = at.filter(|scope| seen.insert(*scope)) {
                let inside = |declared: ScopeId| {
                    let mut up = Some(declared);
                    while let Some(current) = up {
                        if current == scope {
                            return true;
                        }
                        up = self.parents.get(current.0 as usize).copied().flatten();
                    }
                    false
                };
                if let Some(&(id, _)) = found.iter().find(|(_, declared)| inside(*declared)) {
                    return Some(id);
                }
                at = self.likes.get(&scope).copied();
            }
        }
        found.first().map(|&(id, _)| id)
    }
}

mod declarations;
pub mod uses;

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
