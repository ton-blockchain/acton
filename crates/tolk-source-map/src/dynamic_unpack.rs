use crate::abi::{ABICustomPackUnpack, ABIDeclaration, ContractABI, Ty, UnionVariant};
use crate::source_map::{Declaration, SourceMap};
use crate::types_kernel::{TyIdx, TyResolver, render_ty};
use anyhow::{Context, anyhow};
use num_bigint::BigInt;
use rston::cell::{Cell, CellBuilder, CellSlice, Load};
use rston::dict;
use rston::models::{AnyAddr, ExtAddr, IntAddr, StdAddr};

#[derive(Debug, Clone)]
pub enum UnpackedValue {
    Null,
    Void,
    Number(BigInt),
    Bool(bool),
    String(String),
    AddressNone,
    Address(IntAddr),
    ExtAddress(ExtAddr),
    Cell(Cell),
    RemainingBitsAndRefs(Cell),
    Bits((Vec<u8>, usize)),
    Array(Vec<UnpackedValue>),
    Map(Vec<(UnpackedValue, UnpackedValue)>),
    Object {
        name: String,
        fields: Vec<(String, UnpackedValue)>,
    },
}

#[derive(Clone, Copy)]
pub struct SchemaPrefix {
    pub prefix_num: u64,
    pub prefix_len: i32,
}

pub struct SchemaStructDecl<'a> {
    pub prefix: Option<SchemaPrefix>,
    pub custom_pack_unpack: Option<&'a ABICustomPackUnpack>,
}

pub struct SchemaAliasDecl<'a> {
    pub custom_pack_unpack: Option<&'a ABICustomPackUnpack>,
}

pub struct SchemaEnumDecl<'a> {
    pub name: String,
    pub encoded_as_ty_idx: TyIdx,
    pub members: Vec<SchemaEnumMember>,
    pub custom_pack_unpack: Option<&'a ABICustomPackUnpack>,
}

#[derive(Clone)]
pub struct SchemaEnumMember {
    pub name: String,
    pub value: String,
}

#[derive(Clone)]
pub struct SchemaField {
    pub name: String,
    pub ty_idx: TyIdx,
    pub u_label_ty_idx: Option<TyIdx>,
}

#[derive(Clone, Copy)]
pub struct SchemaAliasTarget {
    pub ty_idx: TyIdx,
    pub u_label_ty_idx: Option<TyIdx>,
}

pub trait UnpackSchema: TyResolver {
    fn struct_decl_info(&self, target_name: &str) -> Option<SchemaStructDecl<'_>>;
    fn alias_decl_info(&self, target_name: &str) -> Option<SchemaAliasDecl<'_>>;
    fn enum_decl_info(&self, target_name: &str) -> Option<SchemaEnumDecl<'_>>;
    fn struct_fields_for(&self, ty_idx: TyIdx) -> Option<Vec<SchemaField>>;
    fn alias_target_for(&self, ty_idx: TyIdx) -> Option<SchemaAliasTarget>;

    /// Concrete instantiations can override the declaration's serialization hooks.
    fn instantiation_custom_pack_unpack(&self, _ty_idx: TyIdx) -> Option<&ABICustomPackUnpack> {
        None
    }
}

impl UnpackSchema for SourceMap {
    fn instantiation_custom_pack_unpack(&self, ty_idx: TyIdx) -> Option<&ABICustomPackUnpack> {
        SourceMap::instantiation_custom_pack_unpack(self, ty_idx)
    }

    fn struct_decl_info(&self, target_name: &str) -> Option<SchemaStructDecl<'_>> {
        self.declarations().iter().find_map(|decl| match decl {
            Declaration::Struct(struct_decl) if struct_decl.name == target_name => {
                Some(SchemaStructDecl {
                    prefix: struct_decl.prefix.as_ref().map(|prefix| SchemaPrefix {
                        prefix_num: prefix.prefix_num,
                        prefix_len: prefix.prefix_len,
                    }),
                    custom_pack_unpack: struct_decl.custom_pack_unpack.as_ref(),
                })
            }
            _ => None,
        })
    }

    fn alias_decl_info(&self, target_name: &str) -> Option<SchemaAliasDecl<'_>> {
        self.declarations().iter().find_map(|decl| match decl {
            Declaration::Alias(alias_decl) if alias_decl.name == target_name => {
                Some(SchemaAliasDecl {
                    custom_pack_unpack: alias_decl.custom_pack_unpack.as_ref(),
                })
            }
            _ => None,
        })
    }

    fn enum_decl_info(&self, target_name: &str) -> Option<SchemaEnumDecl<'_>> {
        self.declarations().iter().find_map(|decl| match decl {
            Declaration::Enum(enum_decl) if enum_decl.name == target_name => Some(SchemaEnumDecl {
                name: enum_decl.name.clone(),
                encoded_as_ty_idx: enum_decl.encoded_as_ty_idx,
                members: enum_decl
                    .members
                    .iter()
                    .map(|member| SchemaEnumMember {
                        name: member.name.clone(),
                        value: member.value.clone(),
                    })
                    .collect(),
                custom_pack_unpack: enum_decl.custom_pack_unpack.as_ref(),
            }),
            _ => None,
        })
    }

    fn struct_fields_for(&self, ty_idx: TyIdx) -> Option<Vec<SchemaField>> {
        self.struct_fields_of(ty_idx).map(|fields| {
            fields
                .into_iter()
                .map(|field| SchemaField {
                    name: field.name,
                    ty_idx: field.ty_idx,
                    u_label_ty_idx: None,
                })
                .collect()
        })
    }

    fn alias_target_for(&self, ty_idx: TyIdx) -> Option<SchemaAliasTarget> {
        self.alias_target_of(ty_idx)
            .map(|ty_idx| SchemaAliasTarget {
                ty_idx,
                u_label_ty_idx: None,
            })
    }
}

impl UnpackSchema for ContractABI {
    fn instantiation_custom_pack_unpack(&self, ty_idx: TyIdx) -> Option<&ABICustomPackUnpack> {
        self.struct_instantiations
            .iter()
            .find(|inst| inst.ty_idx == ty_idx)
            .and_then(|inst| inst.custom_pack_unpack.as_ref())
            .or_else(|| {
                self.alias_instantiations
                    .iter()
                    .find(|inst| inst.ty_idx == ty_idx)
                    .and_then(|inst| inst.custom_pack_unpack.as_ref())
            })
    }

    fn struct_decl_info(&self, target_name: &str) -> Option<SchemaStructDecl<'_>> {
        self.declarations.iter().find_map(|decl| match decl {
            ABIDeclaration::Struct {
                name,
                prefix,
                custom_pack_unpack,
                ..
            } if name == target_name => Some(SchemaStructDecl {
                prefix: prefix.as_ref().map(|prefix| SchemaPrefix {
                    prefix_num: prefix.prefix_num,
                    prefix_len: prefix.prefix_len,
                }),
                custom_pack_unpack: custom_pack_unpack.as_ref(),
            }),
            _ => None,
        })
    }

    fn alias_decl_info(&self, target_name: &str) -> Option<SchemaAliasDecl<'_>> {
        self.declarations.iter().find_map(|decl| match decl {
            ABIDeclaration::Alias {
                name,
                custom_pack_unpack,
                ..
            } if name == target_name => Some(SchemaAliasDecl {
                custom_pack_unpack: custom_pack_unpack.as_ref(),
            }),
            _ => None,
        })
    }

    fn enum_decl_info(&self, target_name: &str) -> Option<SchemaEnumDecl<'_>> {
        self.declarations.iter().find_map(|decl| match decl {
            ABIDeclaration::Enum {
                name,
                encoded_as_ty_idx,
                members,
                custom_pack_unpack,
                ..
            } if name == target_name => Some(SchemaEnumDecl {
                name: name.clone(),
                encoded_as_ty_idx: *encoded_as_ty_idx,
                members: members
                    .iter()
                    .map(|member| SchemaEnumMember {
                        name: member.name.clone(),
                        value: member.value.clone(),
                    })
                    .collect(),
                custom_pack_unpack: custom_pack_unpack.as_ref(),
            }),
            _ => None,
        })
    }

    fn struct_fields_for(&self, ty_idx: TyIdx) -> Option<Vec<SchemaField>> {
        let Ty::StructRef { struct_name, .. } = self.ty_by_idx(ty_idx)? else {
            return None;
        };

        let fields = self.declarations.iter().find_map(|decl| match decl {
            ABIDeclaration::Struct { name, fields, .. } if name == struct_name => Some(fields),
            _ => None,
        })?;

        if let Some(instantiation) = self
            .struct_instantiations
            .iter()
            .find(|instantiation| instantiation.ty_idx == ty_idx)
        {
            if fields.len() != instantiation.monomorphic_fields_ty_idx.len() {
                return None;
            }
            return Some(
                fields
                    .iter()
                    .zip(&instantiation.monomorphic_fields_ty_idx)
                    .map(|(field, &field_ty_idx)| {
                        let (ty_idx, u_label_ty_idx) = field
                            .client_ty_idx
                            .map_or((field_ty_idx, Some(field.ty_idx)), |client_ty_idx| {
                                (client_ty_idx, None)
                            });
                        SchemaField {
                            name: field.name.clone(),
                            ty_idx,
                            u_label_ty_idx,
                        }
                    })
                    .collect(),
            );
        }

        Some(
            fields
                .iter()
                .map(|field| SchemaField {
                    name: field.name.clone(),
                    ty_idx: field.client_ty_idx.unwrap_or(field.ty_idx),
                    u_label_ty_idx: None,
                })
                .collect(),
        )
    }

    fn alias_target_for(&self, ty_idx: TyIdx) -> Option<SchemaAliasTarget> {
        let Ty::AliasRef { alias_name, .. } = self.ty_by_idx(ty_idx)? else {
            return None;
        };

        let declared_target_ty_idx = self.declarations.iter().find_map(|decl| match decl {
            ABIDeclaration::Alias {
                name,
                target_ty_idx,
                ..
            } if name == alias_name => Some(*target_ty_idx),
            _ => None,
        })?;

        if let Some(instantiation) = self
            .alias_instantiations
            .iter()
            .find(|instantiation| instantiation.ty_idx == ty_idx)
        {
            return Some(SchemaAliasTarget {
                ty_idx: instantiation.monomorphic_target_ty_idx,
                u_label_ty_idx: Some(declared_target_ty_idx),
            });
        }

        Some(SchemaAliasTarget {
            ty_idx: declared_target_ty_idx,
            u_label_ty_idx: None,
        })
    }
}

/// Decodes one ABI value from the slice, leaving any following fields unread.
///
/// Callers accepting untrusted schemas should validate their type graph and use
/// [`unpack_from_slice_with_limits`] to bound collection expansion.
pub fn unpack_from_slice<S: UnpackSchema + ?Sized>(
    data: &mut CellSlice<'_>,
    symbols: &S,
    ty_idx: TyIdx,
) -> anyhow::Result<UnpackedValue> {
    unpack_from_slice_with_limits(data, symbols, ty_idx, usize::MAX, usize::MAX)
}

/// Decodes one ABI value within caller-supplied expansion limits.
///
/// `max_values` counts struct fields and collection entries. `max_string_bytes`
/// bounds bytes across decoded strings and object names. The value limit also terminates malformed
/// arrays whose element consumes no bits or references.
/// The caller must separately bound schema depth, identifiers, and cell input.
pub fn unpack_from_slice_with_limits<S: UnpackSchema + ?Sized>(
    data: &mut CellSlice<'_>,
    symbols: &S,
    ty_idx: TyIdx,
    max_values: usize,
    max_string_bytes: usize,
) -> anyhow::Result<UnpackedValue> {
    let mut budget = UnpackBudget {
        values: max_values,
        string_bytes: max_string_bytes,
    };
    unpack_type(data, symbols, ty_idx, None, &mut budget)
}

struct UnpackBudget {
    values: usize,
    string_bytes: usize,
}

impl UnpackBudget {
    fn consume_string_bytes(&mut self, bytes: usize) -> anyhow::Result<()> {
        self.string_bytes = self
            .string_bytes
            .checked_sub(bytes)
            .context("ABI string byte limit exceeded")?;
        Ok(())
    }
}

fn unpack_type<S: UnpackSchema + ?Sized>(
    data: &mut CellSlice<'_>,
    symbols: &S,
    ty_idx: TyIdx,
    u_label_ty_idx: Option<TyIdx>,
    budget: &mut UnpackBudget,
) -> anyhow::Result<UnpackedValue> {
    anyhow::ensure!(budget.values > 0, "ABI value limit exceeded");
    budget.values -= 1;
    let ty = symbols
        .ty_by_idx(ty_idx)
        .ok_or_else(|| anyhow!("ABI ty_idx {ty_idx} was not found"))?;
    match ty {
        Ty::Int => unsupported_type("int"),
        Ty::Bool => Ok(UnpackedValue::Bool(data.load_bit()?)),
        Ty::Cell => Ok(UnpackedValue::Cell(data.load_reference_cloned()?)),
        Ty::Slice => unsupported_type("slice"),
        Ty::Builder => unsupported_type("builder"),
        Ty::Callable => unsupported_type("callable"),
        Ty::String => {
            let cell = data.load_reference_cloned()?;
            let string = unpack_snake_string(cell, budget)?;
            Ok(UnpackedValue::String(string))
        }
        Ty::Coins => Ok(UnpackedValue::Number(data.load_var_bigint(4, false)?)),
        Ty::Void => Ok(UnpackedValue::Void),
        Ty::Address => Ok(UnpackedValue::Address(IntAddr::load_from(data)?)),
        Ty::AddressExt => Ok(match AnyAddr::load_from(data)? {
            AnyAddr::Ext(ext_addr) => UnpackedValue::ExtAddress(ext_addr),
            _ => anyhow::bail!("expected external address for addressExt"),
        }),
        Ty::AddressAny => Ok(match AnyAddr::load_from(data)? {
            AnyAddr::None => UnpackedValue::AddressNone,
            AnyAddr::Ext(ext_addr) => UnpackedValue::ExtAddress(ext_addr),
            AnyAddr::Std(addr) => UnpackedValue::Address(IntAddr::Std(addr)),
            AnyAddr::Var(addr) => UnpackedValue::Address(IntAddr::Var(addr)),
        }),
        Ty::AddressOpt => Ok(match AnyAddr::load_from(data)? {
            AnyAddr::None => UnpackedValue::Null,
            AnyAddr::Std(addr) => UnpackedValue::Address(IntAddr::Std(addr)),
            AnyAddr::Var(addr) => UnpackedValue::Address(IntAddr::Var(addr)),
            AnyAddr::Ext(_) => anyhow::bail!("expected internal address or null for addressOpt"),
        }),
        Ty::UintN { n } => Ok(UnpackedValue::Number(data.load_bigint(*n as u16, false)?)),
        Ty::IntN { n } => Ok(UnpackedValue::Number(data.load_bigint(*n as u16, true)?)),
        Ty::VaruintN { n } => {
            let len_bits = varint_len_bits(*n)?;
            Ok(UnpackedValue::Number(
                data.load_var_bigint(len_bits, false)?,
            ))
        }
        Ty::VarintN { n } => {
            let len_bits = varint_len_bits(*n)?;
            Ok(UnpackedValue::Number(data.load_var_bigint(len_bits, true)?))
        }
        Ty::BitsN { n } => Ok(UnpackedValue::Bits(load_bits(data, *n)?)),
        Ty::ArrayOf { inner_ty_idx } => unpack_array(data, symbols, *inner_ty_idx, budget),
        Ty::Tensor { items_ty_idx } | Ty::ShapedTuple { items_ty_idx } => {
            let mut values = Vec::with_capacity(items_ty_idx.len());
            for &item_ty_idx in items_ty_idx {
                values.push(unpack_type(data, symbols, item_ty_idx, None, budget)?);
            }
            Ok(UnpackedValue::Array(values))
        }
        Ty::NullLiteral => Ok(UnpackedValue::Null),
        Ty::GenericT { name_t } => anyhow::bail!("unresolved generic type {name_t}"),
        Ty::StructRef { struct_name, .. } => {
            unpack_struct(data, symbols, ty_idx, struct_name, budget)
        }
        Ty::EnumRef { enum_name } => unpack_enum(data, symbols, enum_name, budget),
        Ty::AliasRef { alias_name, .. } => unpack_alias(data, symbols, ty_idx, alias_name, budget),
        Ty::Remaining => Ok(UnpackedValue::RemainingBitsAndRefs(remaining_as_cell(
            data,
        )?)),
        Ty::CellOf { inner_ty_idx } => {
            let mut ref_slice = data.load_reference_as_slice()?;
            let value = unpack_type(&mut ref_slice, symbols, *inner_ty_idx, None, budget)?;
            Ok(UnpackedValue::Object {
                name: "Cell".to_owned(),
                fields: vec![("ref".to_owned(), value)],
            })
        }
        Ty::LispListOf { inner_ty_idx } => unpack_lisp_list(data, symbols, *inner_ty_idx, budget),
        Ty::Union { variants, .. } => unpack_union(data, symbols, variants, u_label_ty_idx, budget),
        Ty::Nullable { inner_ty_idx, .. } => {
            if !data.load_bit()? {
                return Ok(UnpackedValue::Null);
            }
            unpack_type(data, symbols, *inner_ty_idx, None, budget)
        }
        Ty::MapKV {
            key_ty_idx,
            value_ty_idx,
        } => unpack_map(data, symbols, *key_ty_idx, *value_ty_idx, budget),
        Ty::Unknown => unsupported_type("unknown"),
    }
}

fn unpack_struct<S: UnpackSchema + ?Sized>(
    data: &mut CellSlice<'_>,
    symbols: &S,
    ty_idx: TyIdx,
    struct_name: &str,
    budget: &mut UnpackBudget,
) -> anyhow::Result<UnpackedValue> {
    let decl = symbols
        .struct_decl_info(struct_name)
        .ok_or_else(|| anyhow!("struct {struct_name} referenced by type was not found"))?;
    ensure_standard_unpack_layout(
        struct_name,
        symbols
            .instantiation_custom_pack_unpack(ty_idx)
            .or(decl.custom_pack_unpack),
    )?;

    if let Some(prefix) = decl.prefix {
        check_prefix(data, prefix.prefix_num, prefix.prefix_len, struct_name)?;
    }

    let struct_fields = symbols
        .struct_fields_for(ty_idx)
        .ok_or_else(|| anyhow!("failed to resolve fields for {struct_name}"))?;
    budget.consume_string_bytes(struct_name.len())?;
    let mut fields = Vec::with_capacity(struct_fields.len());
    for field in &struct_fields {
        budget.consume_string_bytes(field.name.len())?;
        let value = unpack_type(data, symbols, field.ty_idx, field.u_label_ty_idx, budget)
            .with_context(|| format!("failed to decode field {struct_name}.{}", field.name))?;
        fields.push((field.name.clone(), value));
    }

    Ok(UnpackedValue::Object {
        name: struct_name.to_owned(),
        fields,
    })
}

fn unpack_alias<S: UnpackSchema + ?Sized>(
    data: &mut CellSlice<'_>,
    symbols: &S,
    ty_idx: TyIdx,
    alias_name: &str,
    budget: &mut UnpackBudget,
) -> anyhow::Result<UnpackedValue> {
    let decl = symbols
        .alias_decl_info(alias_name)
        .ok_or_else(|| anyhow!("alias {alias_name} referenced by type was not found"))?;
    let custom_pack_unpack = symbols
        .instantiation_custom_pack_unpack(ty_idx)
        .or(decl.custom_pack_unpack);
    if uses_custom_unpack(custom_pack_unpack)
        && let Some(value) = unpack_builtin_custom_alias(data, alias_name)?
    {
        return Ok(value);
    }
    ensure_standard_unpack_layout(alias_name, custom_pack_unpack)?;
    let target = symbols
        .alias_target_for(ty_idx)
        .ok_or_else(|| anyhow!("failed to resolve target for alias {alias_name}"))?;
    unpack_type(data, symbols, target.ty_idx, target.u_label_ty_idx, budget)
}

fn unpack_enum<S: UnpackSchema + ?Sized>(
    data: &mut CellSlice<'_>,
    symbols: &S,
    enum_name: &str,
    budget: &mut UnpackBudget,
) -> anyhow::Result<UnpackedValue> {
    let decl = symbols
        .enum_decl_info(enum_name)
        .ok_or_else(|| anyhow!("enum {enum_name} referenced by type was not found"))?;
    ensure_standard_unpack_layout(enum_name, decl.custom_pack_unpack)?;

    let encoded_ty_idx = parse_enum_encoded_as(symbols, decl.encoded_as_ty_idx)?;
    unpack_type(data, symbols, encoded_ty_idx, None, budget)
}

fn unpack_union<S: UnpackSchema + ?Sized>(
    data: &mut CellSlice<'_>,
    symbols: &S,
    variants: &[UnionVariant],
    u_label_ty_idx: Option<TyIdx>,
    budget: &mut UnpackBudget,
) -> anyhow::Result<UnpackedValue> {
    let variants = resolve_union_variants(symbols, variants, u_label_ty_idx)?;
    for variant in variants {
        if !matches_prefix(data, variant.prefix_num, variant.prefix_len)? {
            continue;
        }

        if variant.prefix_eat_in_place {
            data.skip_first(
                u16::try_from(variant.prefix_len).context("union prefix length exceeds u16")?,
                0,
            )?;
        }

        let value = unpack_type(data, symbols, variant.variant_ty_idx, None, budget)?;
        if !variant.has_value_field {
            return Ok(value);
        }

        budget.consume_string_bytes(variant.label.len())?;
        return Ok(UnpackedValue::Object {
            name: variant.label,
            fields: vec![("value".to_owned(), value)],
        });
    }

    anyhow::bail!("none of union prefixes matched")
}

fn unpack_map<S: UnpackSchema + ?Sized>(
    data: &mut CellSlice<'_>,
    symbols: &S,
    key_ty_idx: TyIdx,
    value_ty_idx: TyIdx,
    budget: &mut UnpackBudget,
) -> anyhow::Result<UnpackedValue> {
    let key_bits = map_key_bit_len(symbols, key_ty_idx)?;
    let dict = Option::<Cell>::load_from(data)?;

    let mut entries = Vec::new();
    for entry in dict::RawIter::new(&dict, key_bits) {
        let (key_data, mut value_slice) = entry?;
        let key = unpack_type(
            &mut key_data.as_data_slice(),
            symbols,
            key_ty_idx,
            None,
            budget,
        )
        .context("failed to decode map key")?;
        let value = unpack_type(&mut value_slice, symbols, value_ty_idx, None, budget)
            .context("failed to decode map value")?;
        entries.push((key, value));
    }

    Ok(UnpackedValue::Map(entries))
}

fn unpack_array<S: UnpackSchema + ?Sized>(
    data: &mut CellSlice<'_>,
    symbols: &S,
    inner_ty_idx: TyIdx,
    budget: &mut UnpackBudget,
) -> anyhow::Result<UnpackedValue> {
    let expected_len = usize::try_from(data.load_uint(8)?).context("array length exceeds usize")?;
    let mut head = Option::<Cell>::load_from(data)?;
    let mut values = Vec::new();

    while let Some(cell) = head {
        let mut chunk = cell.as_slice_allow_exotic();
        head = Option::<Cell>::load_from(&mut chunk)?;
        while chunk.size_bits() != 0 || chunk.size_refs() != 0 {
            values.push(unpack_type(
                &mut chunk,
                symbols,
                inner_ty_idx,
                None,
                budget,
            )?);
        }
    }

    if expected_len != values.len() {
        anyhow::bail!(
            "mismatch array binary data: expected {expected_len} elements, got {}",
            values.len()
        );
    }

    Ok(UnpackedValue::Array(values))
}

fn unpack_lisp_list<S: UnpackSchema + ?Sized>(
    data: &mut CellSlice<'_>,
    symbols: &S,
    inner_ty_idx: TyIdx,
    budget: &mut UnpackBudget,
) -> anyhow::Result<UnpackedValue> {
    let mut head_cell = data.load_reference_cloned()?;
    let mut values = Vec::new();

    loop {
        let mut head = head_cell.as_slice_allow_exotic();
        if head.size_refs() == 0 {
            break;
        }
        let tail = head.load_reference_cloned()?;
        let value = unpack_type(&mut head, symbols, inner_ty_idx, None, budget)?;
        ensure_fully_consumed(&head, "lisp_list item")?;
        values.insert(0, value);
        head_cell = tail;
    }

    Ok(UnpackedValue::Array(values))
}

fn ensure_standard_unpack_layout(
    type_name: &str,
    custom_pack_unpack: Option<&ABICustomPackUnpack>,
) -> anyhow::Result<()> {
    if uses_custom_unpack(custom_pack_unpack) {
        anyhow::bail!("cannot decode {type_name} because it uses custom pack/unpack");
    }
    Ok(())
}

fn uses_custom_unpack(custom_pack_unpack: Option<&ABICustomPackUnpack>) -> bool {
    custom_pack_unpack.is_some_and(|custom| custom.unpack_from_slice.unwrap_or(false))
}

fn unpack_builtin_custom_alias(
    data: &mut CellSlice<'_>,
    alias_name: &str,
) -> anyhow::Result<Option<UnpackedValue>> {
    let len_bits = match alias_name {
        "TlbVarUint7" => 3,
        "TlbVarUint3" => 2,
        _ => return Ok(None),
    };

    Ok(Some(UnpackedValue::Number(
        data.load_var_bigint(len_bits, false)?,
    )))
}

fn check_prefix(
    data: &mut CellSlice<'_>,
    prefix_num: u64,
    prefix_len: i32,
    type_name: &str,
) -> anyhow::Result<()> {
    let prefix_len = u16::try_from(prefix_len).context("negative prefix length")?;
    let actual = data.load_uint(prefix_len)?;
    if actual != prefix_num {
        anyhow::bail!(
            "incorrect prefix for '{type_name}': expected 0x{prefix_num:x}, got 0x{actual:x}"
        );
    }
    Ok(())
}

fn matches_prefix(
    data: &CellSlice<'_>,
    prefix_num: u64,
    prefix_len: usize,
) -> anyhow::Result<bool> {
    let prefix_len = u16::try_from(prefix_len).context("union prefix length exceeds u16")?;
    if !data.has_remaining(prefix_len, 0) {
        return Ok(false);
    }
    Ok(data.get_uint(0, prefix_len)? == prefix_num)
}

fn varint_len_bits(n: u32) -> anyhow::Result<u16> {
    if !n.is_power_of_two() {
        anyhow::bail!("invalid variadic integer size {n}");
    }
    Ok(n.ilog2() as u16)
}

fn load_bits(data: &mut CellSlice<'_>, bits: u32) -> anyhow::Result<(Vec<u8>, usize)> {
    let bits = data.load_prefix(u16::try_from(bits).context("bits width exceeds u16")?, 0)?;
    let bytes = bits.size_bits().div_ceil(8) as usize;
    let mut raw = vec![0; bytes];
    bits.get_raw(0, &mut raw, bits.size_bits())?;
    Ok((raw, bits.size_bits() as usize))
}

fn remaining_as_cell(data: &mut CellSlice<'_>) -> anyhow::Result<Cell> {
    let mut builder = CellBuilder::new();
    builder.store_slice(data.load_remaining())?;
    Ok(builder.build()?)
}

fn ensure_fully_consumed(data: &CellSlice<'_>, what: &str) -> anyhow::Result<()> {
    if data.size_bits() == 0 && data.size_refs() == 0 {
        return Ok(());
    }
    anyhow::bail!("{what} was not fully consumed")
}

fn unsupported_type(name: &str) -> anyhow::Result<UnpackedValue> {
    anyhow::bail!("cannot decode unsupported Tolk type {name}")
}

fn parse_enum_encoded_as<S: UnpackSchema + ?Sized>(
    symbols: &S,
    encoded_as_ty_idx: TyIdx,
) -> anyhow::Result<TyIdx> {
    let encoded_as = symbols
        .ty_by_idx(encoded_as_ty_idx)
        .ok_or_else(|| anyhow!("ABI ty_idx {encoded_as_ty_idx} was not found"))?;
    match encoded_as {
        Ty::Bool
        | Ty::Coins
        | Ty::UintN { .. }
        | Ty::IntN { .. }
        | Ty::VaruintN { .. }
        | Ty::VarintN { .. } => Ok(encoded_as_ty_idx),
        _ => anyhow::bail!(
            "unsupported enum encoding {}",
            render_ty(symbols, encoded_as_ty_idx)
        ),
    }
}

fn unpack_snake_string(mut cell: Cell, budget: &mut UnpackBudget) -> anyhow::Result<String> {
    let mut bytes = Vec::new();
    loop {
        let mut slice = cell.as_slice()?;
        let bits = slice.size_bits();
        anyhow::ensure!(bits.is_multiple_of(8), "expected snake string");
        let len = usize::from(bits / 8);
        budget.consume_string_bytes(len)?;
        let offset = bytes.len();
        bytes.resize(offset + len, 0);
        slice.load_raw(&mut bytes[offset..], bits)?;
        if slice.size_refs() == 0 {
            break;
        }
        cell = slice.load_reference_cloned()?;
    }
    String::from_utf8(bytes).context("expected UTF-8 snake string")
}

fn map_key_bit_len<S: UnpackSchema + ?Sized>(symbols: &S, ty_idx: TyIdx) -> anyhow::Result<u16> {
    let ty = symbols
        .ty_by_idx(ty_idx)
        .ok_or_else(|| anyhow!("ABI ty_idx {ty_idx} was not found"))?;
    match ty {
        Ty::Bool => Ok(1),
        Ty::BitsN { n } | Ty::IntN { n } | Ty::UintN { n } => {
            u16::try_from(*n).context("map key width exceeds u16")
        }
        Ty::Address => Ok(StdAddr::BITS_WITHOUT_ANYCAST),
        Ty::AliasRef { alias_name, .. } => {
            let decl = symbols
                .alias_decl_info(alias_name)
                .ok_or_else(|| anyhow!("alias {alias_name} referenced by type was not found"))?;
            ensure_standard_unpack_layout(
                alias_name,
                symbols
                    .instantiation_custom_pack_unpack(ty_idx)
                    .or(decl.custom_pack_unpack),
            )?;
            let target = symbols
                .alias_target_for(ty_idx)
                .ok_or_else(|| anyhow!("failed to resolve target for alias {alias_name}"))?;
            map_key_bit_len(symbols, target.ty_idx)
        }
        Ty::EnumRef { enum_name } => {
            let decl = symbols
                .enum_decl_info(enum_name)
                .ok_or_else(|| anyhow!("enum {enum_name} referenced by type was not found"))?;
            ensure_standard_unpack_layout(enum_name, decl.custom_pack_unpack)?;
            map_key_bit_len(
                symbols,
                parse_enum_encoded_as(symbols, decl.encoded_as_ty_idx)?,
            )
        }
        _ => anyhow::bail!("unsupported map key type {}", render_ty(symbols, ty_idx)),
    }
}

#[derive(Clone)]
struct ResolvedUnionVariant {
    variant_ty_idx: TyIdx,
    prefix_num: u64,
    prefix_len: usize,
    prefix_eat_in_place: bool,
    label: String,
    has_value_field: bool,
}

fn resolve_union_variants<S: UnpackSchema + ?Sized>(
    symbols: &S,
    variants: &[UnionVariant],
    u_label_ty_idx: Option<TyIdx>,
) -> anyhow::Result<Vec<ResolvedUnionVariant>> {
    let generic_variants = u_label_ty_idx.and_then(|ty_idx| match symbols.ty_by_idx(ty_idx) {
        Some(Ty::Union {
            variants: label_variants,
            ..
        }) if label_variants.len() == variants.len() => Some(
            label_variants
                .iter()
                .map(|variant| variant.variant_ty_idx)
                .collect::<Vec<_>>(),
        ),
        _ => None,
    });

    let mut simple_labels = Vec::with_capacity(variants.len());
    let mut concrete_variants = Vec::with_capacity(variants.len());
    let mut label_variants = Vec::with_capacity(variants.len());
    for (idx, variant) in variants.iter().enumerate() {
        let label_ty_idx = generic_variants
            .as_ref()
            .and_then(|variants| variants.get(idx))
            .copied()
            .unwrap_or(variant.variant_ty_idx);
        simple_labels.push(union_label_simple(symbols, label_ty_idx)?);
        concrete_variants.push(variant.variant_ty_idx);
        label_variants.push(label_ty_idx);
    }

    let has_duplicates = simple_labels
        .iter()
        .enumerate()
        .any(|(idx, label)| simple_labels[..idx].contains(label));

    variants
        .iter()
        .zip(concrete_variants)
        .zip(label_variants)
        .zip(simple_labels)
        .map(
            |(((variant, concrete_ty_idx), label_ty_idx), simple_label)| {
                let is_null = matches!(symbols.ty_by_idx(label_ty_idx), Some(Ty::NullLiteral));
                Ok(ResolvedUnionVariant {
                    variant_ty_idx: concrete_ty_idx,
                    prefix_num: variant.prefix_num,
                    prefix_len: variant.prefix_len,
                    prefix_eat_in_place: variant.is_prefix_implicit.unwrap_or(false),
                    label: if is_null {
                        String::new()
                    } else if has_duplicates {
                        render_ty(symbols, label_ty_idx)
                    } else {
                        simple_label
                    },
                    has_value_field: !is_null
                        && (has_duplicates || !type_has_own_label(symbols, label_ty_idx)?),
                })
            },
        )
        .collect()
}

fn union_label_simple<S: UnpackSchema + ?Sized>(
    symbols: &S,
    ty_idx: TyIdx,
) -> anyhow::Result<String> {
    let ty = symbols
        .ty_by_idx(ty_idx)
        .ok_or_else(|| anyhow!("ABI ty_idx {ty_idx} was not found"))?;
    Ok(match ty {
        Ty::Int => "int".to_owned(),
        Ty::IntN { n } => format!("int{n}"),
        Ty::UintN { n } => format!("uint{n}"),
        Ty::VarintN { n } => format!("varint{n}"),
        Ty::VaruintN { n } => format!("varuint{n}"),
        Ty::Coins => "coins".to_owned(),
        Ty::Bool => "bool".to_owned(),
        Ty::Cell => "cell".to_owned(),
        Ty::Builder => "builder".to_owned(),
        Ty::Slice => "slice".to_owned(),
        Ty::Remaining => "RemainingBitsAndRefs".to_owned(),
        Ty::Address => "address".to_owned(),
        Ty::AddressOpt => "address?".to_owned(),
        Ty::AddressExt => "ext_address".to_owned(),
        Ty::AddressAny => "any_address".to_owned(),
        Ty::BitsN { n } => format!("bits{n}"),
        Ty::NullLiteral => "null".to_owned(),
        Ty::Callable => "callable".to_owned(),
        Ty::Void => "void".to_owned(),
        Ty::Nullable { inner_ty_idx, .. } => {
            format!("{}?", union_label_simple(symbols, *inner_ty_idx)?)
        }
        Ty::CellOf { .. } => "Cell".to_owned(),
        Ty::Tensor { .. } | Ty::ShapedTuple { .. } => "tensor".to_owned(),
        Ty::MapKV { .. } => "map".to_owned(),
        Ty::EnumRef { enum_name } => enum_name.clone(),
        Ty::StructRef { struct_name, .. } => struct_name.clone(),
        Ty::AliasRef { alias_name, .. } => {
            let target = symbols
                .alias_target_for(ty_idx)
                .ok_or_else(|| anyhow!("failed to resolve target for alias {alias_name}"))?;
            union_label_simple(symbols, target.ty_idx)?
        }
        Ty::GenericT { name_t } => name_t.clone(),
        Ty::Union { variants, .. } => variants
            .iter()
            .map(|variant| union_label_simple(symbols, variant.variant_ty_idx))
            .collect::<anyhow::Result<Vec<_>>>()?
            .join("|"),
        Ty::ArrayOf { .. } => "array".to_owned(),
        Ty::LispListOf { .. } => "lisp_list".to_owned(),
        Ty::Unknown => "unknown".to_owned(),
        Ty::String => "string".to_owned(),
    })
}

fn type_has_own_label<S: UnpackSchema + ?Sized>(
    symbols: &S,
    ty_idx: TyIdx,
) -> anyhow::Result<bool> {
    let ty = symbols
        .ty_by_idx(ty_idx)
        .ok_or_else(|| anyhow!("ABI ty_idx {ty_idx} was not found"))?;
    Ok(match ty {
        Ty::StructRef { .. } => true,
        Ty::AliasRef { alias_name, .. } => {
            let target = symbols
                .alias_target_for(ty_idx)
                .ok_or_else(|| anyhow!("failed to resolve target for alias {alias_name}"))?;
            type_has_own_label(symbols, target.ty_idx)?
        }
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi::{
        ABIDeclaration, ABIEnumMember, ABIInternalMessage, ABIOpcode, ABIStorage, ABIStructField,
        AliasInstantiation, ContractABI, StructInstantiation, UnionVariant,
    };
    use expect_test::{Expect, expect};
    use rston::cell::CellDataBuilder;
    use rston::cell::{CellBuilder, CellFamily, Store};
    use rston::dict::{DictKey, StoreDictKey};
    use rston::error::Error;
    use rston::models::{AnyAddr, ExtAddr, StdAddr};

    fn empty_abi() -> ContractABI {
        ContractABI {
            abi_schema_version: "1".to_owned(),
            contract_name: "Test".to_owned(),
            author: String::new(),
            version: String::new(),
            description: String::new(),
            unique_types: Vec::new(),
            struct_instantiations: Vec::new(),
            alias_instantiations: Vec::new(),
            declarations: Vec::new(),
            incoming_messages: Vec::new(),
            incoming_external: Vec::new(),
            outgoing_messages: Vec::new(),
            emitted_events: Vec::new(),
            storage: ABIStorage {
                storage_ty_idx: None,
                storage_at_deployment_ty_idx: None,
            },
            get_methods: Vec::new(),
            thrown_errors: Vec::new(),
            compiler_name: "tolk".to_owned(),
            compiler_version: "0".to_owned(),
        }
    }

    #[test]
    fn decoding_limits_cover_shared_strings_and_nested_values() -> anyhow::Result<()> {
        let mut abi = empty_abi();
        abi.unique_types = vec![
            Ty::String,
            Ty::Tensor {
                items_ty_idx: vec![0, 0],
            },
        ];
        let mut text = CellBuilder::new();
        text.store_raw(b"hello", 40)?;
        let text = text.build()?;
        let root = CellBuilder::build_from((&text, &text))?;
        let mut rows = Vec::new();
        for (values, bytes) in [(3, 10), (2, 10), (3, 9)] {
            let result =
                unpack_from_slice_with_limits(&mut root.as_slice()?, &abi, 1, values, bytes);
            rows.push(match result {
                Ok(value) => format!("{value:?}"),
                Err(error) => format!("{error:#}"),
            });
        }
        expect![[r#"
            Array([String("hello"), String("hello")])
            ABI value limit exceeded
            ABI string byte limit exceeded"#]]
        .assert_eq(&rows.join("\n"));
        Ok(())
    }

    fn add_ty(abi: &mut ContractABI, ty: Ty) -> TyIdx {
        if let Some(idx) = abi.unique_types.iter().position(|existing| existing == &ty) {
            return idx;
        }
        let idx = abi.unique_types.len();
        abi.unique_types.push(ty);
        idx
    }

    fn struct_ref(abi: &mut ContractABI, struct_name: &str) -> TyIdx {
        add_ty(
            abi,
            Ty::StructRef {
                struct_name: struct_name.to_owned(),
                type_args_ty_idx: None,
            },
        )
    }

    fn enum_ref(abi: &mut ContractABI, enum_name: &str) -> TyIdx {
        add_ty(
            abi,
            Ty::EnumRef {
                enum_name: enum_name.to_owned(),
            },
        )
    }

    fn alias_ref(abi: &mut ContractABI, alias_name: &str) -> TyIdx {
        add_ty(
            abi,
            Ty::AliasRef {
                alias_name: alias_name.to_owned(),
                type_args_ty_idx: None,
            },
        )
    }

    fn custom_pack_unpack() -> ABICustomPackUnpack {
        ABICustomPackUnpack {
            pack_to_builder: Some(true),
            unpack_from_slice: Some(true),
        }
    }

    #[test]
    fn custom_instantiation_unpack_flags_apply_to_abi_and_source_map() {
        use serde_json::json;

        let mut input = serde_json::to_value(empty_abi()).unwrap();
        input["files"] = json!([]);
        input["functions"] = json!([]);
        input["unique_types"] = json!([
            {"kind": "genericT", "name_t": "T"},
            {"kind": "uintN", "n": 8},
            {"kind": "StructRef", "struct_name": "Boxed", "type_args_ty_idx": [0]},
            {"kind": "StructRef", "struct_name": "Boxed", "type_args_ty_idx": [1]},
            {"kind": "AliasRef", "alias_name": "Value", "type_args_ty_idx": [0]},
            {"kind": "AliasRef", "alias_name": "Value", "type_args_ty_idx": [1]},
            {"kind": "mapKV", "key_ty_idx": 5, "value_ty_idx": 1},
            {"kind": "bool"},
            {"kind": "StructRef", "struct_name": "Boxed", "type_args_ty_idx": [7]},
            {"kind": "AliasRef", "alias_name": "Value", "type_args_ty_idx": [7]}
        ]);
        input["declarations"] = json!([
            {
                "kind": "struct", "name": "Boxed", "ty_idx": 2,
                "type_params": ["T"], "ident_loc": [0, 0, 0, 0, 0],
                "fields": [{"name": "value", "ty_idx": 0}]
            },
            {
                "kind": "alias", "name": "Value", "ty_idx": 4,
                "type_params": ["T"], "ident_loc": [0, 0, 0, 0, 0], "target_ty_idx": 0
            }
        ]);
        input["struct_instantiations"] = json!([
            {"ty_idx": 8, "struct_name": "Boxed<bool>", "monomorphic_fields_ty_idx": [7]},
            {"ty_idx": 3, "struct_name": "Boxed<uint8>", "monomorphic_fields_ty_idx": [1]}
        ]);
        input["alias_instantiations"] = json!([
            {"ty_idx": 9, "alias_name": "Value<bool>", "monomorphic_target_ty_idx": 7},
            {"ty_idx": 5, "alias_name": "Value<uint8>", "monomorphic_target_ty_idx": 1}
        ]);

        for (declaration_flags, instantiation_flags, rejects_unpack) in [
            (json!(null), json!({"unpack_from_slice": true}), true),
            (
                json!(null),
                json!({"pack_to_builder": true, "unpack_from_slice": true}),
                true,
            ),
            (json!(null), json!({"pack_to_builder": true}), false),
            (json!(null), json!({"unpack_from_slice": false}), false),
            (json!({"unpack_from_slice": true}), json!(null), true),
            (
                json!({"unpack_from_slice": true}),
                json!({"unpack_from_slice": false}),
                false,
            ),
        ] {
            for decl in input["declarations"].as_array_mut().unwrap() {
                decl["custom_pack_unpack"] = declaration_flags.clone();
            }
            for table in ["struct_instantiations", "alias_instantiations"] {
                input[table][1]["custom_pack_unpack"] = instantiation_flags.clone();
            }
            let abi: ContractABI = serde_json::from_value(input.clone()).unwrap();
            let source_map: SourceMap = serde_json::from_value(input.clone()).unwrap();
            let mut builder = CellBuilder::new();
            builder.store_uint(42, 8).unwrap();
            let cell = builder.build().unwrap();

            for symbols in [&abi as &dyn UnpackSchema, &source_map as &dyn UnpackSchema] {
                for (ty_idx, name) in [(3, "Boxed"), (5, "Value")] {
                    let mut slice = cell.as_slice_allow_exotic();
                    let result = unpack_from_slice(&mut slice, symbols, ty_idx);
                    if rejects_unpack {
                        assert_eq!(
                            result.unwrap_err().to_string(),
                            format!("cannot decode {name} because it uses custom pack/unpack")
                        );
                        assert_eq!(slice.size_bits(), 8, "rejection must not consume data");
                    } else {
                        result.unwrap();
                        assert_eq!(slice.size_bits(), 0);
                    }
                }

                // Map keys must reject custom alias layouts even for an empty dictionary.
                let mut slice = cell.as_slice_allow_exotic();
                let result = unpack_from_slice(&mut slice, symbols, 6);
                if rejects_unpack {
                    assert!(
                        result
                            .unwrap_err()
                            .to_string()
                            .contains("custom pack/unpack")
                    );
                } else {
                    assert!(
                        matches!(result.unwrap(), UnpackedValue::Map(entries) if entries.is_empty())
                    );
                }

                // Hooks on one specialization must not leak to another with the same name.
                if declaration_flags.is_null() {
                    for ty_idx in [8, 9] {
                        let mut slice = cell.as_slice_allow_exotic();
                        unpack_from_slice(&mut slice, symbols, ty_idx).unwrap();
                        assert_eq!(slice.size_bits(), 7);
                    }
                }
            }
        }
    }

    fn store_test_tlb_varuint(builder: &mut CellBuilder, len_bits: u16, byte_len: u64, value: u64) {
        builder.store_uint(byte_len, len_bits).unwrap();
        if byte_len > 0 {
            builder
                .store_uint(value, u16::try_from(byte_len * 8).unwrap())
                .unwrap();
        }
    }

    fn build_snake_bytes_cell(bytes: &[u8]) -> Cell {
        let total_bits = bytes.len() * 8;
        if total_bits <= 1015 {
            let mut builder = CellBuilder::new();
            builder.store_raw(bytes, total_bits as u16).unwrap();
            return builder.build().unwrap();
        }

        let mut remaining_bytes = bytes;
        let mut cell_data = Vec::new();
        while !remaining_bytes.is_empty() {
            let chunk_size = std::cmp::min(remaining_bytes.len(), 126);
            let chunk = &remaining_bytes[..chunk_size];
            cell_data.push((chunk, chunk.len() * 8));
            remaining_bytes = &remaining_bytes[chunk_size..];
        }

        let mut next_cell: Option<Cell> = None;
        for (chunk, bits) in cell_data.into_iter().rev() {
            let mut builder = CellBuilder::new();
            builder.store_raw(chunk, bits as u16).unwrap();
            if let Some(next) = next_cell {
                builder.store_reference(next).unwrap();
            }
            next_cell = Some(builder.build().unwrap());
        }
        next_cell.unwrap()
    }

    fn assert_unpacked_snapshot(data: &UnpackedValue, expected: Expect) {
        expected.assert_eq(&format!("{data:#?}\n"));
    }

    fn build_ts_array_u8_cell(values: &[u8], declared_len: u8) -> Cell {
        let mut head: Option<Cell> = None;
        for &value in values.iter().rev() {
            let mut chunk = CellBuilder::new();
            head.take()
                .store_into(&mut chunk, Cell::empty_context())
                .unwrap();
            chunk.store_uint(u64::from(value), 8).unwrap();
            head = Some(chunk.build().unwrap());
        }

        let mut builder = CellBuilder::new();
        builder.store_uint(u64::from(declared_len), 8).unwrap();
        head.store_into(&mut builder, Cell::empty_context())
            .unwrap();
        builder.build().unwrap()
    }

    fn build_ts_lisp_list_u8_cell(values: &[u8]) -> Cell {
        let mut tail = CellBuilder::new().build().unwrap();
        for &value in values {
            let mut item = CellBuilder::new();
            item.store_uint(u64::from(value), 8).unwrap();
            item.store_reference(tail).unwrap();
            tail = item.build().unwrap();
        }

        let mut builder = CellBuilder::new();
        builder.store_reference(tail).unwrap();
        builder.build().unwrap()
    }

    #[test]
    fn decodes_struct_with_prefix_and_fields() {
        let mut abi = empty_abi();
        let body_ty_idx = struct_ref(&mut abi, "MyMessage");
        let query_ty_idx = add_ty(&mut abi, Ty::UintN { n: 64 });
        let flag_ty_idx = add_ty(&mut abi, Ty::Bool);
        abi.declarations = vec![ABIDeclaration::Struct {
            name: "MyMessage".to_owned(),
            ty_idx: body_ty_idx,
            type_params: None,
            prefix: Some(ABIOpcode {
                prefix_num: 0x12345678,
                prefix_len: 32,
            }),
            fields: vec![
                ABIStructField {
                    name: "queryId".to_owned(),
                    ty_idx: query_ty_idx,
                    client_ty_idx: None,
                    default_value: None,
                    description: String::new(),
                },
                ABIStructField {
                    name: "flag".to_owned(),
                    ty_idx: flag_ty_idx,
                    client_ty_idx: None,
                    default_value: None,
                    description: String::new(),
                },
            ],
            custom_pack_unpack: None,
            description: String::new(),
        }];
        abi.incoming_messages = vec![ABIInternalMessage { body_ty_idx }];

        let mut builder = CellBuilder::new();
        builder.store_uint(0x12345678, 32).unwrap();
        builder.store_uint(7, 64).unwrap();
        builder.store_bit(true).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, body_ty_idx).unwrap();

        let UnpackedValue::Object { name, fields } = data else {
            panic!("expected object");
        };
        assert_eq!(name, "MyMessage");
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].0, "queryId");
        assert!(matches!(fields[0].1, UnpackedValue::Number(_)));
        assert_eq!(fields[1].0, "flag");
        assert!(matches!(fields[1].1, UnpackedValue::Bool(true)));
        assert_eq!(slice.size_bits(), 0);
    }

    #[test]
    fn decodes_address_any_and_map() {
        let mut abi = empty_abi();
        let payload_ty_idx = struct_ref(&mut abi, "Payload");
        let owner_ty_idx = add_ty(&mut abi, Ty::AddressAny);
        let key_ty_idx = add_ty(&mut abi, Ty::UintN { n: 8 });
        let value_ty_idx = add_ty(&mut abi, Ty::Bool);
        let map_ty_idx = add_ty(
            &mut abi,
            Ty::MapKV {
                key_ty_idx,
                value_ty_idx,
            },
        );
        abi.declarations = vec![ABIDeclaration::Struct {
            name: "Payload".to_owned(),
            ty_idx: payload_ty_idx,
            type_params: None,
            prefix: None,
            fields: vec![
                ABIStructField {
                    name: "owner".to_owned(),
                    ty_idx: owner_ty_idx,
                    client_ty_idx: None,
                    default_value: None,
                    description: String::new(),
                },
                ABIStructField {
                    name: "items".to_owned(),
                    ty_idx: map_ty_idx,
                    client_ty_idx: None,
                    default_value: None,
                    description: String::new(),
                },
            ],
            custom_pack_unpack: None,
            description: String::new(),
        }];

        let owner = ExtAddr::new(8, vec![0xaa]).unwrap();
        let mut map = dict::Dict::<u8, bool>::new();
        map.set(1, true).unwrap();
        map.set(2, false).unwrap();

        let mut builder = CellBuilder::new();
        AnyAddr::Ext(owner)
            .store_into(&mut builder, Cell::empty_context())
            .unwrap();
        map.store_into(&mut builder, Cell::empty_context()).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, payload_ty_idx).unwrap();

        assert!(matches!(data, UnpackedValue::Object { .. }));
    }

    #[test]
    fn decodes_map_with_bits264_key_and_void_value() {
        #[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
        struct Bits264([u8; 33]);

        impl DictKey for Bits264 {
            const BITS: u16 = 264;
        }

        impl StoreDictKey for Bits264 {
            fn store_into_data(&self, data: &mut CellDataBuilder) -> Result<(), Error> {
                data.store_raw(&self.0, Self::BITS)
            }
        }

        let mut abi = empty_abi();
        let key_ty_idx = add_ty(&mut abi, Ty::BitsN { n: 264 });
        let value_ty_idx = add_ty(&mut abi, Ty::Void);
        let map_ty_idx = add_ty(
            &mut abi,
            Ty::MapKV {
                key_ty_idx,
                value_ty_idx,
            },
        );
        let mut map = dict::Dict::<Bits264, ()>::new();
        map.set(Bits264([0x11; 33]), ()).unwrap();

        let mut builder = CellBuilder::new();
        map.store_into(&mut builder, Cell::empty_context()).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, map_ty_idx).unwrap();

        assert_unpacked_snapshot(
            &data,
            expect![[r"
                Map(
                    [
                        (
                            Bits(
                                (
                                    [
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                        17,
                                    ],
                                    264,
                                ),
                            ),
                            Void,
                        ),
                    ],
                )
            "]],
        );
    }

    #[test]
    fn decodes_auto_prefixed_union() {
        let mut abi = empty_abi();
        let uint8_ty_idx = add_ty(&mut abi, Ty::UintN { n: 8 });
        let uint16_ty_idx = add_ty(&mut abi, Ty::UintN { n: 16 });
        let union_ty_idx = add_ty(
            &mut abi,
            Ty::Union {
                variants: vec![
                    UnionVariant {
                        variant_ty_idx: uint8_ty_idx,
                        prefix_num: 0,
                        prefix_len: 1,
                        is_prefix_implicit: Some(true),
                        stack_type_id: None,
                        stack_width: None,
                    },
                    UnionVariant {
                        variant_ty_idx: uint16_ty_idx,
                        prefix_num: 1,
                        prefix_len: 1,
                        is_prefix_implicit: Some(true),
                        stack_type_id: None,
                        stack_width: None,
                    },
                ],
                stack_width: None,
            },
        );
        let mut builder = CellBuilder::new();
        builder.store_bit(true).unwrap();
        builder.store_uint(99, 16).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, union_ty_idx).unwrap();

        let UnpackedValue::Object { name, fields } = data else {
            panic!("expected object");
        };
        assert_eq!(name, "uint16");
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].0, "value");
        assert!(matches!(fields[0].1, UnpackedValue::Number(_)));
    }

    #[test]
    fn decodes_generic_struct_fields_with_instantiated_types() {
        let mut abi = empty_abi();
        let generic_ty_idx = add_ty(
            &mut abi,
            Ty::GenericT {
                name_t: "T".to_owned(),
            },
        );
        let boxed_generic_ty_idx = add_ty(
            &mut abi,
            Ty::StructRef {
                struct_name: "Boxed".to_owned(),
                type_args_ty_idx: Some(vec![generic_ty_idx]),
            },
        );
        let value_ty_idx = add_ty(&mut abi, Ty::UintN { n: 32 });
        let boxed_uint_ty_idx = add_ty(
            &mut abi,
            Ty::StructRef {
                struct_name: "Boxed".to_owned(),
                type_args_ty_idx: Some(vec![value_ty_idx]),
            },
        );
        abi.struct_instantiations.push(StructInstantiation {
            ty_idx: boxed_uint_ty_idx,
            struct_name: "Boxed".to_owned(),
            monomorphic_fields_ty_idx: vec![value_ty_idx],
            custom_pack_unpack: None,
        });
        abi.declarations = vec![ABIDeclaration::Struct {
            name: "Boxed".to_owned(),
            ty_idx: boxed_generic_ty_idx,
            type_params: Some(vec!["T".to_owned()]),
            prefix: None,
            fields: vec![ABIStructField {
                name: "value".to_owned(),
                ty_idx: generic_ty_idx,
                client_ty_idx: None,
                default_value: None,
                description: String::new(),
            }],
            custom_pack_unpack: None,
            description: String::new(),
        }];

        let mut builder = CellBuilder::new();
        builder.store_uint(7, 32).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, boxed_uint_ty_idx).unwrap();

        let UnpackedValue::Object { name, fields } = data else {
            panic!("expected object");
        };
        assert_eq!(name, "Boxed");
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].0, "value");
        assert!(matches!(fields[0].1, UnpackedValue::Number(_)));
    }

    #[test]
    fn decodes_enum_to_raw_value_like_ts_dynamic_unpack() {
        let mut abi = empty_abi();
        let enum_ty_idx = enum_ref(&mut abi, "Color");
        let encoded_as_ty_idx = add_ty(&mut abi, Ty::UintN { n: 8 });
        abi.declarations = vec![ABIDeclaration::Enum {
            name: "Color".to_owned(),
            ty_idx: enum_ty_idx,
            encoded_as_ty_idx,
            members: vec![
                ABIEnumMember {
                    name: "Red".to_owned(),
                    value: "1".to_owned(),
                    description: String::new(),
                },
                ABIEnumMember {
                    name: "Blue".to_owned(),
                    value: "2".to_owned(),
                    description: String::new(),
                },
            ],
            custom_pack_unpack: None,
            description: String::new(),
        }];

        let mut builder = CellBuilder::new();
        builder.store_uint(2, 8).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, enum_ty_idx).unwrap();

        assert_unpacked_snapshot(
            &data,
            expect![[r"
                Number(
                    2,
                )
            "]],
        );
    }

    #[test]
    fn decodes_bool_encoded_enum_to_raw_value_like_ts_dynamic_unpack() {
        let mut abi = empty_abi();
        let enum_ty_idx = enum_ref(&mut abi, "Toggle");
        let encoded_as_ty_idx = add_ty(&mut abi, Ty::Bool);
        abi.declarations = vec![ABIDeclaration::Enum {
            name: "Toggle".to_owned(),
            ty_idx: enum_ty_idx,
            encoded_as_ty_idx,
            members: vec![
                ABIEnumMember {
                    name: "Off".to_owned(),
                    value: "false".to_owned(),
                    description: String::new(),
                },
                ABIEnumMember {
                    name: "On".to_owned(),
                    value: "true".to_owned(),
                    description: String::new(),
                },
            ],
            custom_pack_unpack: None,
            description: String::new(),
        }];

        let mut builder = CellBuilder::new();
        builder.store_bit(true).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, enum_ty_idx).unwrap();

        assert_unpacked_snapshot(
            &data,
            expect![[r"
                Bool(
                    true,
                )
            "]],
        );
    }

    #[test]
    fn decodes_builtin_tlb_varuint7_custom_alias_override() {
        let mut abi = empty_abi();
        let int_ty_idx = add_ty(&mut abi, Ty::Int);
        let varuint_ty_idx = alias_ref(&mut abi, "TlbVarUint7");
        abi.declarations = vec![ABIDeclaration::Alias {
            name: "TlbVarUint7".to_owned(),
            ty_idx: varuint_ty_idx,
            target_ty_idx: int_ty_idx,
            type_params: None,
            custom_pack_unpack: Some(custom_pack_unpack()),
            description: String::new(),
        }];

        let mut builder = CellBuilder::new();
        store_test_tlb_varuint(&mut builder, 3, 2, 65_535);
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, varuint_ty_idx).unwrap();

        expect![[r"
            Number(
                65535,
            )
            remaining_bits=0
        "]]
        .assert_eq(&format!(
            "{data:#?}\nremaining_bits={}\n",
            slice.size_bits()
        ));
    }

    #[test]
    fn decodes_builtin_tlb_varuint3_custom_alias_override() {
        let mut abi = empty_abi();
        let int_ty_idx = add_ty(&mut abi, Ty::Int);
        let varuint_ty_idx = alias_ref(&mut abi, "TlbVarUint3");
        abi.declarations = vec![ABIDeclaration::Alias {
            name: "TlbVarUint3".to_owned(),
            ty_idx: varuint_ty_idx,
            target_ty_idx: int_ty_idx,
            type_params: None,
            custom_pack_unpack: Some(custom_pack_unpack()),
            description: String::new(),
        }];

        let mut builder = CellBuilder::new();
        store_test_tlb_varuint(&mut builder, 2, 3, 16_777_215);
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, varuint_ty_idx).unwrap();

        expect![[r"
            Number(
                16777215,
            )
            remaining_bits=0
        "]]
        .assert_eq(&format!(
            "{data:#?}\nremaining_bits={}\n",
            slice.size_bits()
        ));
    }

    #[test]
    fn decodes_cell_of_struct_with_builtin_tlb_varuint_custom_aliases() {
        let mut abi = empty_abi();
        let int_ty_idx = add_ty(&mut abi, Ty::Int);
        let varuint7_ty_idx = alias_ref(&mut abi, "TlbVarUint7");
        let varuint3_ty_idx = alias_ref(&mut abi, "TlbVarUint3");
        let gas_record_ty_idx = struct_ref(&mut abi, "GasRecord");
        let cell_of_gas_record_ty_idx = add_ty(
            &mut abi,
            Ty::CellOf {
                inner_ty_idx: gas_record_ty_idx,
            },
        );
        abi.declarations = vec![
            ABIDeclaration::Alias {
                name: "TlbVarUint7".to_owned(),
                ty_idx: varuint7_ty_idx,
                target_ty_idx: int_ty_idx,
                type_params: None,
                custom_pack_unpack: Some(custom_pack_unpack()),
                description: String::new(),
            },
            ABIDeclaration::Alias {
                name: "TlbVarUint3".to_owned(),
                ty_idx: varuint3_ty_idx,
                target_ty_idx: int_ty_idx,
                type_params: None,
                custom_pack_unpack: Some(custom_pack_unpack()),
                description: String::new(),
            },
            ABIDeclaration::Struct {
                name: "GasRecord".to_owned(),
                ty_idx: gas_record_ty_idx,
                type_params: None,
                prefix: None,
                fields: vec![
                    ABIStructField {
                        name: "gasUsed".to_owned(),
                        ty_idx: varuint7_ty_idx,
                        client_ty_idx: None,
                        default_value: None,
                        description: String::new(),
                    },
                    ABIStructField {
                        name: "gasCredit".to_owned(),
                        ty_idx: varuint3_ty_idx,
                        client_ty_idx: None,
                        default_value: None,
                        description: String::new(),
                    },
                ],
                custom_pack_unpack: None,
                description: String::new(),
            },
        ];

        let mut ref_builder = CellBuilder::new();
        store_test_tlb_varuint(&mut ref_builder, 3, 1, 118);
        store_test_tlb_varuint(&mut ref_builder, 2, 2, 1_024);
        let mut builder = CellBuilder::new();
        builder
            .store_reference(ref_builder.build().unwrap())
            .unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, cell_of_gas_record_ty_idx).unwrap();

        expect![[r#"
            Object {
                name: "Cell",
                fields: [
                    (
                        "ref",
                        Object {
                            name: "GasRecord",
                            fields: [
                                (
                                    "gasUsed",
                                    Number(
                                        118,
                                    ),
                                ),
                                (
                                    "gasCredit",
                                    Number(
                                        1024,
                                    ),
                                ),
                            ],
                        },
                    ),
                ],
            }
            remaining_bits=0
        "#]]
        .assert_eq(&format!(
            "{data:#?}\nremaining_bits={}\n",
            slice.size_bits()
        ));
    }

    #[test]
    fn decodes_address_opt_none() {
        let mut abi = empty_abi();
        let ty_idx = add_ty(&mut abi, Ty::AddressOpt);
        let mut builder = CellBuilder::new();
        builder.store_uint(0, 2).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, ty_idx).unwrap();
        assert!(matches!(data, UnpackedValue::Null));
    }

    #[test]
    fn decodes_internal_address_any() {
        let mut abi = empty_abi();
        let ty_idx = add_ty(&mut abi, Ty::AddressAny);
        let mut builder = CellBuilder::new();
        StdAddr::new(0, Default::default())
            .store_into(&mut builder, Cell::empty_context())
            .unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, ty_idx).unwrap();
        assert!(matches!(data, UnpackedValue::Address(_)));
    }

    #[test]
    fn decodes_address_any_none() {
        let mut abi = empty_abi();
        let ty_idx = add_ty(&mut abi, Ty::AddressAny);
        let mut builder = CellBuilder::new();
        builder.store_uint(0, 2).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, ty_idx).unwrap();

        assert_unpacked_snapshot(
            &data,
            expect![[r"
                AddressNone
            "]],
        );
    }

    #[test]
    fn decodes_array_of_from_ts_chunked_layout() {
        let mut abi = empty_abi();
        let item_ty_idx = add_ty(&mut abi, Ty::UintN { n: 8 });
        let array_ty_idx = add_ty(
            &mut abi,
            Ty::ArrayOf {
                inner_ty_idx: item_ty_idx,
            },
        );
        let cell = build_ts_array_u8_cell(&[1, 2, 3], 3);
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, array_ty_idx).unwrap();

        assert_unpacked_snapshot(
            &data,
            expect![[r"
                Array(
                    [
                        Number(
                            1,
                        ),
                        Number(
                            2,
                        ),
                        Number(
                            3,
                        ),
                    ],
                )
            "]],
        );
    }

    #[test]
    fn reports_array_length_mismatch_like_ts_dynamic_unpack() {
        let mut abi = empty_abi();
        let item_ty_idx = add_ty(&mut abi, Ty::UintN { n: 8 });
        let array_ty_idx = add_ty(
            &mut abi,
            Ty::ArrayOf {
                inner_ty_idx: item_ty_idx,
            },
        );
        let cell = build_ts_array_u8_cell(&[1, 2], 3);
        let mut slice = cell.as_slice_allow_exotic();

        let error = unpack_from_slice(&mut slice, &abi, array_ty_idx).unwrap_err();

        expect!["mismatch array binary data: expected 3 elements, got 2"]
            .assert_eq(&error.to_string());
    }

    #[test]
    fn decodes_lisp_list_of_from_ts_snaked_layout() {
        let mut abi = empty_abi();
        let item_ty_idx = add_ty(&mut abi, Ty::UintN { n: 8 });
        let list_ty_idx = add_ty(
            &mut abi,
            Ty::LispListOf {
                inner_ty_idx: item_ty_idx,
            },
        );
        let cell = build_ts_lisp_list_u8_cell(&[1, 2, 3]);
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, list_ty_idx).unwrap();

        assert_unpacked_snapshot(
            &data,
            expect![[r"
                Array(
                    [
                        Number(
                            1,
                        ),
                        Number(
                            2,
                        ),
                        Number(
                            3,
                        ),
                    ],
                )
            "]],
        );
    }

    #[test]
    fn decodes_void_without_consuming_bits() {
        let mut abi = empty_abi();
        let ty_idx = add_ty(&mut abi, Ty::Void);
        let mut builder = CellBuilder::new();
        builder.store_bit(true).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, ty_idx).unwrap();

        expect![[r"
            Void
            remaining_bits=1
        "]]
        .assert_eq(&format!(
            "{data:#?}\nremaining_bits={}\n",
            slice.size_bits()
        ));
    }

    #[test]
    fn decodes_cell_of_without_requiring_reference_to_end_parse() {
        let mut abi = empty_abi();
        let item_ty_idx = add_ty(&mut abi, Ty::UintN { n: 8 });
        let cell_of_ty_idx = add_ty(
            &mut abi,
            Ty::CellOf {
                inner_ty_idx: item_ty_idx,
            },
        );
        let mut ref_builder = CellBuilder::new();
        ref_builder.store_uint(1, 8).unwrap();
        ref_builder.store_uint(2, 8).unwrap();
        let mut builder = CellBuilder::new();
        builder
            .store_reference(ref_builder.build().unwrap())
            .unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, cell_of_ty_idx).unwrap();

        assert_unpacked_snapshot(
            &data,
            expect![[r#"
                Object {
                    name: "Cell",
                    fields: [
                        (
                            "ref",
                            Number(
                                1,
                            ),
                        ),
                    ],
                }
            "#]],
        );
    }

    #[test]
    fn decodes_struct_field_with_client_type_like_ts_dynamic_unpack() {
        let mut abi = empty_abi();
        let payload_ty_idx = struct_ref(&mut abi, "Payload");
        let wire_ty_idx = add_ty(&mut abi, Ty::UintN { n: 8 });
        let client_ty_idx = add_ty(&mut abi, Ty::UintN { n: 16 });
        abi.declarations = vec![ABIDeclaration::Struct {
            name: "Payload".to_owned(),
            ty_idx: payload_ty_idx,
            type_params: None,
            prefix: None,
            fields: vec![ABIStructField {
                name: "value".to_owned(),
                ty_idx: wire_ty_idx,
                client_ty_idx: Some(client_ty_idx),
                default_value: None,
                description: String::new(),
            }],
            custom_pack_unpack: None,
            description: String::new(),
        }];
        let mut builder = CellBuilder::new();
        builder.store_uint(0x0102, 16).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, payload_ty_idx).unwrap();

        expect![[r#"
            Object {
                name: "Payload",
                fields: [
                    (
                        "value",
                        Number(
                            258,
                        ),
                    ),
                ],
            }
            remaining_bits=0
        "#]]
        .assert_eq(&format!(
            "{data:#?}\nremaining_bits={}\n",
            slice.size_bits()
        ));
    }

    #[test]
    fn decodes_generic_union_field_with_original_type_parameter_labels() {
        let mut abi = empty_abi();
        let generic_t1_ty_idx = add_ty(
            &mut abi,
            Ty::GenericT {
                name_t: "T1".to_owned(),
            },
        );
        let generic_t2_ty_idx = add_ty(
            &mut abi,
            Ty::GenericT {
                name_t: "T2".to_owned(),
            },
        );
        let generic_union_ty_idx = add_ty(
            &mut abi,
            Ty::Union {
                variants: vec![
                    UnionVariant {
                        variant_ty_idx: generic_t1_ty_idx,
                        prefix_num: 0,
                        prefix_len: 1,
                        is_prefix_implicit: Some(true),
                        stack_type_id: None,
                        stack_width: None,
                    },
                    UnionVariant {
                        variant_ty_idx: generic_t2_ty_idx,
                        prefix_num: 1,
                        prefix_len: 1,
                        is_prefix_implicit: Some(true),
                        stack_type_id: None,
                        stack_width: None,
                    },
                ],
                stack_width: None,
            },
        );
        let generic_box_ty_idx = add_ty(
            &mut abi,
            Ty::StructRef {
                struct_name: "Box".to_owned(),
                type_args_ty_idx: Some(vec![generic_t1_ty_idx, generic_t2_ty_idx]),
            },
        );
        let uint8_ty_idx = add_ty(&mut abi, Ty::UintN { n: 8 });
        let uint16_ty_idx = add_ty(&mut abi, Ty::UintN { n: 16 });
        let concrete_union_ty_idx = add_ty(
            &mut abi,
            Ty::Union {
                variants: vec![
                    UnionVariant {
                        variant_ty_idx: uint8_ty_idx,
                        prefix_num: 0,
                        prefix_len: 1,
                        is_prefix_implicit: Some(true),
                        stack_type_id: None,
                        stack_width: None,
                    },
                    UnionVariant {
                        variant_ty_idx: uint16_ty_idx,
                        prefix_num: 1,
                        prefix_len: 1,
                        is_prefix_implicit: Some(true),
                        stack_type_id: None,
                        stack_width: None,
                    },
                ],
                stack_width: None,
            },
        );
        let concrete_box_ty_idx = add_ty(
            &mut abi,
            Ty::StructRef {
                struct_name: "Box".to_owned(),
                type_args_ty_idx: Some(vec![uint8_ty_idx, uint16_ty_idx]),
            },
        );
        abi.struct_instantiations.push(StructInstantiation {
            ty_idx: concrete_box_ty_idx,
            struct_name: "Box".to_owned(),
            monomorphic_fields_ty_idx: vec![concrete_union_ty_idx],
            custom_pack_unpack: None,
        });
        abi.declarations = vec![ABIDeclaration::Struct {
            name: "Box".to_owned(),
            ty_idx: generic_box_ty_idx,
            type_params: Some(vec!["T1".to_owned(), "T2".to_owned()]),
            prefix: None,
            fields: vec![ABIStructField {
                name: "value".to_owned(),
                ty_idx: generic_union_ty_idx,
                client_ty_idx: None,
                default_value: None,
                description: String::new(),
            }],
            custom_pack_unpack: None,
            description: String::new(),
        }];
        let mut builder = CellBuilder::new();
        builder.store_bit(true).unwrap();
        builder.store_uint(99, 16).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, concrete_box_ty_idx).unwrap();

        assert_unpacked_snapshot(
            &data,
            expect![[r#"
                Object {
                    name: "Box",
                    fields: [
                        (
                            "value",
                            Object {
                                name: "T2",
                                fields: [
                                    (
                                        "value",
                                        Number(
                                            99,
                                        ),
                                    ),
                                ],
                            },
                        ),
                    ],
                }
            "#]],
        );
    }

    #[test]
    fn decodes_generic_alias_union_with_original_type_parameter_labels() {
        let mut abi = empty_abi();
        let generic_t1_ty_idx = add_ty(
            &mut abi,
            Ty::GenericT {
                name_t: "T1".to_owned(),
            },
        );
        let generic_t2_ty_idx = add_ty(
            &mut abi,
            Ty::GenericT {
                name_t: "T2".to_owned(),
            },
        );
        let generic_union_ty_idx = add_ty(
            &mut abi,
            Ty::Union {
                variants: vec![
                    UnionVariant {
                        variant_ty_idx: generic_t1_ty_idx,
                        prefix_num: 0,
                        prefix_len: 1,
                        is_prefix_implicit: Some(true),
                        stack_type_id: None,
                        stack_width: None,
                    },
                    UnionVariant {
                        variant_ty_idx: generic_t2_ty_idx,
                        prefix_num: 1,
                        prefix_len: 1,
                        is_prefix_implicit: Some(true),
                        stack_type_id: None,
                        stack_width: None,
                    },
                ],
                stack_width: None,
            },
        );
        let generic_alias_ty_idx = add_ty(
            &mut abi,
            Ty::AliasRef {
                alias_name: "Choice".to_owned(),
                type_args_ty_idx: Some(vec![generic_t1_ty_idx, generic_t2_ty_idx]),
            },
        );
        let uint8_ty_idx = add_ty(&mut abi, Ty::UintN { n: 8 });
        let uint16_ty_idx = add_ty(&mut abi, Ty::UintN { n: 16 });
        let concrete_union_ty_idx = add_ty(
            &mut abi,
            Ty::Union {
                variants: vec![
                    UnionVariant {
                        variant_ty_idx: uint8_ty_idx,
                        prefix_num: 0,
                        prefix_len: 1,
                        is_prefix_implicit: Some(true),
                        stack_type_id: None,
                        stack_width: None,
                    },
                    UnionVariant {
                        variant_ty_idx: uint16_ty_idx,
                        prefix_num: 1,
                        prefix_len: 1,
                        is_prefix_implicit: Some(true),
                        stack_type_id: None,
                        stack_width: None,
                    },
                ],
                stack_width: None,
            },
        );
        let concrete_alias_ty_idx = add_ty(
            &mut abi,
            Ty::AliasRef {
                alias_name: "Choice".to_owned(),
                type_args_ty_idx: Some(vec![uint8_ty_idx, uint16_ty_idx]),
            },
        );
        abi.alias_instantiations.push(AliasInstantiation {
            ty_idx: concrete_alias_ty_idx,
            alias_name: "Choice".to_owned(),
            monomorphic_target_ty_idx: concrete_union_ty_idx,
            custom_pack_unpack: None,
        });
        abi.declarations = vec![ABIDeclaration::Alias {
            name: "Choice".to_owned(),
            ty_idx: generic_alias_ty_idx,
            target_ty_idx: generic_union_ty_idx,
            type_params: Some(vec!["T1".to_owned(), "T2".to_owned()]),
            custom_pack_unpack: None,
            description: String::new(),
        }];
        let mut builder = CellBuilder::new();
        builder.store_bit(true).unwrap();
        builder.store_uint(99, 16).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, concrete_alias_ty_idx).unwrap();

        assert_unpacked_snapshot(
            &data,
            expect![[r#"
                Object {
                    name: "T2",
                    fields: [
                        (
                            "value",
                            Number(
                                99,
                            ),
                        ),
                    ],
                }
            "#]],
        );
    }

    #[test]
    fn decodes_string_from_ref_cell() {
        let mut abi = empty_abi();
        let ty_idx = add_ty(&mut abi, Ty::String);
        let string_cell = build_snake_bytes_cell(b"hello");

        let mut builder = CellBuilder::new();
        builder.store_reference(string_cell).unwrap();
        let cell = builder.build().unwrap();
        let mut slice = cell.as_slice_allow_exotic();

        let data = unpack_from_slice(&mut slice, &abi, ty_idx).unwrap();
        assert!(matches!(data, UnpackedValue::String(value) if value == "hello"));
    }
}
