use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn move_w_sr_to_predecrement_stack_writes_word_and_updates_a7() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0000_0200, 0x0000_0100);

    // MOVE.W SR,-(A7)
    ram.write_word(0x0100, 0x40E7).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.sr = 0x2713;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0102);
    assert_eq!(cpu.a[7], 0x0000_01FE);
    assert_eq!(ram.read_word(0x01FE).unwrap(), 0x2713);
    assert_eq!(cpu.sr, 0x2713);
}

#[test]
fn move_w_sr_to_data_register_direct_writes_low_word_only() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0000_0200, 0x0000_0100);

    // MOVE.W SR,D0
    ram.write_word(0x0100, 0x40C0).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.sr = 0x2005;
    cpu.d[0] = 0xAABB_CCDD;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0102);
    assert_eq!(cpu.d[0], 0xAABB_2005);
    assert_eq!(cpu.sr, 0x2005);
}
