//! Convert a two-bit field to an enum without losing unknown encodings.

use checked_bitfield::bitfield;

#[derive(Debug, PartialEq)]
enum Mode {
    Idle,
    Active,
    Unknown(u8),
}

impl Mode {
    const fn from_bits(raw: u8) -> Self {
        match raw {
            0 => Self::Idle,
            1 => Self::Active,
            other => Self::Unknown(other),
        }
    }

    const fn into_bits(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Active => 1,
            Self::Unknown(raw) => raw,
        }
    }
}

#[bitfield(u8)]
struct Status {
    #[bits(2)]
    mode: Mode,
    #[bits(6)]
    count: u8,
}

fn main() -> Result<(), &'static str> {
    let mut status = Status::from_bits(0x17);
    let original = status.mode();
    assert_eq!(original, Mode::Unknown(3));
    status.set_mode(Mode::Active)?;
    println!("original={original:?} updated={:?}", status.mode());
    assert_eq!(status.into_bits(), 0x15);
    Ok(())
}
