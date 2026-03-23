use m68k_emulator::bus::Bus;
use m68k_emulator::machine::amiga500::bus::AmigaBus;

#[test]
fn absent_extended_rom_reads_as_all_ones() {
    let bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    assert_eq!(bus.read_byte(0x00F0_0000).unwrap(), 0xFF);
    assert_eq!(bus.read_word(0x00F0_0000).unwrap(), 0xFFFF);
    assert_eq!(bus.read_long(0x00F0_0000).unwrap(), 0xFFFF_FFFF);
    assert_eq!(bus.read_byte(0x00FB_FEF4).unwrap(), 0xFF);
    assert_eq!(bus.read_word(0x00FB_FEF4).unwrap(), 0xFFFF);
    assert_eq!(bus.read_long(0x00FB_FEF4).unwrap(), 0xFFFF_FFFF);
}

#[test]
fn absent_fast_ram_space_reads_as_all_ones_and_ignores_writes() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    assert_eq!(bus.read_byte(0x0020_0000).unwrap(), 0xFF);
    assert_eq!(bus.read_word(0x0020_0000).unwrap(), 0xFFFF);
    assert_eq!(bus.read_long(0x0020_0000).unwrap(), 0xFFFF_FFFF);

    bus.write_long(0x0020_0000, 0x0020_0000).unwrap();

    assert_eq!(bus.read_byte(0x0020_0000).unwrap(), 0xFF);
    assert_eq!(bus.read_word(0x0020_0000).unwrap(), 0xFFFF);
    assert_eq!(bus.read_long(0x0020_0000).unwrap(), 0xFFFF_FFFF);

    assert_eq!(bus.read_byte(0x0080_0000).unwrap(), 0xFF);
    bus.write_long(0x0080_0000, 0x0080_0000).unwrap();
    assert_eq!(bus.read_long(0x0080_0000).unwrap(), 0xFFFF_FFFF);
}

#[test]
fn high_expansion_space_does_not_alias_low_chip_ram() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();
    bus.overlay = false;

    bus.write_long(0x0000_040A, 0x00FC_0326).unwrap();
    bus.write_word(0x0000_040E, 0x0003).unwrap();

    assert_eq!(bus.read_long(0x0000_040C).unwrap(), 0x0326_0003);
    assert_eq!(bus.read_long(0x00C0_040C).unwrap(), 0xFFFF_FFFF);

    bus.write_long(0x00C0_040C, 0xDEAD_BEEF).unwrap();

    assert_eq!(bus.read_long(0x0000_040C).unwrap(), 0x0326_0003);
    assert_eq!(bus.read_long(0x00C0_040C).unwrap(), 0xFFFF_FFFF);
}

#[test]
fn absent_extended_rom_writes_are_ignored() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_word(0x00F0_0000, 0x1234).unwrap();
    assert_eq!(bus.read_word(0x00F0_0000).unwrap(), 0xFFFF);

    bus.write_long(0x00FB_FEF4, 0xDEAD_BEEF).unwrap();
    assert_eq!(bus.read_long(0x00FB_FEF4).unwrap(), 0xFFFF_FFFF);
}

#[test]
fn upper_rom_window_maps_to_real_rom_for_512k_kickstart() {
    let mut rom = vec![0; 512 * 1024];
    let rom_offset = 0x03FEF4usize;
    rom[rom_offset] = 0x12;
    rom[rom_offset + 1] = 0x34;
    rom[rom_offset + 2] = 0x56;
    rom[rom_offset + 3] = 0x78;

    let bus = AmigaBus::new(512 * 1024, rom, None, true, 0, false).unwrap();

    assert_eq!(bus.read_long(0x00FB_FEF4).unwrap(), 0x1234_5678);
}

#[test]
fn absent_high_chip_ram_reads_as_zeroes_and_ignores_writes() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    assert_eq!(bus.read_byte(0x0008_0000).unwrap(), 0x00);
    assert_eq!(bus.read_word(0x0008_0000).unwrap(), 0x0000);
    assert_eq!(bus.read_long(0x0008_0000).unwrap(), 0x0000_0000);

    bus.write_long(0x0008_0000, 0xF2D4_B698).unwrap();

    assert_eq!(bus.read_byte(0x0008_0000).unwrap(), 0x00);
    assert_eq!(bus.read_word(0x0008_0000).unwrap(), 0x0000);
    assert_eq!(bus.read_long(0x0008_0000).unwrap(), 0x0000_0000);
}

#[test]
fn upper_chip_ram_window_aliases_low_chip_ram() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();
    bus.overlay = false;

    bus.write_long(0x0000_1234, 0x1122_3344).unwrap();
    assert_eq!(bus.read_long(0x0010_1234).unwrap(), 0x1122_3344);

    bus.write_word(0x0010_1234, 0xA55A).unwrap();
    assert_eq!(bus.read_word(0x0000_1234).unwrap(), 0xA55A);
    assert_eq!(bus.read_long(0x0008_1234).unwrap(), 0x0000_0000);
}

#[test]
fn serdatr_starts_idle_and_ack_keeps_it_idle_without_pending_input() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);

    bus.write_word(0x00DF_F09C, 0x0800).unwrap();

    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);
}

#[test]
fn reset_devices_restores_overlay_and_idle_serial_state_but_keeps_chip_ram() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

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
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);

    bus.write_byte(0x00BF_E201, 0x02).unwrap();
    bus.write_byte(0x00BF_E001, 0x02).unwrap();
    bus.write_byte(0x00BF_E001, 0x00).unwrap();

    bus.write_word(0x00DF_F09C, 0x0800).unwrap();

    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);
}

#[test]
fn serial_rx_byte_advances_only_after_second_ack() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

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

#[test]
fn custom_byte_reads_return_live_big_endian_beam_bytes() {
    let bus = {
        let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();
        bus.custom.agnus.beam_v = 0x134;
        bus.custom.agnus.beam_h = 0x56;
        bus.custom.agnus.frame_odd = true;
        bus
    };

    assert_eq!(bus.read_word(0x00DF_F004).unwrap(), 0x8001);
    assert_eq!(bus.read_byte(0x00DF_F004).unwrap(), 0x80);
    assert_eq!(bus.read_byte(0x00DF_F005).unwrap(), 0x01);

    assert_eq!(bus.read_word(0x00DF_F006).unwrap(), 0x3456);
    assert_eq!(bus.read_byte(0x00DF_F006).unwrap(), 0x34);
    assert_eq!(bus.read_byte(0x00DF_F007).unwrap(), 0x56);
}

#[test]
fn cia_tod_sources_follow_amiga_frame_and_line_ticks() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    assert_eq!(bus.read_byte(0x00BF_E801).unwrap(), 0x00);
    assert_eq!(bus.read_byte(0x00BF_D800).unwrap(), 0x00);

    // A couple of raster lines should advance the CIAB HSYNC-backed TOD,
    // but not the CIAA VSync-backed TOD.
    bus.advance_cycles(1_000);

    assert_eq!(bus.read_byte(0x00BF_E801).unwrap(), 0x00);
    assert!(bus.read_byte(0x00BF_D800).unwrap() > 0x00);

    // Roughly one PAL frame later, CIAA TOD should tick as well.
    bus.advance_cycles(141_648);

    assert!(bus.read_byte(0x00BF_E801).unwrap() > 0x00);
}

#[test]
fn color_register_byte_writes_follow_current_custom_semantics() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_word(0x00DF_F180, 0x0ABC).unwrap();
    bus.write_byte(0x00DF_F180, 0x12).unwrap();
    assert_eq!(bus.custom.denise.color[0], 0x02BC);

    bus.write_byte(0x00DF_F181, 0x34).unwrap();
    assert_eq!(bus.custom.denise.color[0], 0x0434);
}

#[test]
fn zero_bplcon0_clears_low_five_bits_of_bplcon3() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_word(0x00DF_F106, 0xFFFF).unwrap();
    bus.write_word(0x00DF_F100, 0x0000).unwrap();

    assert_eq!(bus.custom.denise.bplcon3, 0xFFE0);
    assert_eq!(bus.custom.denise.bplcon0, 0x0000);
}

#[test]
fn write_only_custom_registers_read_back_their_latched_value() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_word(0x00DF_F02A, 0x1357).unwrap();
    assert_eq!(bus.read_word(0x00DF_F02A).unwrap(), 0x1357);

    bus.write_word(0x00DF_F058, 0x2468).unwrap();
    assert_eq!(bus.read_word(0x00DF_F058).unwrap(), 0x2468);
}

#[test]
fn cia_word_reads_use_only_the_connected_byte_lane() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_byte(0x00BF_D200, 0x12).unwrap();
    bus.write_byte(0x00BF_E201, 0x34).unwrap();

    assert_eq!(bus.read_word(0x00BF_D200).unwrap(), 0x12FF);
    assert_eq!(bus.read_word(0x00BF_E200).unwrap(), 0xFF34);
}

#[test]
fn cia_word_writes_only_update_the_connected_byte_lane() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_word(0x00BF_D200, 0xABCD).unwrap();
    bus.write_word(0x00BF_E200, 0x5678).unwrap();

    assert_eq!(bus.read_byte(0x00BF_D200).unwrap(), 0xAB);
    assert_eq!(bus.read_word(0x00BF_D200).unwrap(), 0xABFF);
    assert_eq!(bus.read_byte(0x00BF_E201).unwrap(), 0x78);
    assert_eq!(bus.read_word(0x00BF_E200).unwrap(), 0xFF78);
}

#[test]
fn low_overlay_rom_is_mirrored_across_full_512k_window() {
    let mut rom = vec![0; 256 * 1024];
    rom[0] = 0x12;
    rom[1] = 0x34;

    let bus = AmigaBus::new(512 * 1024, rom, None, true, 0, false).unwrap();

    assert_eq!(bus.read_word(0x0000_0000).unwrap(), 0x1234);
    assert_eq!(bus.read_word(0x0004_0000).unwrap(), 0x1234);
}

#[test]
fn kickstart_rom_writes_are_ignored() {
    let mut rom = vec![0; 256 * 1024];
    rom[0] = 0x12;
    rom[1] = 0x34;
    rom[2] = 0x56;
    rom[3] = 0x78;

    let mut bus = AmigaBus::new(512 * 1024, rom, None, true, 0, false).unwrap();

    assert_eq!(bus.read_word(0x0000_0000).unwrap(), 0x1234);
    bus.write_word(0x0000_0000, 0xABCD).unwrap();
    assert_eq!(bus.read_word(0x0000_0000).unwrap(), 0x1234);

    bus.overlay = false;
    assert_eq!(bus.read_long(0x00FC_0000).unwrap(), 0x1234_5678);
    bus.write_long(0x00FC_0000, 0xDEAD_BEEF).unwrap();
    assert_eq!(bus.read_long(0x00FC_0000).unwrap(), 0x1234_5678);
}

#[test]
fn floppy_sense_lines_report_empty_df0_even_when_not_selected() {
    let bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    assert_eq!(bus.read_byte(0x00BF_E001).unwrap() & 0x3C, 0x20);
}

#[test]
fn selected_empty_df0_reports_not_ready_track0_write_protect_and_no_disk() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_byte(0x00BF_D100, 0xF5).unwrap();

    assert_eq!(bus.read_byte(0x00BF_E001).unwrap() & 0x3C, 0x20);
    assert_eq!(bus.read_byte(0x00BF_D100).unwrap() & 0x88, 0x80);
}

#[test]
fn step_pulse_moves_selected_df0_off_track_zero() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_byte(0x00BF_D100, 0xF5).unwrap();
    assert_eq!(bus.read_byte(0x00BF_E001).unwrap() & 0x10, 0x00);

    bus.write_byte(0x00BF_D100, 0xF4).unwrap();
    bus.write_byte(0x00BF_D100, 0xF5).unwrap();

    assert_eq!(bus.read_byte(0x00BF_E001).unwrap() & 0x10, 0x10);
}

#[test]
fn vblank_interrupt_requests_level_3_when_enabled() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_word(0x00DF_F09A, 0xC020).unwrap();
    bus.advance_cycles(2 * 312 * 227);

    assert_eq!(bus.pending_interrupt_level(), 3);
    assert_ne!(bus.custom.regs.intreq & (1 << 5), 0);
}

#[test]
fn long_read_at_top_of_chip_ram_spills_into_open_bus_as_two_word_cycles() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();
    bus.overlay = false;

    bus.write_word(0x0007_FFFE, 0x1234).unwrap();

    assert_eq!(bus.read_long(0x0007_FFFE).unwrap(), 0x1234_0000);
}

#[test]
fn long_write_at_top_of_chip_ram_writes_high_word_and_ignores_open_bus_tail() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();
    bus.overlay = false;

    bus.write_long(0x0007_FFFE, 0xCAFE_BABE).unwrap();

    assert_eq!(bus.read_word(0x0007_FFFE).unwrap(), 0xCAFE);
    assert_eq!(bus.read_word(0x0008_0000).unwrap(), 0x0000);
}

#[test]
fn blitter_modulo_register_writes_are_latched() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_word(0x00DF_F066, 0x1234).unwrap();
    bus.write_word(0x00DF_F054, 0x5678).unwrap();

    assert_eq!(bus.custom.agnus.bltdmod, 0x1234);
    assert_eq!(bus.custom.agnus.bltdpth, 0x5678);
}

#[test]
fn blitter_reports_busy_until_advance_cycles_completes_it() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();
    bus.overlay = false;

    bus.write_word(0x00DF_F096, 0x8240).unwrap();
    bus.write_word(0x0000_0100, 0xA55A).unwrap();

    bus.write_word(0x00DF_F044, 0xFFFF).unwrap();
    bus.write_word(0x00DF_F046, 0xFFFF).unwrap();
    bus.write_word(0x00DF_F048, 0x0000).unwrap();
    bus.write_word(0x00DF_F04A, 0x0100).unwrap();
    bus.write_word(0x00DF_F054, 0x0000).unwrap();
    bus.write_word(0x00DF_F056, 0x0200).unwrap();
    bus.write_word(0x00DF_F040, 0x0FCA).unwrap();
    bus.write_word(0x00DF_F058, 0x0041).unwrap();

    assert_ne!(bus.read_word(0x00DF_F002).unwrap() & 0x4000, 0);
    assert_eq!(bus.read_word(0x0000_0200).unwrap(), 0x0000);

    bus.advance_cycles(8);

    assert_eq!(bus.read_word(0x00DF_F002).unwrap() & 0x4000, 0);
    assert_eq!(bus.read_word(0x0000_0200).unwrap(), 0xA55A);
    assert_ne!(bus.custom.regs.intreq & (1 << 6), 0);
}

#[test]
fn dskbytr_reports_dmaon_only_after_second_matching_dsklen_write() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_word(0x00DF_F096, 0x8210).unwrap();

    bus.write_word(0x00DF_F024, 0x8001).unwrap();
    assert_eq!(bus.read_word(0x00DF_F01A).unwrap(), 0x0000);

    bus.write_word(0x00DF_F024, 0x8001).unwrap();
    assert_eq!(bus.read_word(0x00DF_F01A).unwrap(), 0x4000);

    bus.write_word(0x00DF_F024, 0x0000).unwrap();
    assert_eq!(bus.read_word(0x00DF_F01A).unwrap(), 0x0000);
}

#[test]
fn dskbytr_reports_diskwrite_from_dsklen() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_word(0x00DF_F096, 0x8210).unwrap();
    bus.write_word(0x00DF_F024, 0xC001).unwrap();
    bus.write_word(0x00DF_F024, 0xC001).unwrap();

    assert_eq!(bus.read_word(0x00DF_F01A).unwrap(), 0x6000);
}

#[test]
fn disk_dma_completion_clears_dmaon_and_requests_dskblk() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_word(0x00DF_F096, 0x8210).unwrap();
    bus.write_word(0x00DF_F024, 0x8001).unwrap();
    bus.write_word(0x00DF_F024, 0x8001).unwrap();

    assert_eq!(bus.read_word(0x00DF_F01A).unwrap(), 0x4000);

    bus.advance_cycles(64);

    assert_eq!(bus.read_word(0x00DF_F01A).unwrap(), 0x0000);
    assert_ne!(bus.custom.regs.intreq & (1 << 1), 0);
}

#[test]
fn selected_write_only_custom_register_reads_return_dummy_zero() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.custom.regs.dsksync = 0x1357;
    bus.write_word(0x00DF_F096, 0xAAAA).unwrap();
    bus.write_word(0x00DF_F09A, 0x5555).unwrap();
    bus.write_word(0x00DF_F09E, 0x2468).unwrap();

    assert_eq!(bus.read_word(0x00DF_F07E).unwrap(), 0x0000);
    assert_eq!(bus.read_word(0x00DF_F096).unwrap(), 0x0000);
    assert_eq!(bus.read_word(0x00DF_F09A).unwrap(), 0x0000);
    assert_eq!(bus.read_word(0x00DF_F09E).unwrap(), 0x0000);
}

#[test]
fn keyboard_host_byte_loads_into_ciaa_sdr_one_byte_per_handshake() {
    let mut bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    bus.write_byte(0x00BF_ED01, 0x88).unwrap();
    bus.keyboard.queue_host_byte(b'q');
    bus.poll_host_io();

    assert!(bus.ciaa.interrupt_pending());
    assert_ne!(bus.custom.regs.intreq & (1 << 3), 0);
    assert_eq!(bus.read_byte(0x00BF_EC01).unwrap(), 0xDF);
    assert_eq!(bus.read_word(0x00DF_F018).unwrap(), 0x3800);

    bus.poll_host_io();
    assert_eq!(bus.keyboard.pending_byte(), None);

    bus.write_byte(0x00BF_EE01, 0x40).unwrap();
    bus.write_byte(0x00BF_EE01, 0x00).unwrap();
    bus.poll_host_io();
    assert_eq!(bus.keyboard.pending_byte(), None);
    assert_eq!(bus.read_byte(0x00BF_EC01).unwrap(), 0x00);
}

#[test]
fn idle_mouse_button_inputs_read_inactive() {
    let bus = AmigaBus::new(512 * 1024, vec![0; 256 * 1024], None, true, 0, false).unwrap();

    let ciaa_pra = bus.read_byte(0x00BF_E001).unwrap();
    assert_ne!(ciaa_pra & (1 << 6), 0);
    assert_ne!(ciaa_pra & (1 << 7), 0);

    let potinp = bus.read_word(0x00DF_F016).unwrap();
    assert_ne!(potinp & (1 << 8), 0);
    assert_ne!(potinp & (1 << 10), 0);
    assert_ne!(potinp & (1 << 12), 0);
    assert_ne!(potinp & (1 << 14), 0);
}
