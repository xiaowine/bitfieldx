#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod layout;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote, quote_spanned};
use syn::{Data, DeriveInput, Error, Fields, Ident, Result, parse_macro_input};

use layout::{Field, Kind};

/// Packs named fields into a transparent wrapper around a fixed-width unsigned integer.
///
/// Fields start at the least significant bit and follow declaration order. Use
/// `#[bits(N)]` for a narrower integer or custom type and `#[skip(N)]` on `()`
/// to preserve N bits without generating accessors. A `bool` takes one bit.
/// Place `#[derive(...)]` after this attribute to derive traits on the wrapper.
///
/// The wrapper exposes `from_bits` and `into_bits` with the struct's visibility.
/// Each field's visibility applies to its getter and `set_` method. All methods
/// are `const fn`. Setters for narrow and custom fields return
/// `Result<(), &'static str>` and leave every bit unchanged on failure.
///
/// ```
/// use checked_bitfield::bitfield;
///
/// #[bitfield(u8)]
/// #[derive(Clone, Copy)]
/// struct Control {
///     enabled: bool,
///     #[bits(3)]
///     mode: u8,
///     #[skip(4)]
///     reserved: (),
/// }
///
/// let mut value = Control::from_bits(0xa0);
/// value.set_enabled(true);
/// value.set_mode(5).unwrap();
/// assert_eq!(value.mode(), 5);
/// assert!(value.set_mode(8).is_err());
/// assert_eq!(value.into_bits(), 0xab);
/// ```
///
/// A custom field must provide `const fn from_bits(raw: T) -> Self` and
/// `const fn into_bits(self) -> T`. Use the smallest unsigned integer `T` that
/// fits the declared width. The decoder should handle every in-range bit pattern.
///
/// # Compile-time diagnostics
///
/// The sum of the field and padding widths must fit the storage type.
///
/// ```compile_fail
/// use checked_bitfield::bitfield;
/// #[bitfield(u8)]
/// struct TooWide { flag: bool, index: u8 }
/// ```
///
/// A field must fit its own type even when the overall layout fits.
///
/// ```compile_fail
/// use checked_bitfield::bitfield;
/// #[bitfield(u16)]
/// struct InvalidField { #[bits(9)] index: u8, #[skip(7)] reserved: () }
/// ```
///
/// Skipped fields require the unit type.
///
/// ```compile_fail
/// use checked_bitfield::bitfield;
/// #[bitfield(u8)]
/// struct InvalidSkip { #[skip(8)] reserved: u8 }
/// ```
///
/// A getter cannot share its name with a generated setter.
///
/// ```compile_fail
/// use checked_bitfield::bitfield;
/// #[bitfield(u16)]
/// struct Collision { mode: u8, set_mode: u8 }
/// ```
///
/// Field names must be unique, including skipped fields.
///
/// ```compile_fail
/// use checked_bitfield::bitfield;
/// #[bitfield(u8)]
/// struct Duplicate { #[skip(4)] pad: (), #[skip(4)] pad: () }
/// ```
///
/// Assert success in a constant initializer to reject an invalid write at build time.
///
/// ```compile_fail
/// use checked_bitfield::bitfield;
/// #[bitfield(u8)]
/// struct InvalidConstant { #[bits(4)] value: u8, #[skip(4)] reserved: () }
/// const BAD: () = {
///     let mut bits = InvalidConstant::from_bits(0);
///     assert!(bits.set_value(16).is_ok());
/// };
/// ```
///
/// Unassigned high bits trigger a warning. This example promotes it to an error.
///
/// ```compile_fail
/// #![deny(deprecated)]
/// use checked_bitfield::bitfield;
/// #[bitfield(u8)]
/// struct MissingBits { #[bits(7)] index: u8 }
/// ```
#[proc_macro_attribute]
pub fn bitfield(args: TokenStream, input: TokenStream) -> TokenStream {
    let storage = parse_macro_input!(args as Ident);
    let item = parse_macro_input!(input as DeriveInput);
    expand(storage, item)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand(storage: Ident, item: DeriveInput) -> Result<Tokens> {
    let capacity = layout::unsigned_width(&storage).ok_or_else(|| {
        Error::new(
            storage.span(),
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
    let layout = layout::parse(name, &storage, capacity, &fields)?;
    let used = layout.used;
    let methods = layout.fields.iter().map(|field| accessors(&storage, field));
    // Stable Rust exposes warnings through lints. Keep the helper local to this item.
    let warning = (used < capacity).then(|| {
        let note = format!("bitfield `{name}` uses {used} of {capacity} bits; use #[skip({})] to reserve the remaining space", capacity - used);
        quote_spanned! {name.span()=>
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
    let ty = &field.source.ty;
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
    let (read, write, checked) = match field.kind {
        Kind::Bool => (quote!(#raw != 0), quote!(__value), false),
        Kind::Unsigned(bits) => (quote!(#raw as #ty), quote!(__value), width < bits),
        Kind::Custom => {
            let repr = format_ident!("u{}", width.max(8).next_power_of_two());
            (
                quote!(<#ty>::from_bits(#raw as ::core::primitive::#repr)),
                quote!({ let __encoded: ::core::primitive::#repr = __value.into_bits(); __encoded }),
                true,
            )
        }
    };
    let update = quote! {
        self.0 = (self.0 & !((#mask as #storage) << #offset)) | ((__bits as #storage) << #offset);
    };
    let setter = if checked {
        let message = format!("value for `{get}` exceeds its {width}-bit range");
        quote! {
            #[doc = #write_doc]
            ///
            /// # Errors
            /// Returns an error without changing any bits if the encoded value does not fit.
            #vis const fn #set(&mut self, __value: #ty) -> ::core::result::Result<(), &'static ::core::primitive::str> {
                let __bits = #write;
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
                let __bits = #write;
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
