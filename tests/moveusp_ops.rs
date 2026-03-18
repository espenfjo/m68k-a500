use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn move_address_register_to_usp_updates_usp_only() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // MOVE A0, USP
    ram.write_word(0x0100, 0x4E60).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x1234_5678;
    cpu.a[7] = 0xAAAA_0000;
    cpu.usp = 0xDEAD_BEEF;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0102);
    assert_eq!(cpu.usp, 0x1234_5678);
    assert_eq!(cpu.a[7], 0xAAAA_0000);
}

#[test]
fn move_usp_to_address_register_reads_usp_only() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // MOVE USP, A0
    ram.write_word(0x0100, 0x4E68).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x1111_2222;
    cpu.a[7] = 0xAAAA_0000;
    cpu.usp = 0x8765_4321;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0102);
    assert_eq!(cpu.a[0], 0x8765_4321);
    assert_eq!(cpu.a[7], 0xAAAA_0000);
}
