use checked_bitfield::bitfield;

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
        assert_eq!(
            header.set_length(value),
            Err("value for `length` exceeds its 4-bit range")
        );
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
