use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote, quote_spanned};
use syn::{Data, DeriveInput, Error, Fields, Ident, Result, TypePath};

use crate::layout::{self, Field, Kind};
use crate::types::unsigned;

pub(super) fn expand(path: TypePath, item: DeriveInput) -> Result<Tokens> {
    let (storage, capacity) = unsigned(&path).ok_or_else(|| {
        Error::new_spanned(
            &path,
            "expected u8, u16, u32, u64 or u128 as bitfield storage",
        )
    })?;
    let name = &item.ident;
    if !item.generics.params.is_empty() || item.generics.where_clause.is_some() {
        return Err(Error::new(
            name.span(),
            "bitfields cannot have generic parameters or a where clause",
        ));
    }
    let Data::Struct(syn::DataStruct {
        fields: Fields::Named(fields),
        ..
    }) = item.data
    else {
        return Err(Error::new(
            name.span(),
            "expected a struct with named fields",
        ));
    };
    let layout = layout::parse(name, storage, capacity, &fields)?;
    let used = layout.used;
    let methods = layout.fields.iter().map(|field| accessors(storage, field));
    // The warning is a sibling of the wrapper, so it needs the same lint levels.
    let warning = (used < capacity).then(|| {
        let note = format!("bitfield `{name}` uses {used} of {capacity} bits; use #[skip({})] to reserve the remaining space", capacity - used);
        let levels = item.attrs.iter().filter(|attr| {
            let path = attr.path();
            path.is_ident("allow") || path.is_ident("warn") || path.is_ident("deny") || path.is_ident("forbid")
        });
        quote_spanned! {name.span()=>
            #(#levels)*
            const _: () = {
                #[deprecated(note = #note)]
                const UNASSIGNED_BITS: () = ();
                UNASSIGNED_BITS
            };
        }
    });
    let attrs = item.attrs;
    let vis = item.vis;
    Ok(quote! {
        #warning
        #(#attrs)*
        #[repr(transparent)]
        #vis struct #name(::core::primitive::#storage);

        impl #name {
            /// Wraps the raw integer, preserving all reserved bits.
            #[must_use]
            #vis const fn from_bits(__raw: ::core::primitive::#storage) -> Self { Self(__raw) }
            /// Returns the entire integer, including reserved bits.
            #[must_use]
            #vis const fn into_bits(self) -> ::core::primitive::#storage { self.0 }
            #(#methods)*
        }
    })
}

fn accessors(storage: &Ident, field: &Field<'_>) -> Tokens {
    let get = field.name;
    let set = &field.setter;
    let vis = &field.source.vis;
    let declared = &field.source.ty;
    let docs = field
        .source
        .attrs
        .iter()
        .filter(|a| a.path().is_ident("doc"));
    let offset = field.offset;
    let width = field.width;
    let end = offset + width - 1;
    let read_doc = format!("Reads `{get}` from bits {offset}..={end}.");
    let write_doc = format!("Writes `{get}` to bits {offset}..={end}, preserving all other bits.");
    let storage = quote!(::core::primitive::#storage);
    // A right shift handles the full 128-bit case without shifting by 128.
    let mask = u128::MAX >> (128 - width);
    let raw = quote! { ((self.0 >> #offset) & (#mask as #storage)) };
    let (ty, read, write, encoded, checked) = match field.kind {
        Kind::Primitive { id, bits } => {
            let primitive = quote!(::core::primitive::#id);
            let read = if id == "bool" {
                quote!(#raw != 0)
            } else {
                quote!(#raw as #primitive)
            };
            // Assignment to the original field type rejects a shadowed primitive name.
            (
                primitive,
                read,
                quote!(__value),
                quote!(#declared),
                width < bits,
            )
        }
        Kind::Custom => {
            let repr = format_ident!("u{}", width.max(8).next_power_of_two());
            let encoded = quote!(::core::primitive::#repr);
            (
                quote!(#declared),
                quote!(<#declared>::from_bits(#raw as #encoded)),
                quote!(__value.into_bits()),
                encoded,
                true,
            )
        }
    };
    let update = quote! {
        self.0 = (self.0 & !((#mask as #storage) << #offset))
            | (((__bits as #storage) & (#mask as #storage)) << #offset);
    };
    let setter = if checked {
        let message = format!("value for `{get}` exceeds its {width}-bit range");
        quote! {
            #[doc = #write_doc]
            ///
            /// # Errors
            /// Returns an error without changing any bits if the encoded value does not fit.
            #vis const fn #set(&mut self, __value: #ty) -> ::core::result::Result<(), &'static ::core::primitive::str> {
                let __bits: #encoded = #write;
                if __bits as ::core::primitive::u128 > #mask {
                    return ::core::result::Result::Err(#message);
                }
                #update
                ::core::result::Result::Ok(())
            }
        }
    } else {
        quote! {
            #[doc = #write_doc]
            #vis const fn #set(&mut self, __value: #ty) {
                let __bits: #encoded = #write;
                #update
            }
        }
    };
    quote! {
        #(#docs)*
        #[doc = #read_doc]
        #vis const fn #get(&self) -> #ty { #read }
        #setter
    }
}
