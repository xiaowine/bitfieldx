//! Build a fixed header at compile time and reject invalid constants.

use checked_bitfield::bitfield;

#[bitfield(u8)]
struct Tag {
    #[bits(4)]
    length: u8,
    #[bits(4)]
    kind: u8,
}

const TAG: u8 = {
    let mut tag = Tag::from_bits(0);
    assert!(tag.set_kind(2).is_ok());
    // Changing 15 to 16 makes the assertion fail during constant evaluation.
    assert!(tag.set_length(15).is_ok());
    tag.into_bits()
};

fn main() {
    assert_eq!(TAG, 0x2f);
    println!("tag={TAG:#04x}");
}
