#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod bitfield;
mod enumeration;
mod layout;
mod types;

use proc_macro::TokenStream;
use syn::{DeriveInput, Error, TypePath, parse_macro_input};

/// Derives `const fn from_bits` and `const fn into_bits` for an enum.
///
/// Unit variants use their Rust discriminants. Explicit codes must be unsigned
/// integer literals. Exactly one tuple variant carries unrecognized values and
/// determines the conversion type. The methods inherit the enum's visibility.
///
/// ```
/// use bitfieldx::BitfieldEnum;
///
/// #[derive(BitfieldEnum, Debug, PartialEq)]
/// enum Mode { Idle, Active, Unknown(u8) }
///
/// const MODE: Mode = Mode::from_bits(1);
/// assert_eq!(MODE, Mode::Active);
/// assert_eq!(Mode::from_bits(23).into_bits(), 23);
/// ```
///
/// Decoding must account for unknown values.
///
/// ```compile_fail
/// use bitfieldx::BitfieldEnum;
/// #[derive(BitfieldEnum)]
/// enum Missing { Idle, Active }
/// ```
///
/// Only one variant may hold the raw integer.
///
/// ```compile_fail
/// use bitfieldx::BitfieldEnum;
/// #[derive(BitfieldEnum)]
/// enum Ambiguous { Idle, Other(u8), Unknown(u8) }
/// ```
///
/// A known code must fit the conversion type.
///
/// ```compile_fail
/// use bitfieldx::BitfieldEnum;
/// #[derive(BitfieldEnum)]
/// #[repr(u16)]
/// enum TooWide { Code = 256, Unknown(u8) }
/// ```
///
/// Implicit numbering must also fit the payload, even when the enum is wider.
///
/// ```compile_fail
/// use bitfieldx::BitfieldEnum;
/// #[derive(BitfieldEnum)]
/// #[repr(u16)]
/// enum Overflow { Last = 255, Next, Other(u8) }
/// ```
#[proc_macro_derive(BitfieldEnum)]
pub fn derive_bitfield_enum(input: TokenStream) -> TokenStream {
    enumeration::expand(parse_macro_input!(input as DeriveInput))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Packs named fields into a transparent wrapper around a fixed-width unsigned integer.
///
#[doc = include_str!("../docs/reference.md")]
///
/// # Compile-fail examples
///
/// The sum of the field and padding widths must fit the storage type.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// #[bitfield(u8)]
/// struct TooWide { flag: bool, index: u8 }
/// ```
///
/// A field must fit its own type even when the overall layout fits.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// #[bitfield(u16)]
/// struct InvalidField { #[bits(9)] index: u8, #[skip(7)] reserved: () }
/// ```
///
/// Skipped fields require the unit type.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// #[bitfield(u8)]
/// struct InvalidSkip { #[skip(8)] reserved: u8 }
/// ```
///
/// A getter cannot share its name with a generated setter.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// #[bitfield(u16)]
/// struct Collision { mode: u8, set_mode: u8 }
/// ```
///
/// Field names must be unique, including skipped fields.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// #[bitfield(u8)]
/// struct Duplicate { #[skip(4)] pad: (), #[skip(4)] pad: () }
/// ```
///
/// Assert success in a constant initializer to reject an invalid write at build time.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// #[bitfield(u8)]
/// struct InvalidConstant { #[bits(4)] value: u8, #[skip(4)] reserved: () }
/// const BAD: () = {
///     let mut bits = InvalidConstant::from_bits(0);
///     assert!(bits.set_value(16).is_ok());
/// };
/// ```
///
/// A zero-width field cannot participate in a layout.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// #[bitfield(u8)]
/// struct Empty { #[bits(0)] value: u8, tail: u8 }
/// ```
///
/// Specify a field's width only once.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// #[bitfield(u8)]
/// struct Repeated { #[bits(8)] #[bits(8)] value: u8 }
/// ```
///
/// A reserved range cannot also expose a value.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// #[bitfield(u8)]
/// struct Mixed { #[bits(8)] #[skip(8)] pad: () }
/// ```
///
/// A type alias cannot impersonate a smaller primitive, even with a matching name.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// mod wire { pub use core::primitive::u16 as u8; }
/// #[bitfield(u16)]
/// struct Aliased { low: wire::u8, high: u8 }
/// ```
///
/// The same check applies when a local import shadows a primitive.
///
/// ```compile_fail
/// use bitfieldx::bitfield;
/// use core::primitive::u16 as u8;
/// #[bitfield(u16)]
/// struct Shadowed { low: u8, high: core::primitive::u8 }
/// ```
///
/// A declaration can promote its own layout warning to an error.
///
/// ```compile_fail
/// #![allow(deprecated)]
/// use bitfieldx::bitfield;
/// #[bitfield(u8)]
/// #[deny(deprecated)]
/// struct MissingBits { #[bits(7)] index: u8 }
/// ```
///
/// Unassigned high bits trigger a warning. This example promotes it to an error.
///
/// ```compile_fail
/// #![deny(deprecated)]
/// use bitfieldx::bitfield;
/// #[bitfield(u8)]
/// struct MissingBits { #[bits(7)] index: u8 }
/// ```
#[proc_macro_attribute]
pub fn bitfield(args: TokenStream, input: TokenStream) -> TokenStream {
    let storage = parse_macro_input!(args as TypePath);
    let item = parse_macro_input!(input as DeriveInput);
    bitfield::expand(storage, item)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}
