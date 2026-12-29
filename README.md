# bitfieldx

English · [简体中文](https://github.com/xiaowine/bitfieldx/blob/main/README.zh-CN.md)

Define a register or packet header as a Rust struct. `#[bitfield]` packs its fields into one unsigned integer and generates `const fn` accessors. The macro checks the layout at compile time. A write that exceeds a field’s range returns `Err` and leaves the entire integer unchanged.

The generated code uses only `core`, works in `#![no_std]` crates, and requires no `unsafe` code.

## Quick start

Add one of these dependencies to `Cargo.toml`. The crate is not yet published on crates.io. The Git dependency requires read access to the repository.

```toml
[dependencies]
bitfieldx = { git = "https://github.com/xiaowine/bitfieldx.git" }
```

If the two projects are in sibling directories, use a local path instead.

```toml
[dependencies]
bitfieldx = { path = "../bitfieldx" }
```

The first field starts at bit 0. In this byte, `mode` occupies bits 0–2 and `enabled` occupies bit 7. Updating them preserves the four bits in between.

| Bits | 7 | 6–3 | 2–0 |
|---|---|---|---|
| Field | `enabled` | `reserved` | `mode` |
| `0x51` | `0` | `1010` | `001` |
| `0xd6` | `1` | `1010` | `110` |

```rust
use bitfieldx::bitfield;

#[bitfield(u8)]
#[derive(Clone, Copy, Default)]
struct Control {
    #[bits(3)]
    mode: u8,
    #[skip(4)]
    reserved: (),
    enabled: bool,
}

fn main() -> Result<(), &'static str> {
    let mut control = Control::from_bits(0x51);
    assert_eq!(control.mode(), 1);
    assert!(!control.enabled());

    control.set_mode(6)?;
    control.set_enabled(true);
    assert_eq!(control.into_bits(), 0xd6);

    assert!(control.set_mode(8).is_err());
    assert_eq!(control.into_bits(), 0xd6);
    Ok(())
}
```

`mode` accepts `0..=7` even though the setter takes a `u8`. Use `?` to propagate a failed write. The setter for `enabled` returns `()` because every `bool` fits in one bit.

## Layout and accessors

Use `#[bitfield(T)]` on a struct with named fields and no generics or `where` clause. Choose `u8`, `u16`, `u32`, `u64`, or `u128` for `T`. Fields follow declaration order with no implicit padding. Put `#[derive(...)]` after `#[bitfield(T)]` so it applies to the generated `#[repr(transparent)]` wrapper.

| Declaration | Bits | Setter |
|---|---:|---|
| `enabled: bool` | 1 | `set_enabled(bool)` |
| `index: u8` | 8 | `set_index(u8)` |
| `#[bits(4)] priority: u8` | 4 | `set_priority(u8)` checks `0..=15` |
| `#[bits(12)] length: u16` | 12 | `set_length(u16)` checks `0..=4095` |
| `#[skip(3)] reserved: ()` | 3 | No getter or setter |
| `#[bits(2)] state: State` | 2 | `set_state(State)` checks the encoded value |

- `#[bits(N)]` changes the width on the wire. The getter and setter still use the declared Rust type. Without it, an unsigned integer uses its full width.
- `#[skip(N)]` reserves space in the layout. Start with `from_bits(0)` or derive `Default` to initialize reserved bits to zero.
- Use a positive integer literal for `N` and at most one `#[bits]` or `#[skip]` per field. Field doc comments appear on getters.
- Write primitive types directly. The macro does not resolve aliases. Signed integers, `usize`, `isize`, floats, arrays, and references are unsupported as native fields.

### Generated methods

| Method | Behavior |
|---|---|
| `from_bits(bits: T) -> Self` | Wraps the full integer without validating protocol semantics. |
| `into_bits(self) -> T` | Consumes the wrapper and returns all bits. Derive `Clone, Copy` to keep using the value. |
| `field(&self) -> F` | Reads a field of type `F` by value. |
| `set_field(&mut self, value: F)` | Writes a `bool` or a full-width unsigned integer. |
| `set_field(&mut self, value: F) -> Result<(), &'static str>` | Checks narrow integers and custom encodings before writing. |

Conversions inherit the struct’s visibility. Accessors inherit the field’s visibility. Mark fields `pub` or `pub(crate)` for access from other modules. A field named `r#type` generates `r#type()` and `set_type(value)`.

Field names must be unique, including skipped fields. Generated methods cannot collide with each other or with `from_bits` and `into_bits`. Changing the order or width changes the encoding. Narrowing an integer also changes its setter’s return type. Handle `Err` directly instead of matching the error text.

## Byte order and split fields

Convert bytes to an integer in the protocol’s byte order before calling `from_bits`. Bit 0 is always the least significant bit of that integer. Here `index` occupies bits 0–7, bits 8–14 are reserved, and `enabled` occupies bit 15.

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

For little-endian data, use `from_le_bytes` and `to_le_bytes`. If a value spans separate bit ranges, declare each range as a field and combine them in an ordinary method. The `non_contiguous` example joins bits 0–2 and 4–7 while preserving the flag at bit 3. It writes the checked high part first so an overflow cannot leave a partial update.

## Enums and nested bitfields

Declare a custom field with `#[bits(N)]` and provide two visible inherent methods, `const fn from_bits(raw: T) -> Self` and `const fn into_bits(self) -> T`. Use the smallest fixed-width unsigned `T` that can hold `N` bits. For example, 3 bits use `u8` and 12 bits use `u16`. A nested bitfield already provides both methods if its storage type matches.

Decode every in-range bit pattern. An `Unknown` variant can preserve unrecognized codes. A nested getter returns a separate value, so write it back to update the parent.

```rust
use bitfieldx::bitfield;

#[derive(Debug, PartialEq)]
enum State {
    Ready,
    Unknown(u8),
}

impl State {
    const fn from_bits(raw: u8) -> Self {
        match raw {
            1 => Self::Ready,
            other => Self::Unknown(other),
        }
    }

    const fn into_bits(self) -> u8 {
        match self {
            Self::Ready => 1,
            Self::Unknown(raw) => raw,
        }
    }
}

#[bitfield(u8)]
struct Status {
    #[bits(2)]
    state: State,
    #[skip(6)]
    reserved: (),
}

#[bitfield(u16)]
struct Packet {
    sequence: u8,
    #[bits(8)]
    status: Status,
}

fn main() -> Result<(), &'static str> {
    let mut packet = Packet::from_bits(0x8307);
    let mut status = packet.status();
    assert_eq!(status.state(), State::Unknown(3));
    assert!(status.set_state(State::Unknown(4)).is_err());
    status.set_state(State::Ready)?;
    packet.set_status(status)?;
    assert_eq!(packet.into_bits(), 0x8107);
    Ok(())
}
```

## Diagnostics and constant evaluation

| Condition | Result |
|---|---|
| Fields and skipped bits fill the storage exactly | The layout compiles without a width warning. |
| The layout leaves high bits unassigned | The macro warns by default and preserves those bits. Declare intentional gaps with `#[skip(N)]` on `()`. |
| The layout exceeds storage or a field exceeds its type | Compilation fails at the offending field. |
| A width is zero, two layout attributes appear on one field, or `#[skip]` uses a non-unit type | Compilation fails. |
| A setter receives `16` for a 4-bit field | The call returns `Err` without changing any bits. |

The unassigned-bit warning uses Rust’s `deprecated` lint. `deny(deprecated)` or `deny(warnings)` promotes it to an error.

All generated methods are `const fn`. Storing an `Err` in a constant is valid. To reject an invalid value at compile time, assert that the write succeeded. Changing `15` to `16` below makes the assertion fail during constant evaluation.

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

## Run the examples

Run each example from the repository root. Replace `basic` with any name in the table. No arguments are required.

```sh
git clone https://github.com/xiaowine/bitfieldx.git
cd bitfieldx
cargo run --example basic
```

| Example | What it demonstrates |
|---|---|
| [`basic`](https://github.com/xiaowine/bitfieldx/blob/main/examples/basic.rs) | Pack a flag and two integers, then decode the result. |
| [`reserved_bits`](https://github.com/xiaowine/bitfieldx/blob/main/examples/reserved_bits.rs) | Update both sides of a reserved range. |
| [`non_contiguous`](https://github.com/xiaowine/bitfieldx/blob/main/examples/non_contiguous.rs) | Combine a split value without changing the flag between its parts. |
| [`nested`](https://github.com/xiaowine/bitfieldx/blob/main/examples/nested.rs) | Modify a nested bitfield and write it back. |
| [`enum_field`](https://github.com/xiaowine/bitfieldx/blob/main/examples/enum_field.rs) | Preserve unknown enum codes. |
| [`const_eval`](https://github.com/xiaowine/bitfieldx/blob/main/examples/const_eval.rs) | Build a checked constant at compile time. |
| [`overflow`](https://github.com/xiaowine/bitfieldx/blob/main/examples/overflow.rs) | Handle a rejected write and verify the original value. |

## Development

The crate uses Rust 2024. `cargo test` runs the layout and `no_std` consumer tests, the Rust snippets in the English README, and the macro’s compile-fail examples. Run the standalone examples separately with `cargo run --example`.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps --open
```
