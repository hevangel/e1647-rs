//! Declaration and composition lookups of the shared model (TS-12).
//!
//! The model records, for the declaration list it was built from, the
//! positions of every declaration by name, each block's members by name and
//! the module of each declaration. During elaboration it also indexes the
//! composed types as they are produced. The checker, the elaborator and the
//! coverage constant resolver ask these queries instead of scanning the
//! declaration or type lists and comparing names.
//!
//! Every query that takes `declarations` requires the list the model was
//! built from. A model without that list (or an empty slice) answers
//! nothing.

use super::ResolveModel;
use crate::ast::{Declaration, DeclarationKind, Field, Member, MethodDecl, TypeExpr};
use crate::elab::ElaboratedType;
use std::collections::BTreeMap;

/// One declaration block's members by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct BlockMembers {
    /// Field types by name, `when` branches included, in source order.
    field_types: BTreeMap<String, Vec<TypeExpr>>,
    /// Positions in `members` of the top-level fields, by name.
    fields: BTreeMap<String, Vec<usize>>,
    /// Positions in `members` of the top-level methods, by name.
    methods: BTreeMap<String, Vec<usize>>,
}

/// The declaration list's index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct DeclarationIndex {
    by_name: BTreeMap<String, Vec<usize>>,
    blocks: Vec<BlockMembers>,
    modules: Vec<usize>,
    /// The signature of the first `method_type` of each name.
    method_types: BTreeMap<String, MethodDecl>,
}

/// One composed type while elaboration is still producing the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PendingType {
    position: usize,
    /// First field of each name: its position and current type.
    fields: BTreeMap<String, (usize, TypeExpr)>,
    methods: std::collections::BTreeSet<String>,
}

fn collect_field_types(members: &[Member], out: &mut BTreeMap<String, Vec<TypeExpr>>) {
    for member in members {
        match member {
            Member::Field(field) => out
                .entry(field.name.clone())
                .or_default()
                .push(field.ty.clone()),
            Member::When(when) => collect_field_types(&when.members, out),
            _ => {}
        }
    }
}

impl DeclarationIndex {
    pub(super) fn build(declarations: &[Declaration], modules: &[usize]) -> Self {
        let mut index = Self {
            modules: modules.to_vec(),
            ..Self::default()
        };
        for (position, declaration) in declarations.iter().enumerate() {
            index
                .by_name
                .entry(declaration.name.clone())
                .or_default()
                .push(position);
            if declaration.kind == DeclarationKind::MethodType
                && let Some(Member::Method(signature)) = declaration.members.first()
            {
                index
                    .method_types
                    .entry(declaration.name.clone())
                    .or_insert_with(|| signature.clone());
            }
            let mut block = BlockMembers::default();
            collect_field_types(&declaration.members, &mut block.field_types);
            for (member, entry) in declaration.members.iter().enumerate() {
                match entry {
                    Member::Field(field) => block
                        .fields
                        .entry(field.name.clone())
                        .or_default()
                        .push(member),
                    Member::Method(method) => block
                        .methods
                        .entry(method.name.clone())
                        .or_default()
                        .push(member),
                    _ => {}
                }
            }
            index.blocks.push(block);
        }
        index
    }
}

impl ResolveModel {
    /// Positions of every declaration named `name` (base declarations and
    /// `extend` blocks), in declaration order.
    pub fn declaration_positions(&self, name: &str) -> &[usize] {
        self.declarations
            .by_name
            .get(name)
            .map_or(&[], Vec::as_slice)
    }

    /// The signature of the `method_type` `name` (9.13).
    pub fn method_type(&self, name: &str) -> Option<&MethodDecl> {
        self.declarations.method_types.get(name)
    }

    /// Every declaration named `name`, in declaration order.
    pub fn declarations_named<'m, 'd: 'm>(
        &'m self,
        declarations: &'d [Declaration],
        name: &str,
    ) -> impl DoubleEndedIterator<Item = &'d Declaration> + 'm {
        self.declaration_positions(name)
            .iter()
            .filter_map(move |&position| declarations.get(position))
    }

    /// The first declaration named `name` that `accept` takes.
    pub fn first_declaration<'d>(
        &self,
        declarations: &'d [Declaration],
        name: &str,
        accept: impl Fn(&Declaration) -> bool,
    ) -> Option<&'d Declaration> {
        self.declarations_named(declarations, name)
            .find(|declaration| accept(declaration))
    }

    /// The last declaration named `name` that `accept` takes (the rule for
    /// tables where a later duplicate replaces an earlier one).
    pub fn last_declaration<'d>(
        &self,
        declarations: &'d [Declaration],
        name: &str,
        accept: impl Fn(&Declaration) -> bool,
    ) -> Option<&'d Declaration> {
        self.declarations_named(declarations, name)
            .rev()
            .find(|declaration| accept(declaration))
    }

    /// The `interface` declaration `name` (clause 6.13).
    pub fn interface_declaration<'d>(
        &self,
        declarations: &'d [Declaration],
        name: &str,
    ) -> Option<&'d Declaration> {
        self.last_declaration(declarations, name, |d| d.kind == DeclarationKind::Interface)
    }

    /// The position of the declaration `like` composition folds for
    /// `name`: the last struct, unit, `type` or `numeric_type` one.
    pub fn composing_position(&self, declarations: &[Declaration], name: &str) -> Option<usize> {
        self.declaration_positions(name)
            .iter()
            .rev()
            .copied()
            .find(|&position| {
                declarations.get(position).is_some_and(|d| {
                    matches!(
                        d.kind,
                        DeclarationKind::Struct
                            | DeclarationKind::Unit
                            | DeclarationKind::Type
                            | DeclarationKind::NumericType
                    )
                })
            })
    }

    /// Positions of the `extend` blocks of `name`: the template ones
    /// (`template extend`) or the ordinary ones.
    pub fn extension_positions(
        &self,
        declarations: &[Declaration],
        name: &str,
        template: bool,
    ) -> Vec<usize> {
        self.declaration_positions(name)
            .iter()
            .copied()
            .filter(|&position| {
                declarations.get(position).is_some_and(|d| {
                    d.kind == DeclarationKind::Extend && d.template_extend.is_some() == template
                })
            })
            .collect()
    }

    /// The module of the declaration at `position` (0 for a single file).
    pub fn declaration_module(&self, position: usize) -> usize {
        self.declarations
            .modules
            .get(position)
            .copied()
            .unwrap_or(0)
    }

    /// The field types of one declaration block by name, `when` branches
    /// included; a repeated name keeps its last type.
    pub fn block_field_types(&self, position: usize) -> BTreeMap<&str, &TypeExpr> {
        self.declarations
            .blocks
            .get(position)
            .into_iter()
            .flat_map(|block| &block.field_types)
            .filter_map(|(name, types)| Some((name.as_str(), types.last()?)))
            .collect()
    }

    /// The type of the first field `field` (`when` branches included) of
    /// the last declaration block named `type_name`: the member rule of
    /// the checker's pre-elaboration `typeof()` and `rgf=` paths.
    pub fn declared_field_type(&self, type_name: &str, field: &str) -> Option<&TypeExpr> {
        let position = *self.declaration_positions(type_name).last()?;
        self.declarations
            .blocks
            .get(position)?
            .field_types
            .get(field)?
            .first()
    }

    /// The first top-level field `field` of any block named `type_name`.
    pub fn top_level_field<'d>(
        &self,
        declarations: &'d [Declaration],
        type_name: &str,
        field: &str,
    ) -> Option<&'d Field> {
        self.declaration_positions(type_name)
            .iter()
            .find_map(|&position| {
                let member = *self
                    .declarations
                    .blocks
                    .get(position)?
                    .fields
                    .get(field)?
                    .first()?;
                match declarations.get(position)?.members.get(member)? {
                    Member::Field(field) => Some(field),
                    _ => None,
                }
            })
    }

    /// The top-level methods named `method` of the block at `position`.
    pub fn block_methods<'m, 'd: 'm>(
        &'m self,
        declarations: &'d [Declaration],
        position: usize,
        method: &str,
    ) -> impl Iterator<Item = &'d MethodDecl> + 'm {
        self.declarations
            .blocks
            .get(position)
            .and_then(|block| block.methods.get(method))
            .into_iter()
            .flatten()
            .filter_map(
                move |&member| match declarations.get(position)?.members.get(member)? {
                    Member::Method(method) => Some(method),
                    _ => None,
                },
            )
    }

    /// Index (or re-index) the composed type at `position` of the list
    /// elaboration is building. The first type of a name wins.
    pub(crate) fn note_composed_type(&mut self, position: usize, ty: &ElaboratedType) {
        if self
            .pending
            .get(&ty.name)
            .is_some_and(|known| known.position < position)
        {
            return;
        }
        let mut fields = BTreeMap::new();
        for (index, field) in ty.fields.iter().enumerate() {
            fields
                .entry(field.name.clone())
                .or_insert_with(|| (index, field.ty.clone()));
        }
        let methods = ty
            .methods
            .iter()
            .map(|method| method.name.clone())
            .collect();
        self.pending.insert(
            ty.name.clone(),
            PendingType {
                position,
                fields,
                methods,
            },
        );
    }

    /// [`Self::note_composed_type`] over the whole list.
    pub fn note_composed_types(&mut self, types: &[ElaboratedType]) {
        for (position, ty) in types.iter().enumerate() {
            self.note_composed_type(position, ty);
        }
    }

    /// The first composed type `name` of `types`, the list the model
    /// indexed.
    pub fn composed_type<'t>(
        &self,
        types: &'t [ElaboratedType],
        name: &str,
    ) -> Option<&'t ElaboratedType> {
        types.get(self.pending_type_index(name)?)
    }

    /// The first field `field` of the composed type `owner` of `types`.
    pub fn composed_field<'t>(
        &self,
        types: &'t [ElaboratedType],
        owner: &str,
        field: &str,
    ) -> Option<&'t Field> {
        self.composed_type(types, owner)?
            .fields
            .get(self.pending_field_index(owner, field)?)
    }

    /// Position of the composed type `name` in the list being elaborated.
    pub fn pending_type_index(&self, name: &str) -> Option<usize> {
        Some(self.pending.get(name)?.position)
    }

    /// Position of the first field `field` of the composed type `name`.
    pub fn pending_field_index(&self, name: &str, field: &str) -> Option<usize> {
        Some(self.pending.get(name)?.fields.get(field)?.0)
    }

    /// Whether the composed type `name` has a method named `method`.
    pub fn pending_has_method(&self, name: &str, method: &str) -> bool {
        self.pending
            .get(name)
            .is_some_and(|ty| ty.methods.contains(method))
    }

    /// The type of the first field `field` of the composed type
    /// `type_name` (the `Type.field` member rule of `typeof()`).
    pub fn composed_field_type(&self, type_name: &str, field: &str) -> Option<&TypeExpr> {
        Some(&self.pending.get(type_name)?.fields.get(field)?.1)
    }
}
