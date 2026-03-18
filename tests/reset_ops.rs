use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn reset_in_supervisor_mode_decodes_and_continues() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x4E70).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0102);
    assert!(cpu.s());
}

#[test]
fn reset_in_user_mode_raises_privilege_violation() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);
    ram.write_long(0x0020, 0x0000_0200).unwrap();
    ram.write_word(0x0100, 0x4E70).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.usp = 0x1234_5678;
    cpu.set_s(false);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0200);
    assert!(cpu.s());
}
