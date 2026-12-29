//! Derive conversions for a two-bit field and preserve unknown encodings.

use bitfieldx::{BitfieldEnum, bitfield};

#[derive(BitfieldEnum, Debug, PartialEq)]
enum Mode {
    Idle,
    Active,
    Unknown(u8),
}

#[bitfield(u8)]
struct Status {
    #[bits(2)]
    mode: Mode,
    #[bits(6)]
    count: u8,
}

fn main() -> Result<(), &'static str> {
    // The derive generates both conversions, including the unknown case.
    assert_eq!(Mode::from_bits(1), Mode::Active);
    assert_eq!(Mode::from_bits(3).into_bits(), 3);

    let mut status = Status::from_bits(0x17);
    let original = status.mode();
    assert_eq!(original, Mode::Unknown(3));

    // The field still rejects encodings wider than two bits.
    assert!(status.set_mode(Mode::Unknown(4)).is_err());
    assert_eq!(status.mode(), original);
    status.set_mode(Mode::Active)?;
    println!("original={original:?} updated={:?}", status.mode());
    assert_eq!(status.into_bits(), 0x15);
    Ok(())
}
