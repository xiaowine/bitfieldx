//! Preserve an unknown nibble when updating the fields on either side.

use checked_bitfield::bitfield;

#[bitfield(u8)]
struct Control {
    #[bits(3)]
    mode: u8,
    #[skip(4)]
    reserved: (),
    enabled: bool,
}

fn main() -> Result<(), &'static str> {
    // Layout from high to low: enabled | reserved | mode.
    let before = 0b0101_0001;
    let mut control = Control::from_bits(before);
    control.set_mode(6)?;
    control.set_enabled(true);
    let after = control.into_bits();
    assert_eq!(after, 0b1101_0110);
    println!("before={before:08b} after={after:08b}");
    Ok(())
}
