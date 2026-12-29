//! Combine bits 0–2 and 4–7 while keeping bit 3 independent.

use checked_bitfield::bitfield;

#[bitfield(u8)]
struct Register {
    #[bits(3)]
    value_low: u8,
    enabled: bool,
    #[bits(4)]
    value_high: u8,
}

impl Register {
    const fn value(&self) -> u8 {
        (self.value_high() << 3) | self.value_low()
    }

    fn set_value(&mut self, value: u8) -> Result<(), &'static str> {
        // Write the only part that can overflow first, so failure changes no bits.
        self.set_value_high(value >> 3)?;
        self.set_value_low(value & 0b111)
    }
}

fn main() -> Result<(), &'static str> {
    let mut register = Register::from_bits(0b1010_1101);
    assert_eq!(register.value(), 0b0101_0101);
    register.set_value(42)?;
    assert!(register.set_value(128).is_err());
    let value = register.value();
    let enabled = register.enabled();
    assert_eq!((value, enabled), (42, true));
    let raw = register.into_bits();
    assert_eq!(raw, 0b0101_1010);
    println!("value={value} enabled={enabled} packed={raw:08b}");
    Ok(())
}
