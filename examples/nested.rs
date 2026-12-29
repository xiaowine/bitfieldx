//! Read a nested value, modify it and write it back to the parent.

use checked_bitfield::bitfield;

#[bitfield(u8)]
struct Version {
    #[bits(4)]
    minor: u8,
    #[bits(4)]
    major: u8,
}

#[bitfield(u16)]
struct Header {
    sequence: u8,
    #[bits(8)]
    version: Version,
}

fn main() -> Result<(), &'static str> {
    let mut header = Header::from_bits(0x1207);
    let mut version = header.version();
    version.set_minor(3)?;
    assert_eq!(header.version().minor(), 2);
    header.set_version(version)?;
    let updated = header.version();
    println!("version={}.{}", updated.major(), updated.minor());
    assert_eq!(header.into_bits(), 0x1307);
    Ok(())
}
