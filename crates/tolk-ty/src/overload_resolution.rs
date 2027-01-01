use crate::generics_helpers::GenericSubstitutionsDeducing;
use crate::type_db::TypeDb;
use crate::type_interner::{TyId, TypeInterner};
use crate::types::TyData;
use rustc_hash::FxHashMap;
use std::cmp::Ordering;
use std::fmt::Write as _;
use tolk_resolver::SymbolKind;
use tolk_resolver::file_index::SymbolId;
/*
 *   Find an exact method having a receiver type.
 *
 *   Given: int.copy, T.copy, Container<T>.copy
 * > 5.copy();                       // 1
 * > (5 as int8).copy();             // 2 with T=int8
 * > containerOfInt.copy();          // 3 with T=int
 * > nullableContainerOfInt.copy();  // 2 with T=Container<int>?
 *
 */

/// each next shape kind is more specific than another;
/// e.g., between `T.copy` and `int.copy` we choose the second;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ShapeKind {
    GenericT,     // T
    Union,        // U|V, T?
    Primitive,    // int, slice, address, ...
    Tensor,       // (A,B,...)
    Instantiated, // Map<K,V>, Container<T>, Struct<X>, ...
}

/// for every receiver, we calculate "score": how deep and specific it is;
/// e.g., between `Container<T>` and `T` we choose the first;
/// e.g., between `map<int8, V>` and `map<K, map<K, K>>` we choose the second;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShapeScore {
    pub kind: ShapeKind,
    pub depth: i32,
}

impl ShapeScore {
    pub(crate) fn is_shape_better_than(self, other: ShapeScore) -> bool {
        match self.kind.cmp(&other.kind) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => self.depth > other.depth,
        }
    }
}

/// calculate score for a receiver;
/// note: it's an original receiver, with generics, not an instantiated one
pub(crate) fn calculate_shape_score(id: TyId, interner: &TypeInterner) -> ShapeScore {
    let data = interner.data(id);
    match data {
        TyData::TypeParameter { .. } => ShapeScore {
            kind: ShapeKind::GenericT,
            depth: 1,
        },
        TyData::Union(variants) => {
            let mut max_depth = 0;
            for &variant in variants {
                max_depth = max_depth.max(calculate_shape_score(variant, interner).depth);
            }
            ShapeScore {
                kind: ShapeKind::Union,
                depth: 1 + max_depth,
            }
        }
        TyData::Tensor(items) | TyData::Tuple(items) => {
            let mut max_depth = 0;
            for &item in items {
                max_depth = max_depth.max(calculate_shape_score(item, interner).depth);
            }
            ShapeScore {
                kind: ShapeKind::Tensor,
                depth: 1 + max_depth,
            }
        }
        TyData::Array(item) => ShapeScore {
            kind: ShapeKind::Instantiated,
            depth: 1 + calculate_shape_score(*item, interner).depth,
        },
        TyData::GenericTypeWithTs { types, .. } => {
            let mut max_depth = 0;
            for &t in types {
                max_depth = max_depth.max(calculate_shape_score(t, interner).depth);
            }
            ShapeScore {
                kind: ShapeKind::Instantiated,
                depth: 1 + max_depth,
            }
        }
        TyData::MapKV { key, value } => {
            let depth = calculate_shape_score(*key, interner)
                .depth
                .max(calculate_shape_score(*value, interner).depth);
            ShapeScore {
                kind: ShapeKind::Instantiated,
                depth: 1 + depth,
            }
        }
        TyData::TypeAlias {
            args: Some(args), ..
        }
        | TyData::Struct {
            args: Some(args),
            base: Some(_),
            ..
        } => {
            let depth = args
                .iter()
                .map(|&arg| calculate_shape_score(arg, interner).depth)
                .max()
                .unwrap_or(0);
            ShapeScore {
                kind: ShapeKind::Instantiated,
                depth: 1 + depth,
            }
        }
        TyData::TypeAlias { inner_ty, .. } => calculate_shape_score(*inner_ty, interner),
        _ => ShapeScore {
            kind: ShapeKind::Primitive,
            depth: 1,
        },
    }
}

#[derive(Clone, Debug)]
/// An applicable method and the substitutions inferred from its receiver.
/// Type identities belong to the database passed to [`resolve_methods_for_call`].
pub struct MethodCallCandidate {
    /// Receiver declared by the method, before generic substitution.
    pub original_receiver: TyId,
    /// Receiver after substituting parameters inferred from the provided type.
    pub instantiated_receiver: TyId,
    /// Alias distance to the receiver; implicit coercions sort after subtype matches.
    pub receiver_distance: usize,
    /// Declaration selected from the project index.
    pub method_id: SymbolId,
    /// Inferred generic parameters keyed by their interned identities.
    pub substitutions: FxHashMap<TyId, TyId>,
}

impl MethodCallCandidate {
    /// Whether the declared receiver requires generic substitution.
    #[must_use]
    pub fn is_generic(&self, interner: &TypeInterner) -> bool {
        interner.has_generics(self.original_receiver)
    }
}

/// tries to find Ts in `pattern` to reach `actual`;
/// example: pattern=`map<K, slice>`, actual=`map<int, slice>` => T=int
/// example: pattern=`Container<T>`, actual=`Container<Container<U>>` => T=Container<U>
fn can_substitute_to_reach_actual(pattern: TyId, actual: TyId, type_db: &mut TypeDb) -> bool {
    let mut deducer = GenericSubstitutionsDeducing::new();
    let replaced = deducer.auto_deduce_from_argument(pattern, actual, type_db.intrn);
    type_db.intrn.equals(replaced, actual)
}

/// checks whether a generic typeA is more specific than typeB;
/// example: `map<int,V>` dominates `map<K,V>`;
/// example: `map<K, map<K,K>>` dominates `map<K, map<K,V>>` dominates `map<K1, map<K2,V>>`;
/// example: `map<int,V>` and `map<K,slice>` are not comparable;
pub(crate) fn is_more_specific_generic(type_a: TyId, type_b: TyId, type_db: &mut TypeDb) -> bool {
    // exists θ: θ(B)=A && not exists φ: φ(A)=B
    can_substitute_to_reach_actual(type_b, type_a, type_db)
        && !can_substitute_to_reach_actual(type_a, type_b, type_db)
}

/// Accepts directional alias conversions first and other implicit coercions last.
fn receiver_distance(receiver: TyId, provided: TyId, interner: &TypeInterner) -> Option<usize> {
    if receiver == provided {
        return Some(0);
    }
    if let Some(distance) = interner.subtype_distance(provided, receiver) {
        return Some(distance);
    }
    if !interner.equals(receiver, provided)
        && interner.can_rhs_be_assigned(receiver, provided)
        && !matches!(interner.data(receiver), TyData::TypeAlias { .. })
    {
        return Some(1_000_000);
    }
    None
}

/// the main "overload resolution" entrypoint: given `obj.method()`, find best applicable methods;
/// if there are many (no one is better than others), a caller side will emit "ambiguous call"
pub fn resolve_methods_for_call(
    provided_receiver: TyId,
    called_name: &str,
    type_db: &mut TypeDb,
) -> Vec<MethodCallCandidate> {
    resolve_methods(provided_receiver, called_name, None, type_db)
}

fn resolve_methods(
    provided_receiver: TyId,
    called_name: &str,
    instance: Option<bool>,
    type_db: &mut TypeDb,
) -> Vec<MethodCallCandidate> {
    // find all methods theoretically applicable; we'll filter them by priority;
    // for instance, if there is `T.method`, it will be instantiated with T=provided_receiver
    let mut viable = Vec::with_capacity(4);

    let method_ids = type_db
        .project_index
        .methods_by_name()
        .get(called_name)
        .map_or_default(Vec::as_slice);
    for method_id in method_ids {
        let Some(symbol) = type_db.project_index.resolve_symbol(*method_id) else {
            continue;
        };
        let SymbolKind::Method { is_instance, .. } = symbol.kind else {
            continue;
        };

        if instance.is_some_and(|expected| expected != is_instance) {
            continue;
        }

        let Some(&receiver) = type_db.receiver_types.get(&symbol.id) else {
            continue;
        };

        let intn = &mut type_db.intrn;
        if intn.has_generics(receiver) {
            let mut deducer = GenericSubstitutionsDeducing::new();
            let replaced = deducer.auto_deduce_from_argument(receiver, provided_receiver, intn);

            if let Some(receiver_distance) = receiver_distance(replaced, provided_receiver, intn)
                && (!intn.has_generics(replaced) || intn.has_generics(provided_receiver))
            {
                viable.push(MethodCallCandidate {
                    original_receiver: receiver,
                    instantiated_receiver: replaced,
                    receiver_distance,
                    method_id: symbol.id,
                    substitutions: deducer.substitutions.mapping,
                });
            }
        } else if let Some(receiver_distance) = receiver_distance(receiver, provided_receiver, intn)
            && provided_receiver != intn.ty_never
        {
            viable.push(MethodCallCandidate {
                original_receiver: receiver,
                instantiated_receiver: receiver,
                receiver_distance,
                method_id: symbol.id,
                substitutions: FxHashMap::default(),
            });
        }
    }

    // if nothing found, return nothing;
    // if the only found, it's the one
    if viable.len() <= 1 {
        return viable;
    }

    // Nearest receivers win before generic specificity or shape breaks a tie.
    let best_distance = viable
        .iter()
        .map(|candidate| candidate.receiver_distance)
        .min()
        .expect("multiple viable methods remain");
    viable.retain(|candidate| candidate.receiver_distance == best_distance);
    if viable.len() == 1
        || !viable
            .iter()
            .any(|candidate| candidate.is_generic(type_db.intrn))
    {
        return viable;
    }

    // 2) Prefer a receiver pattern that is strictly more specific than every other candidate.
    if let Some(idx) = find_only_generic_dominator(&viable, type_db) {
        return vec![viable.remove(idx)];
    }

    // 3) better shape in terms of structural depth
    //    (prefer `Container<T>` over `T` and `map<K1, map<K2,V2>>` over `map<K,V>`)
    let mut best_shape = ShapeScore {
        kind: ShapeKind::GenericT,
        depth: -999,
    };
    for candidate in &viable {
        let s = calculate_shape_score(candidate.original_receiver, type_db.intrn);
        if s.is_shape_better_than(best_shape) {
            best_shape = s;
        }
    }

    viable.retain(|c| calculate_shape_score(c.original_receiver, type_db.intrn) == best_shape);
    if viable.len() == 1 {
        return viable;
    }

    // 4) Within the same shape, a concrete receiver beats a generic receiver.
    let generic_count = viable
        .iter()
        .filter(|candidate| candidate.is_generic(type_db.intrn))
        .count();
    if generic_count < viable.len() {
        viable.retain(|candidate| !candidate.is_generic(type_db.intrn));
        return viable;
    }

    // 5) Shape filtering can reveal a dominator hidden by less-specific candidates.
    if let Some(idx) = find_only_generic_dominator(&viable, type_db) {
        return vec![viable.remove(idx)];
    }

    viable
}

fn find_only_generic_dominator(
    candidates: &[MethodCallCandidate],
    type_db: &mut TypeDb<'_>,
) -> Option<usize> {
    let mut dominator = None;

    for (candidate_idx, candidate) in candidates.iter().enumerate() {
        let dominates_all = candidates.iter().enumerate().all(|(other_idx, other)| {
            candidate_idx == other_idx
                || is_more_specific_generic(
                    candidate.original_receiver,
                    other.original_receiver,
                    type_db,
                )
        });

        if dominates_all {
            if dominator.is_some() {
                return None;
            }
            dominator = Some(candidate_idx);
        }
    }

    dominator
}

/// Returns the best applicable method declarations for every name on a receiver.
/// If a name has no candidates on the inferred type, retries its declared type
/// before smart casts, as for a method call.
#[must_use]
pub fn method_ids_for_completion(
    provided_receiver: TyId,
    declared_receiver: Option<TyId>,
    instance: bool,
    type_db: &mut TypeDb<'_>,
) -> Vec<SymbolId> {
    type_db.ensure_method_receivers_loaded();
    let mut result = Vec::new();
    for (name, method_ids) in type_db.project_index.methods_by_name() {
        let has_matching_receiver_kind = method_ids.iter().any(|method_id| {
            type_db
                .project_index
                .resolve_symbol(*method_id)
                .is_some_and(|symbol| {
                    matches!(
                        symbol.kind,
                        SymbolKind::Method {
                            is_instance,
                            ..
                        } if is_instance == instance
                    )
                })
        });
        if !has_matching_receiver_kind {
            continue;
        }

        let mut candidates = resolve_methods(provided_receiver, name, Some(instance), type_db);
        if candidates.is_empty()
            && let Some(declared_receiver) = declared_receiver
            && declared_receiver != provided_receiver
        {
            candidates = resolve_methods(declared_receiver, name, Some(instance), type_db);
        }
        result.extend(candidates.into_iter().map(|candidate| candidate.method_id));
    }

    result.sort_unstable();
    result.dedup();
    result
}

pub(crate) fn choose_only_method_to_call(
    provided_receiver: TyId,
    called_name: &str,
    type_db: &mut TypeDb,
) -> Result<Option<MethodCallCandidate>, String> {
    let candidates = resolve_methods_for_call(provided_receiver, called_name, type_db);

    if candidates.is_empty() {
        return Ok(None);
    }

    if candidates.len() == 1 {
        // We have to move out of the vector, so we need ownership
        // candidates is a Vec, so we can pop or swap_remove
        return Ok(candidates.into_iter().next());
    }

    // Ambiguous call
    let mut msg = format!(
        "call to method `{}` for type `{}` is ambiguous\n",
        called_name,
        type_db.intrn.format(provided_receiver)
    );

    for candidate in &candidates {
        let method_name = type_db
            .project_index
            .resolve_symbol(candidate.method_id)
            .map_or_else(|| "unknown".into(), |s| s.name.clone());

        let _ = write!(msg, "candidate function: `{method_name}`");

        if candidate.is_generic(type_db.intrn) {
            // TODO: format substitutions nicely
            msg.push_str(" with substitutions");
        }
        msg.push('\n');
    }

    Err(msg)
}
