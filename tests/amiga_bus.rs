use m68k_emulator::bus::{Bus, BusError};
use m68k_emulator::machine::amiga500::bus::AmigaBus;

#[test]
fn absent_extended_rom_reads_as_all_ones() {
    let bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true).unwrap();

    assert_eq!(bus.read_byte(0x00F0_0000).unwrap(), 0xFF);
    assert_eq!(bus.read_word(0x00F0_0000).unwrap(), 0xFFFF);
    assert_eq!(bus.read_long(0x00F0_0000).unwrap(), 0xFFFF_FFFF);
}

#[test]
fn absent_extended_rom_writes_still_fault() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true).unwrap();

    assert!(matches!(
        bus.write_word(0x00F0_0000, 0x1234),
        Err(BusError::UnmappedWrite { addr, size: 2, value: 0x1234 }) if addr == 0x00F0_0000
    ));
}

#[test]
fn absent_high_chip_ram_reads_as_all_ones_and_ignores_writes() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true).unwrap();

    assert_eq!(bus.read_byte(0x0008_0000).unwrap(), 0xFF);
    assert_eq!(bus.read_word(0x0008_0000).unwrap(), 0xFFFF);
    assert_eq!(bus.read_long(0x0008_0000).unwrap(), 0xFFFF_FFFF);

    bus.write_long(0x0008_0000, 0xF2D4_B698).unwrap();

    assert_eq!(bus.read_byte(0x0008_0000).unwrap(), 0xFF);
    assert_eq!(bus.read_word(0x0008_0000).unwrap(), 0xFFFF);
    assert_eq!(bus.read_long(0x0008_0000).unwrap(), 0xFFFF_FFFF);
}

#[test]
fn serdatr_starts_idle_and_ack_keeps_it_idle_without_pending_input() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true).unwrap();

    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);

    bus.write_word(0x00DF_F09C, 0x0800).unwrap();

    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);
}

#[test]
fn reset_devices_restores_overlay_and_idle_serial_state_but_keeps_chip_ram() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true).unwrap();

    bus.overlay = false;
    bus.write_long(0x0000_0100, 0x1122_3344).unwrap();
    bus.write_word(0x00DF_F09C, 0x0800).unwrap();

    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);

    bus.reset_devices().unwrap();

    assert!(bus.overlay);
    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);
    assert_eq!(bus.chip_ram.read_long(0x0000_0100).unwrap(), 0x1122_3344);
}

#[test]
fn ciaa_port_a_bit_1_pulse_does_not_inject_paula_serial_data() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true).unwrap();

    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);

    bus.write_byte(0x00BF_E201, 0x02).unwrap();
    bus.write_byte(0x00BF_E001, 0x02).unwrap();
    bus.write_byte(0x00BF_E001, 0x00).unwrap();

    bus.write_word(0x00DF_F09C, 0x0800).unwrap();

    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);
}

#[test]
fn serial_rx_byte_advances_only_after_second_ack() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true).unwrap();

    bus.custom.serialdevice.queue_rx_bytes(b"ab");

    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x7861);

    bus.write_word(0x00DF_F09C, 0x0800).unwrap();
    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x7861);

    bus.write_word(0x00DF_F09C, 0x0800).unwrap();
    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x7862);

    bus.write_word(0x00DF_F09C, 0x0800).unwrap();
    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x7862);

    bus.write_word(0x00DF_F09C, 0x0800).unwrap();
    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);
}
