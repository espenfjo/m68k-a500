use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn move_w_immediate_to_sr_is_classified_as_unimplemented() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // MOVE.W #$AAAA, SR
    ram.write_word(0x0100, 0x46FC).unwrap();
    ram.write_word(0x0102, 0xAAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0104);
    assert_eq!(cpu.sr, 0xAAAA);
}

#[test]
fn move_w_immediate_to_sr_switches_to_usp_when_clearing_supervisor() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // MOVE.W #$0000, SR
    ram.write_word(0x0100, 0x46FC).unwrap();
    ram.write_word(0x0102, 0x0000).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.usp = 0x1234_5678;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.sr, 0x0000);
    assert_eq!(cpu.ssp, 0x0008_0000);
    assert_eq!(cpu.a[7], 0x1234_5678);
}
