use bitfieldx::bitfield;

#[bitfield(u16)]
#[derive(Clone, Copy, Default)]
struct Header {
    index: u8,
    #[skip(3)]
    reserved: (),
    #[bits(4)]
    length: u8,
    enabled: bool,
}

#[test]
fn rejected_lengths_leave_all_bits_intact() {
    let mut header = Header::from_bits(0xad34);
    assert_eq!(header.index(), 0x34);
    assert!(header.enabled());
    assert_eq!(header.length(), 5);
    for value in [16, 255] {
        assert!(header.set_length(value).is_err());
        assert_eq!(header.into_bits(), 0xad34);
    }
    header.set_length(15).unwrap();
    assert_eq!(header.into_bits(), 0xfd34);
    header.set_length(0).unwrap();
    header.set_index(255);
    header.set_enabled(false);
    assert_eq!(header.into_bits(), 0x05ff);
}

#[test]
fn constant_construction_and_full_width_masks() {
    const RAW: u16 = {
        let mut header = Header::from_bits(0);
        header.set_enabled(true);
        assert!(header.set_length(15).is_ok());
        header.into_bits()
    };
    assert_eq!(RAW, 0xf800);
    #[bitfield(u128)]
    struct Full {
        value: u128,
    }
    let mut full = Full::from_bits(0);
    full.set_value(u128::MAX);
    assert_eq!(full.value(), u128::MAX);
    assert_eq!(full.into_bits(), u128::MAX);
}

#[test]
fn every_byte_preserves_reserved_bits_and_neighbors() {
    #[bitfield(::core::primitive::u8)]
    #[derive(Clone, Copy)]
    struct Byte {
        #[bits(3)]
        mode: std::primitive::u8,
        #[skip(4)]
        reserved: (),
        enabled: ::core::primitive::bool,
    }

    for raw in u8::MIN..=u8::MAX {
        let mut byte = Byte::from_bits(raw);
        assert_eq!(byte.mode(), raw & 7);
        assert_eq!(byte.enabled(), raw & 0x80 != 0);
        assert_eq!(byte.into_bits(), raw);
        assert!(byte.set_mode(8).is_err());
        assert_eq!(byte.into_bits(), raw);
        byte.set_mode(!raw & 7).unwrap();
        assert_eq!(byte.into_bits(), raw ^ 7);
        byte.set_enabled(!byte.enabled());
        assert_eq!(byte.into_bits(), raw ^ 0x87);
    }
}

#[test]
fn shifted_127_bit_field_preserves_the_low_bit() {
    #[bitfield(u128)]
    #[derive(Clone, Copy)]
    struct Wide {
        #[skip(1)]
        reserved: (),
        #[bits(127)]
        value: u128,
    }
    let mut word = Wide::from_bits(1);
    word.set_value(1 << 126).unwrap();
    assert_eq!(word.into_bits(), (1 << 127) | 1);
    assert_eq!(word.value(), 1 << 126);
    assert!(word.set_value(1 << 127).is_err());
    assert_eq!(word.into_bits(), (1 << 127) | 1);
    word.set_value(u128::MAX >> 1).unwrap();
    assert_eq!(word.into_bits(), u128::MAX);
    word.set_value(0).unwrap();
    assert_eq!(word.into_bits(), 1);
}

#[test]
#[deny(deprecated)]
fn local_layout_warning_override_preserves_unassigned_bits() {
    #[bitfield(u8)]
    #[allow(deprecated)]
    struct Partial {
        #[bits(3)]
        code: u8,
    }
    let mut value = Partial::from_bits(0xf8);
    value.set_code(5).unwrap();
    assert_eq!(value.into_bits(), 0xfd);
}

#[test]
fn highest_implicit_code_and_unknown_values_round_trip() {
    #[derive(bitfieldx::BitfieldEnum, Debug, PartialEq)]
    #[repr(u8)]
    enum Code {
        Other(std::primitive::u8),
        Penultimate = 254,
        Last,
    }
    assert_eq!(Code::from_bits(255), Code::Last);
    assert_eq!(Code::from_bits(254), Code::Penultimate);
    assert_eq!(Code::from_bits(253), Code::Other(253));
    assert_eq!(Code::from_bits(Code::Other(255).into_bits()), Code::Last);
    for raw in u8::MIN..=u8::MAX {
        assert_eq!(Code::from_bits(raw).into_bits(), raw);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Ready,
    Unknown(u8),
}

impl State {
    const fn from_bits(bits: u8) -> Self {
        match bits {
            1 => Self::Ready,
            raw => Self::Unknown(raw),
        }
    }

    const fn into_bits(self) -> u8 {
        match self {
            Self::Ready => 1,
            Self::Unknown(raw) => raw,
        }
    }
}

#[test]
fn nested_and_unknown_values_round_trip() {
    #[bitfield(u32)]
    struct Packet {
        #[bits(3)]
        state: State,
        #[bits(16)]
        header: Header,
        #[skip(13)]
        reserved: (),
    }
    let mut packet = Packet::from_bits(0xffff_ffff);
    assert_eq!(packet.state(), State::Unknown(7));
    assert!(packet.set_state(State::Unknown(8)).is_err());
    let mut header = packet.header();
    header.set_index(0);
    packet.set_header(header).unwrap();
    assert_eq!(packet.into_bits(), 0xffff_f807);
}
