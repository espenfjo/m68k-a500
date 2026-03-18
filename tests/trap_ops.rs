use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn trap_15_vectors_through_vector_47_and_stacks_return_pc() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // Vector 47 = 32 + 15, used by TRAP #15.
    ram.write_long(47 * 4, 0x0000_0200).unwrap();
    ram.write_word(0x0100, 0x4E4F).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0200);
    assert_eq!(cpu.a[7], 0x0007_FFFA);
    assert_eq!(ram.read_word(0x0007_FFFA).unwrap(), 0x2700);
    assert_eq!(ram.read_long(0x0007_FFFC).unwrap(), 0x0000_0102);
}

#[test]
fn trap_switches_from_usp_to_ssp_before_stacking_frame() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_long(47 * 4, 0x0000_0200).unwrap();
    ram.write_word(0x0100, 0x4E4F).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.usp = 0x1234_5678;
    cpu.set_s(false);

    cpu.step(&mut ram).unwrap();

    assert!(cpu.s());
    assert_eq!(cpu.usp, 0x1234_5678);
    assert_eq!(cpu.a[7], 0x0007_FFFA);
    assert_eq!(ram.read_word(0x0007_FFFA).unwrap(), 0x0700);
    assert_eq!(ram.read_long(0x0007_FFFC).unwrap(), 0x0000_0102);
}
