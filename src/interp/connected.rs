//! GEN-04: the connected field set of one object's struct-typed fields.
//!
//! Constraints that read through sub-objects (`p.v + q.v == 10`) are
//! solved as one problem over the integer leaves of those objects, the
//! object's own integer fields and the sub-objects' own type constraints.
//! The solution is pinned into each sub-object as it is generated. A
//! whole-object equality (`p == q`) makes both paths refer to one object.
//! Every candidate is still checked against the constraints as written, so
//! a shape this analysis cannot express is enforced by sampling.

use super::*;
use crate::elab::ElaboratedType;

/// A field path below the object being generated.
type Path = Vec<String>;

/// Paths longer than this are left to the check of each candidate.
const MAX_CONNECTED_DEPTH: usize = 8;

#[derive(Default)]
pub(super) struct ConnectedSet {
    /// Direct struct fields of the object whose sub-objects take part.
    pub(super) fields: BTreeMap<String, String>,
    /// Paths bound to the object at another path.
    pub(super) aliases: BTreeMap<Path, Path>,
    /// Integer leaves as written, with their solver variable.
    leaves: Vec<(Path, String)>,
    pub(super) problem: Option<crate::solve::Problem>,
}

impl ConnectedSet {
    /// `<field path below field> == <value>` for every solved leaf under
    /// the direct field `field`.
    pub(super) fn pins(
        &self,
        field: &str,
        solution: &BTreeMap<String, i128>,
        span: crate::ast::Span,
    ) -> Vec<KeepConstraint> {
        let mut pins = Vec::new();
        for (path, variable) in &self.leaves {
            if path.first().is_none_or(|first| first != field) {
                continue;
            }
            let Some(value) = solution.get(variable) else {
                continue;
            };
            let (Some(value), Some((head, tail))) = (
                value_literal(&Value::Int(*value), span),
                path[1..].split_first(),
            ) else {
                continue;
            };
            let mut lhs = Expr::Ident {
                name: head.clone(),
                span,
            };
            for name in tail {
                lhs = Expr::MemberAccess {
                    object: Box::new(lhs),
                    name: name.clone(),
                    name_span: span,
                    span,
                };
            }
            pins.push(KeepConstraint {
                expr: Expr::Binary {
                    op: BinaryOp::Eq,
                    lhs: Box::new(lhs),
                    rhs: Box::new(value),
                    span,
                },
                is_soft: false,
                is_bind: false,
                annotations: Vec::new(),
                span,
            });
        }
        pins
    }
}

/// The path that `path` stands for once every bound prefix is replaced.
fn canonical(aliases: &BTreeMap<Path, Path>, path: &[String]) -> Path {
    let mut path = path.to_vec();
    // Each replacement moves to a smaller representative, so this ends; the
    // bound only guards against a self-referential binding such as `p == p.q`.
    for _ in 0..=aliases.len() {
        let Some((length, target)) =
            (1..=path.len()).find_map(|length| Some((length, aliases.get(&path[..length])?)))
        else {
            break;
        };
        path = target.iter().chain(&path[length..]).cloned().collect();
    }
    path
}

/// Collect the dotted paths read by the expression shapes [`flatten`] keeps.
fn member_paths(expr: &Expr, paths: &mut BTreeSet<Path>) {
    if let Some(path) = constraint_path_segments(expr) {
        if path.len() > 1 {
            paths.insert(path);
        }
        return;
    }
    match expr {
        Expr::Binary { lhs, rhs, .. } => {
            member_paths(lhs, paths);
            member_paths(rhs, paths);
        }
        Expr::Unary { expr, .. } | Expr::Paren { expr, .. } => member_paths(expr, paths),
        Expr::InSet { element, set, .. } => {
            member_paths(element, paths);
            for expr in set.sub_exprs() {
                member_paths(expr, paths);
            }
        }
        _ => {}
    }
}

/// Rewrite a constraint of the object at `prefix` so that every path is one
/// solver variable name; `None` for a shape the solver does not take.
fn flatten(
    expr: &Expr,
    prefix: &[String],
    aliases: &BTreeMap<Path, Path>,
    is_constant: &impl Fn(&str) -> bool,
) -> Option<Expr> {
    let recurse = |expr: &Expr| flatten(expr, prefix, aliases, is_constant).map(Box::new);
    if let Some(path) = constraint_path_segments(expr) {
        if let [name] = path.as_slice()
            && is_constant(name)
        {
            return Some(expr.clone());
        }
        let full: Path = prefix.iter().cloned().chain(path).collect();
        return Some(Expr::Ident {
            name: canonical(aliases, &full).join("."),
            span: expr.span(),
        });
    }
    Some(match expr {
        Expr::Binary { op, lhs, rhs, span } => Expr::Binary {
            op: *op,
            lhs: recurse(lhs)?,
            rhs: recurse(rhs)?,
            span: *span,
        },
        Expr::Unary { op, expr, span } => Expr::Unary {
            op: *op,
            expr: recurse(expr)?,
            span: *span,
        },
        Expr::Paren { expr, span } => Expr::Paren {
            expr: recurse(expr)?,
            span: *span,
        },
        Expr::InSet { .. } => {
            let mut rewritten = expr.clone();
            let Expr::InSet { element, set, .. } = &mut rewritten else {
                return None;
            };
            *element = recurse(element)?;
            for item in set.sub_exprs_mut() {
                *item = *recurse(item)?;
            }
            rewritten
        }
        Expr::IntLiteral { .. } | Expr::BitLiteral { .. } | Expr::BoolLiteral { .. } => {
            expr.clone()
        }
        _ => return None,
    })
}

impl<'a> Interp<'a> {
    /// The struct type of a field whose object generation creates.
    fn generated_struct_field(&self, field: &Field) -> Option<&'a ElaboratedType> {
        if field.no_gen || field.range_gen || field.is_const || field.is_static {
            return None;
        }
        self.struct_field_type(field)
    }

    fn struct_field_type(&self, field: &Field) -> Option<&'a ElaboratedType> {
        let TypeExpr::Named { name, .. } = &field.ty else {
            return None;
        };
        self.type_named(name)
            .filter(|ty| ty.kind == DeclarationKind::Struct)
    }

    /// The struct type of the generated object at `path` below `ty`.
    fn connected_object(
        &self,
        ty: &'a ElaboratedType,
        path: &[String],
    ) -> Option<&'a ElaboratedType> {
        path.iter().try_fold(ty, |ty, name| {
            self.generated_struct_field(self.field_of(ty, name)?)
        })
    }

    /// The object stored at `path` below the instance `index`.
    pub(super) fn object_at(&self, index: usize, path: &[String]) -> Option<usize> {
        path.iter().try_fold(index, |index, name| {
            match self.instances[index].get(name)? {
                Value::Object(next) => Some(*next),
                _ => None,
            }
        })
    }

    /// The connected field set of the object `index` of type `ty` under
    /// `constraints`; `None` when no constraint reaches into a generated
    /// sub-object or equates two of them.
    pub(super) fn connected_set(
        &mut self,
        index: usize,
        ty: &'a ElaboratedType,
        field_types: &[(String, TypeExpr)],
        constraints: &[Expr],
        chosen: &BTreeSet<String>,
    ) -> Result<Option<ConnectedSet>, ExecError> {
        // A chosen_from target takes an existing object (GEN-08), so it is
        // an input of the solve like a `!` field.
        let generated: BTreeSet<&str> = field_types
            .iter()
            .map(|(name, _)| name.as_str())
            .filter(|name| !chosen.contains(*name))
            .collect();
        let mut set = ConnectedSet::default();
        // Whole-object equalities between paths of one struct type. An
        // object that is not generated here (`!`) is the representative.
        for predicate in generation_predicates(constraints) {
            let Expr::Binary {
                op: BinaryOp::Eq,
                lhs,
                rhs,
                ..
            } = predicate
            else {
                continue;
            };
            let (Some(lhs), Some(rhs)) =
                (constraint_path_segments(lhs), constraint_path_segments(rhs))
            else {
                continue;
            };
            let side = |path: &Path| {
                if generated.contains(path.first()?.as_str()) {
                    return Some((self.connected_object(ty, path)?, false));
                }
                let [name] = path.as_slice() else {
                    return None;
                };
                let field = self.field_of(ty, name)?;
                self.object_at(index, path)?;
                Some((self.struct_field_type(field)?, true))
            };
            let (Some((left, left_fixed)), Some((right, right_fixed))) = (side(&lhs), side(&rhs))
            else {
                continue;
            };
            if left.name != right.name {
                continue;
            }
            let lhs = canonical(&set.aliases, &lhs);
            let rhs = canonical(&set.aliases, &rhs);
            if lhs == rhs || (left_fixed && right_fixed) {
                continue;
            }
            let lhs_is_representative =
                left_fixed || (!right_fixed && (lhs.len(), &lhs) < (rhs.len(), &rhs));
            let (from, to) = if lhs_is_representative {
                (rhs, lhs)
            } else {
                (lhs, rhs)
            };
            set.aliases.insert(from, to);
        }

        let is_constant = |name: &str| self.is_generation_constant(name);
        let mut pending = BTreeSet::new();
        for constraint in constraints {
            member_paths(constraint, &mut pending);
        }
        pending.retain(|path| {
            generated.contains(path[0].as_str()) || chosen.contains(path[0].as_str())
        });
        for path in set.aliases.keys().chain(set.aliases.values()) {
            if generated.contains(path[0].as_str())
                && let Some(object) = self.connected_object(ty, &path[..1])
            {
                set.fields.insert(path[0].clone(), object.name.clone());
            }
        }

        // Walk the leaves, adding each object's own type constraints and
        // the leaves those read.
        let mut exprs: Vec<Expr> = constraints
            .iter()
            .filter_map(|expr| flatten(expr, &[], &set.aliases, &is_constant))
            .collect();
        let mut bounds = BTreeMap::new();
        let mut visited = BTreeSet::new();
        let mut objects = BTreeSet::new();
        while let Some(path) = pending.pop_first() {
            if path.len() > MAX_CONNECTED_DEPTH || !visited.insert(path.clone()) {
                continue;
            }
            let Some((leaf, owners)) = path.split_last() else {
                continue;
            };
            let Some(owner) = self.connected_object(ty, owners) else {
                continue;
            };
            let input = chosen.contains(&owners[0]);
            if !input && let Some(object) = self.connected_object(ty, &owners[..1]) {
                set.fields.insert(owners[0].clone(), object.name.clone());
            }
            for length in 1..=owners.len() {
                let prefix = owners[..length].to_vec();
                if !objects.insert(prefix.clone()) {
                    continue;
                }
                let Some(object) = self.connected_object(ty, &prefix) else {
                    continue;
                };
                if input {
                    continue;
                }
                for keep in &object.constraints {
                    if keep.is_bind || keep.is_soft {
                        continue;
                    }
                    let mut read = BTreeSet::new();
                    member_paths(&keep.expr, &mut read);
                    pending.extend(
                        read.into_iter()
                            .map(|path| prefix.iter().cloned().chain(path).collect::<Vec<_>>()),
                    );
                    exprs.extend(flatten(&keep.expr, &prefix, &set.aliases, &is_constant));
                }
            }
            let Some(field) = self.field_of(owner, leaf) else {
                continue;
            };
            if field.no_gen || field.range_gen || field.is_const || field.is_static {
                continue;
            }
            if input {
                // The chosen element's current value is a constant.
                if let Some(owner) = self.object_at(index, owners)
                    && let Some(Value::Int(value)) = self.instances[owner].get(leaf)
                    && let Ok(value) = i64::try_from(*value)
                {
                    let variable = canonical(&set.aliases, &path).join(".");
                    bounds.insert(variable, (value, value));
                }
                continue;
            }
            let range = if matches!(field.ty, TypeExpr::Named { .. }) {
                self.generation_int_range(&field.ty)?
                    .and_then(|(low, high)| Some((low.try_into().ok()?, high.try_into().ok()?)))
            } else {
                crate::solve::int_bounds(&field.ty)
            };
            if let Some(range) = range {
                let representative = canonical(&set.aliases, &path);
                let variable = representative.join(".");
                // A leaf read through a binding also pins the object it
                // is bound to, which is the one that stays.
                pending.insert(representative);
                bounds.insert(variable.clone(), range);
                set.leaves.push((path, variable));
            }
        }
        let reads_leaves = !bounds.is_empty();
        if set.fields.is_empty() && set.aliases.is_empty() && !reads_leaves {
            return Ok(None);
        }
        // The object's own integer fields join under their names.
        for (name, field_ty) in field_types {
            if let Some(range) = crate::solve::int_bounds(field_ty) {
                bounds.insert(name.clone(), range);
            }
        }
        if reads_leaves {
            for expr in &mut exprs {
                self.fold_solver_integer_constants(expr);
            }
            set.problem = crate::solve::translate_partial(&exprs, &bounds, &BTreeSet::new())
                .map(|(problem, _)| problem);
        }
        Ok(Some(set))
    }

    /// Bind every aliased path to the object at its representative.
    pub(super) fn bind_connected(&mut self, index: usize, type_name: &str, set: &ConnectedSet) {
        for (from, to) in &set.aliases {
            let (Some(object), Some((last, owners))) =
                (self.object_at(index, to), from.split_last())
            else {
                continue;
            };
            if owners.is_empty() {
                self.set_generated_field(index, type_name, last, Value::Object(object));
            } else if let Some(owner) = self.object_at(index, owners) {
                self.instances[owner].set(last, Value::Object(object));
            }
        }
    }

    /// `gen <path>` whose target is equated with an existing object by a
    /// hard constraint binds the target to that object. `directed` holds
    /// each owner's constraints over the path.
    pub(super) fn bind_generated_path(
        &mut self,
        owners: &[usize],
        path: &[String],
        directed: &[(usize, KeepConstraint, Option<String>)],
    ) -> Option<usize> {
        let (last, parent) = (path.last()?, *owners.last()?);
        for (level, keep, _) in directed {
            if keep.is_soft {
                continue;
            }
            for predicate in generation_predicates(std::slice::from_ref(&keep.expr)) {
                let Expr::Binary {
                    op: BinaryOp::Eq,
                    lhs,
                    rhs,
                    ..
                } = predicate
                else {
                    continue;
                };
                for (side, other) in [(lhs, rhs), (rhs, lhs)] {
                    if constraint_path_segments(side).as_deref() != Some(&path[*level..]) {
                        continue;
                    }
                    let Some(other) = constraint_path_segments(other) else {
                        continue;
                    };
                    if other.starts_with(&path[*level..]) {
                        continue;
                    }
                    if let Some(object) = self.object_at(owners[*level], &other) {
                        self.instances[parent].set(last, Value::Object(object));
                        return Some(object);
                    }
                }
            }
        }
        None
    }
}
