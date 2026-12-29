//! Exercise the macro from a consumer with strict documentation and safety lints.
#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod wire {
    //! A public API with imports that can shadow generated paths.
    use bitfieldx::bitfield;

    /// The consumer uses a different result type in this module.
    pub type Result<T, E = u8> = core::result::Result<T, E>;

    /// Device codes with gaps and an unrecognized payload.
    #[derive(bitfieldx::BitfieldEnum, Debug, PartialEq)]
    #[repr(u16)]
    pub enum Code {
        /// First known code.
        Ready = 0x100,
        /// Implicitly follows Ready.
        Busy,
        /// Holds the raw integer.
        Other(::core::primitive::u16),
        /// The preceding payload also counts in Rust's numbering.
        Waiting,
        /// Valid in the enum but too large for a 12-bit field.
        Extended = 0x1000,
    }

    /// A control word with a field that spans a byte boundary.
    #[bitfield(u64)]
    #[derive(Clone, Copy)]
    pub struct Control {
        #[skip(51)]
        reserved: (),
        /// Message type on the wire.
        #[bits(12)]
        pub r#type: core::primitive::u16,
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
    use bitfieldx::bitfield;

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

#[test]
fn derived_codes_preserve_gaps_and_check_field_width() {
    use wire::Code;

    #[bitfieldx::bitfield(u16)]
    struct Word {
        #[bits(12)]
        code: Code,
        #[skip(4)]
        reserved: (),
    }

    const RAW: u16 = {
        let mut word = Word::from_bits(0xa000);
        assert!(word.set_code(Code::Busy).is_ok());
        word.into_bits()
    };
    assert_eq!(RAW, 0xa101);
    let mut word = Word::from_bits(RAW);
    assert_eq!(word.code(), Code::Busy);
    assert_eq!(Code::from_bits(0x100), Code::Ready);
    assert_eq!(Code::from_bits(0x102), Code::Other(0x102));
    assert_eq!(Code::from_bits(0x103), Code::Waiting);
    word.set_code(Code::Other(0xfff)).unwrap();
    assert_eq!(word.code(), Code::Other(0xfff));
    assert!(word.set_code(Code::Extended).is_err());
    assert!(word.set_code(Code::Other(u16::MAX)).is_err());
    assert_eq!(word.into_bits(), 0xafff);
}

#[test]
fn qualified_fields_keep_their_width_when_primitive_names_are_shadowed() {
    use core::primitive::u16 as u8;

    #[bitfieldx::bitfield(u16)]
    struct Bytes {
        low: ::core::primitive::u8,
        high: core::primitive::u8,
    }
    let initial: u8 = 0xab00;
    let mut bytes = Bytes::from_bits(initial);
    bytes.set_low(0xff);
    assert_eq!(bytes.high(), 0xab);
    assert_eq!(bytes.into_bits(), 0xabff);
}
