//! Handle a rejected write without losing the last valid value.

use checked_bitfield::bitfield;

#[bitfield(u8)]
#[derive(Clone, Copy)]
struct Settings {
    #[bits(4)]
    level: u8,
    #[bits(4)]
    channel: u8,
}

fn main() -> Result<(), &'static str> {
    let mut settings = Settings::from_bits(0xa0);
    settings.set_level(15)?;
    let before = settings.into_bits();
    let error = settings.set_level(16).unwrap_err();
    assert_eq!(settings.into_bits(), before);
    assert_eq!((settings.level(), settings.channel()), (15, 10));
    println!("{error}, unchanged={before:#04x}");
    Ok(())
}
