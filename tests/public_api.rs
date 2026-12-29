//! Exercise the macro from a consumer with strict documentation and safety lints.
#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod wire {
    //! A public API with imports that can shadow generated paths.
    use checked_bitfield::bitfield;

    /// The consumer uses a different result type in this module.
    pub type Result<T, E = u8> = core::result::Result<T, E>;

    /// A control word with a field that spans a byte boundary.
    #[bitfield(u64)]
    #[derive(Clone, Copy)]
    pub struct Control {
        #[skip(51)]
        reserved: (),
        /// Message type on the wire.
        #[bits(12)]
        pub r#type: u16,
        pub enabled: bool,
    }
}

#[test]
fn exported_accessors_preserve_the_top_bit_and_padding() {
    use wire::Control;

    let mut word = Control::from_bits(0x8007_ffff_ffff_ffff);
    word.set_type(0xfff).unwrap();
    assert_eq!(word.into_bits(), u64::MAX);
    let rejected: wire::Result<(), &'static str> = word.set_type(0x1000);
    assert!(rejected.is_err());
    assert_eq!(word.r#type(), 0xfff);
    word.set_enabled(false);
    assert!(!word.enabled());
    assert_eq!(word.into_bits(), 0x7fff_ffff_ffff_ffff);
}

#[test]
fn wider_input_is_checked_before_conversion_to_storage() {
    use checked_bitfield::bitfield;

    #[bitfield(u8)]
    struct Byte {
        #[bits(8)]
        value: u128,
    }

    let mut byte = Byte::from_bits(42);
    assert!(byte.set_value(256).is_err());
    assert!(byte.set_value(u128::MAX).is_err());
    assert_eq!(byte.value(), 42);
    byte.set_value(255).unwrap();
    assert_eq!(byte.into_bits(), 255);
}
