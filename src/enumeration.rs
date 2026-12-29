use proc_macro2::{Literal, TokenStream};
use quote::quote;
use syn::{Data, DeriveInput, Error, Expr, ExprLit, Fields, Ident, Lit, Result, Type, Variant};

use crate::layout::unsigned_width;

pub(super) fn expand(item: DeriveInput) -> Result<TokenStream> {
    let name = &item.ident;
    let vis = &item.vis;
    let Data::Enum(data) = &item.data else {
        return Err(Error::new(name.span(), "BitfieldEnum requires an enum"));
    };
    if !item.generics.params.is_empty() || item.generics.where_clause.is_some() {
        return Err(Error::new(
            name.span(),
            "BitfieldEnum requires a non-generic enum",
        ));
    }

    let mut fallback = None;
    for variant in &data.variants {
        if matches!(variant.fields, Fields::Unit) {
            continue;
        }
        if fallback.is_some() {
            return Err(Error::new_spanned(
                variant,
                "only one variant may carry unknown values",
            ));
        }
        fallback = Some((&variant.ident, payload_type(variant)?));
    }
    let Some((unknown, (storage, width))) = fallback else {
        return Err(Error::new(
            name.span(),
            "add a tuple variant such as Unknown(u8) to preserve unknown values",
        ));
    };
    let max = u128::MAX >> (128 - width);
    let mut decode = TokenStream::new();
    let mut encode = TokenStream::new();
    let mut next = Some(0u128);
    for variant in &data.variants {
        let id = &variant.ident;
        let value = match &variant.discriminant {
            None => next.ok_or_else(|| Error::new(id.span(), "enum discriminant overflow"))?,
            Some((
                _,
                Expr::Lit(ExprLit {
                    lit: Lit::Int(lit), ..
                }),
            )) => lit.base10_parse::<u128>()?,
            Some((_, expr)) => {
                return Err(Error::new_spanned(
                    expr,
                    "expected an unsigned integer literal",
                ));
            }
        };
        // The payload variant also advances Rust's implicit discriminant counter.
        next = value.checked_add(1);
        if matches!(variant.fields, Fields::Unit) {
            if value > max {
                return Err(Error::new(
                    id.span(),
                    format!("value {value} does not fit in `{storage}`"),
                ));
            }
            let code = Literal::u128_unsuffixed(value);
            decode.extend(quote!(#code => Self::#id,));
            encode.extend(quote!(Self::#id => #code,));
        }
    }
    let ty = quote!(::core::primitive::#storage);
    Ok(quote! {
        impl #name {
            /// Decodes a known variant or preserves the original integer.
            #[must_use]
            #vis const fn from_bits(__raw: #ty) -> Self {
                match __raw {
                    #decode
                    _ => Self::#unknown(__raw),
                }
            }

            /// Returns the variant's code or the preserved integer.
            #[must_use]
            #vis const fn into_bits(self) -> #ty {
                match self {
                    #encode
                    Self::#unknown(__raw) => __raw,
                }
            }
        }
    })
}

fn payload_type(variant: &Variant) -> Result<(&Ident, u32)> {
    if let Fields::Unnamed(fields) = &variant.fields
        && fields.unnamed.len() == 1
        && let Type::Path(path) = &fields.unnamed[0].ty
        && let Some(id) = path.path.get_ident()
        && let Some(width) = unsigned_width(id)
    {
        return Ok((id, width));
    }
    Err(Error::new_spanned(
        variant,
        "expected a tuple variant containing one u8, u16, u32, u64 or u128",
    ))
}
