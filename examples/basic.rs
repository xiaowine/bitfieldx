//! Pack a flag, a seven-bit length and an eight-bit sequence number.

use checked_bitfield::bitfield;

#[bitfield(u16)]
#[derive(Default)]
struct Header {
    enabled: bool,
    #[bits(7)]
    length: u8,
    sequence: u8,
}

fn main() -> Result<(), &'static str> {
    let mut header = Header::default();
    header.set_enabled(true);
    header.set_length(12)?;
    header.set_sequence(42);

    let raw = header.into_bits();
    assert_eq!(raw, 0x2a19);
    let decoded = Header::from_bits(raw);
    assert!(decoded.enabled());
    assert_eq!((decoded.length(), decoded.sequence()), (12, 42));
    println!("packed={raw:#06x}");
    Ok(())
}
