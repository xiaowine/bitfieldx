//! Accept two encodings for Active and always write its current code.

use bitfieldx::bitfield;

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
            1 | 2 => Self::Active,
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
    let mut status = Status::from_bits(0x16);
    let mode = status.mode();
    assert_eq!(mode, Mode::Active);
    status.set_mode(mode)?;
    assert_eq!(status.mode(), Mode::Active);
    assert_eq!(status.count(), 5);
    let updated = status.into_bits();
    assert_eq!(updated, 0x15);

    let mut unknown = Status::from_bits(0x17);
    assert_eq!(unknown.mode(), Mode::Unknown(3));
    unknown.set_mode(unknown.mode())?;
    assert_eq!(unknown.into_bits(), 0x17);
    println!("legacy=0x16 updated={updated:#04x}");
    Ok(())
}
