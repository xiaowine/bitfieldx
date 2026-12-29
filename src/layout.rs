use std::collections::BTreeSet;

use quote::format_ident;
use syn::{Error, FieldsNamed, Ident, LitInt, Result, Type, ext::IdentExt};

use crate::types::{primitive_ident, unsigned_width};

pub(super) struct Layout<'a> {
    pub fields: Vec<Field<'a>>,
    pub used: u32,
}

pub(super) struct Field<'a> {
    pub source: &'a syn::Field,
    pub name: &'a Ident,
    pub setter: Ident,
    pub kind: Kind<'a>,
    pub offset: u32,
    pub width: u32,
}

pub(super) enum Kind<'a> {
    Primitive { id: &'a Ident, bits: u32 },
    Custom,
}

pub(super) fn parse<'a>(
    name: &Ident,
    storage: &Ident,
    capacity: u32,
    fields: &'a FieldsNamed,
) -> Result<Layout<'a>> {
    let mut layout = Layout {
        fields: Vec::with_capacity(fields.named.len()),
        used: 0,
    };
    let mut names = BTreeSet::new();
    let mut methods = BTreeSet::new();
    for source in &fields.named {
        let ident = source
            .ident
            .as_ref()
            .expect("FieldsNamed contains only named fields");
        let key = ident.unraw();
        if !names.insert(key.clone()) {
            return Err(Error::new(
                ident.span(),
                format!("duplicate field `{ident}`"),
            ));
        }
        let (width, kind) = field_layout(source)?;
        if width > capacity - layout.used {
            let total = u64::from(layout.used) + u64::from(width);
            return Err(Error::new(
                ident.span(),
                format!(
                    "bitfield `{name}` requires {total} bits, but `{storage}` provides only {capacity}"
                ),
            ));
        }
        if let Some(kind) = kind {
            let setter = format_ident!("set_{}", ident);
            for method in [&setter, &key] {
                if method == "from_bits" || method == "into_bits" || !methods.insert(method.clone())
                {
                    return Err(Error::new(
                        ident.span(),
                        format!("field `{ident}` conflicts with generated method `{method}`"),
                    ));
                }
            }
            layout.fields.push(Field {
                source,
                name: ident,
                setter,
                kind,
                offset: layout.used,
                width,
            });
        }
        layout.used += width;
    }
    Ok(layout)
}

fn field_layout(field: &syn::Field) -> Result<(u32, Option<Kind<'_>>)> {
    let mut explicit = None;
    for attr in &field.attrs {
        if attr.path().is_ident("doc") {
            continue;
        }
        let skip = attr.path().is_ident("skip");
        if !skip && !attr.path().is_ident("bits") {
            return Err(Error::new_spanned(
                attr,
                "expected #[bits(N)], #[skip(N)] or a doc comment",
            ));
        }
        if explicit.is_some() {
            return Err(Error::new_spanned(
                attr,
                "a field can have only one #[bits] or #[skip] attribute",
            ));
        }
        let width = attr.parse_args::<LitInt>()?.base10_parse::<u32>()?;
        if width == 0 {
            return Err(Error::new_spanned(
                attr,
                "bit width must be greater than zero",
            ));
        }
        explicit = Some((width, skip));
    }
    let ty = &field.ty;
    if let Some((width, true)) = explicit {
        if !matches!(ty, Type::Tuple(tuple) if tuple.elems.is_empty()) {
            return Err(Error::new_spanned(ty, "a #[skip] field must have type ()"));
        }
        return Ok((width, None));
    }
    let Type::Path(path) = ty else {
        return Err(Error::new_spanned(
            ty,
            "expected bool, a fixed-width unsigned integer or a custom type",
        ));
    };
    let width = explicit.map(|(width, _)| width);
    if let Some(id) = primitive_ident(path) {
        let capacity = if id == "bool" {
            Some(1)
        } else {
            unsigned_width(id)
        };
        if let Some(bits) = capacity {
            let width = width.unwrap_or(bits);
            if width > bits {
                return Err(Error::new_spanned(
                    ty,
                    format!("`{id}` cannot store a {width}-bit field"),
                ));
            }
            return Ok((width, Some(Kind::Primitive { id, bits })));
        }
        if matches!(
            id.to_string().as_str(),
            "i8" | "i16"
                | "i32"
                | "i64"
                | "i128"
                | "isize"
                | "usize"
                | "f16"
                | "f32"
                | "f64"
                | "f128"
                | "char"
                | "str"
        ) {
            return Err(Error::new_spanned(
                ty,
                "unsupported primitive type for a bitfield",
            ));
        }
    }
    let width = width.ok_or_else(|| Error::new_spanned(ty, "custom fields require #[bits(N)]"))?;
    Ok((width, Some(Kind::Custom)))
}
