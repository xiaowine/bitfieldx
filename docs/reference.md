# Bitfield reference

[Quick start](https://github.com/xiaowine/bitfieldx/blob/main/README.md) · [简体中文](https://github.com/xiaowine/bitfieldx/blob/main/docs/reference.zh-CN.md)

## Storage and layout

Apply `#[bitfield(T)]` to a struct with named fields. Choose `u8`, `u16`, `u32`, `u64`, or `u128` for `T`. The macro generates a `#[repr(transparent)]` wrapper around `T` using only safe `core` APIs. Put `#[derive(...)]` after `#[bitfield(T)]` to derive traits on that wrapper. Generics and `where` clauses are unsupported.

Fields occupy consecutive bits starting at bit 0, the least significant bit. Reordering or resizing a field changes the encoding.

| Declaration | Width | Write behavior |
|---|---:|---|
| `enabled: bool` | 1 | Infallible |
| `index: u8` | 8 | Infallible |
| `#[bits(4)] priority: u8` | 4 | Accepts `0..=15` |
| `#[skip(3)] reserved: ()` | 3 | No accessors |
| `#[bits(2)] state: State` | 2 | Checks the encoded value |

`#[bits(N)]` sets the stored width without changing the Rust type. Unsigned integers use their full width by default. Use primitive names directly or qualify them with `core::primitive` or `std::primitive`, with or without a leading `::`. The same spelling rules apply to storage types and enum payloads. The macro does not resolve aliases or support signed integers, pointer-sized integers, floats, arrays, or references as native fields.

`#[skip(N)]` counts toward the total width and preserves the original bits during writes. Start with `from_bits(0)` or derive `Default` to initialize them to zero.

## Layout diagnostics

Use one positive integer literal for `N` and at most one layout attribute per field. A zero width, a field wider than its type, or `#[skip]` on a type other than `()` causes a compile error.

- Exceeding the storage width fails at the first field that does not fit.
- Leaving high bits unassigned preserves them and triggers a warning. Reserve them explicitly with `#[skip(N)]` if the gap is intentional. The warning uses the `deprecated` lint. Place `#[allow(deprecated)]` or `#[deny(deprecated)]` below `#[bitfield(T)]` to change the lint level for one declaration.

## Generated methods

All methods are `const fn`. Integer conversions have the struct’s visibility. Each field’s visibility applies to its getter and setter. Field doc comments appear on getters.

| Method | Behavior |
|---|---|
| `from_bits(bits: T) -> Self` | Wraps every bit without validating protocol semantics. |
| `into_bits(self) -> T` | Returns the entire integer. Derive `Clone, Copy` to reuse the wrapper after this call. |
| `field(&self) -> F` | Returns the field by value. |
| `set_field(&mut self, value: F)` | Writes a boolean or full-width unsigned integer. |
| `set_field(&mut self, value: F) -> Result<(), &'static str>` | Checks a narrow integer or custom encoding before writing. On `Err`, all bits stay unchanged. |

Narrowing an integer changes its setter’s return type. Use `?` or match on `Result` to handle failure. Error text is for display.

Names must be unique, including those of skipped fields. Generated methods cannot collide with each other or with `from_bits` and `into_bits`. A field named `r#type` generates `r#type()` and `set_type(value)`.

## Byte order

Convert bytes to the storage integer before reading fields. The example uses big-endian bytes. For little-endian data, use `from_le_bytes` and `to_le_bytes`.

```rust
use bitfieldx::bitfield;

#[bitfield(u16)]
struct Flags {
    index: u8,
    #[skip(7)]
    reserved: (),
    enabled: bool,
}

let mut flags = Flags::from_bits(u16::from_be_bytes([0xd5, 0x23]));
assert_eq!(flags.index(), 0x23);
assert!(flags.enabled());
flags.set_enabled(false);
flags.set_index(0x42);
assert_eq!(flags.into_bits().to_be_bytes(), [0x55, 0x42]);
```

## Split fields

Declare a separate field for each range and combine them in an ordinary method. The [split-field example](https://github.com/xiaowine/bitfieldx/blob/main/examples/non_contiguous.rs) joins bits 0–2 and 4–7 without changing bit 3. It writes the checked high part first, then the masked low part, so a rejected value cannot leave a partial update.

## Custom types

Use `#[bits(N)]` and provide two visible inherent methods, `const fn from_bits(raw: T) -> Self` and `const fn into_bits(self) -> T`. Choose the smallest fixed-width unsigned integer that fits `N` bits for `T`. A 3-bit field uses `u8` and a 12-bit field uses `u16`.

### Enums

`#[derive(BitfieldEnum)]` generates both conversions. Unit variants use Rust’s numbering, starting at zero. For explicit codes, use unsigned integer literals and a primitive `#[repr]`. The single tuple variant can have any name. Its payload (`u8` through `u128`) sets the conversion type and preserves unknown codes. It also counts in Rust’s numbering, so place it last for consecutive codes.

`from_bits` accepts the entire payload range, even when the enum covers every code in a narrower field. Decoding prefers known variants. In the example below, `State::Unknown(1)` encodes as `1` and decodes as `State::Ready`. The raw code survives the round trip.


For custom mappings, omit the derive and implement both `const fn` methods. The [manual example](https://github.com/xiaowine/bitfieldx/blob/main/examples/enum_manual.rs) reads codes `1` and `2` as `Active`, writes `Active` as `1`, and preserves unknown codes.

```rust
use bitfieldx::{BitfieldEnum, bitfield};

#[derive(BitfieldEnum, Debug, PartialEq)]
#[repr(u8)]
enum State {
    Ready = 1,
    Unknown(u8),
}

#[bitfield(u8)]
struct Status {
    #[bits(2)]
    state: State,
    #[skip(6)]
    reserved: (),
}

let mut status = Status::from_bits(0x83);
assert_eq!(status.state(), State::Unknown(3));
assert!(status.set_state(State::Unknown(4)).is_err());
status.set_state(State::Ready).unwrap();
assert_eq!(status.into_bits(), 0x81);
```

### Nested bitfields

A bitfield with the matching storage type already provides both conversions. Its getter returns a separate value. Write the modified value back to the parent.

```rust
use bitfieldx::bitfield;

#[bitfield(u8)]
struct Version {
    #[bits(4)]
    minor: u8,
    #[bits(4)]
    major: u8,
}

#[bitfield(u16)]
struct Header {
    sequence: u8,
    #[bits(8)]
    version: Version,
}

let mut header = Header::from_bits(0x1207);
let mut version = header.version();
version.set_minor(3).unwrap();
assert_eq!(header.version().minor(), 2);
header.set_version(version).unwrap();
assert_eq!(header.into_bits(), 0x1307);
```

## Constant evaluation

A constant can hold an `Err`. To reject invalid writes at compile time, assert that each write succeeds. Changing `15` to `16` below fails the assertion during constant evaluation.

```rust
use bitfieldx::bitfield;

#[bitfield(u8)]
struct Tag {
    #[bits(4)]
    length: u8,
    #[bits(4)]
    kind: u8,
}

const NAME_TAG: u8 = {
    let mut tag = Tag::from_bits(0);
    assert!(tag.set_kind(2).is_ok());
    assert!(tag.set_length(15).is_ok());
    tag.into_bits()
};
assert_eq!(NAME_TAG, 0x2f);
```
