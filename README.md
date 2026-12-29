# bitfieldx

[![crates.io version](https://img.shields.io/crates/v/bitfieldx)](https://crates.io/crates/bitfieldx)
[![Release workflow](https://github.com/xiaowine/bitfieldx/actions/workflows/release.yml/badge.svg)](https://github.com/xiaowine/bitfieldx/actions/workflows/release.yml)
[![Total downloads](https://img.shields.io/crates/d/bitfieldx?color=blue)](https://crates.io/crates/bitfieldx)

English · [简体中文](https://github.com/xiaowine/bitfieldx/blob/main/README.zh-CN.md) · [Reference](https://github.com/xiaowine/bitfieldx/blob/main/docs/reference.md) · [Apache-2.0](https://github.com/xiaowine/bitfieldx/blob/main/LICENSE)

Define bitfields with a Rust struct. `#[bitfield]` checks the layout at compile time, packs the fields into one unsigned integer, and generates `const fn` accessors that work in `no_std` crates.

## Installation

Requires **Rust 1.88.0 or newer**. Add [bitfieldx](https://crates.io/crates/bitfieldx) to your `Cargo.toml`.

```toml
[dependencies]
bitfieldx = "0.1"
```

## Usage

Fields start at the least significant bit. Here `mode` takes the low three bits, `enabled` takes the high bit, and `#[skip(4)]` preserves the four bits between them.

```rust
use bitfieldx::bitfield;

#[bitfield(u8)]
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
    control.set_mode(6)?;
    control.set_enabled(true);
    assert!(control.set_mode(8).is_err());
    assert_eq!(control.into_bits(), 0xd6);
    Ok(())
}
```

`mode` accepts `0..=7`. Writing `8` returns `Err` and leaves the last valid value intact.

## Examples

Run `cargo run --example basic` from the root of the [bitfieldx repository](https://github.com/xiaowine/bitfieldx). For another example, replace `basic` with its filename without `.rs`.

- [Read and write fields](https://github.com/xiaowine/bitfieldx/blob/main/examples/basic.rs) · [Handle overflow](https://github.com/xiaowine/bitfieldx/blob/main/examples/overflow.rs) · [Build constants](https://github.com/xiaowine/bitfieldx/blob/main/examples/const_eval.rs)
- [Preserve reserved bits](https://github.com/xiaowine/bitfieldx/blob/main/examples/reserved_bits.rs) · [Combine split fields](https://github.com/xiaowine/bitfieldx/blob/main/examples/non_contiguous.rs)
- [Derive `BitfieldEnum`](https://github.com/xiaowine/bitfieldx/blob/main/examples/enum_field.rs) · [Map enum codes manually](https://github.com/xiaowine/bitfieldx/blob/main/examples/enum_manual.rs)
- [Nest bitfields](https://github.com/xiaowine/bitfieldx/blob/main/examples/nested.rs)
