use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn exg_address_registers_swaps_a2_and_a1() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // EXG A2, A1
    ram.write_word(0x0100, 0xC549).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[2] = 0x2222_2222;
    cpu.a[1] = 0x1111_1111;
    let old_sr = cpu.sr;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0102);
    assert_eq!(cpu.a[2], 0x1111_1111);
    assert_eq!(cpu.a[1], 0x2222_2222);
    assert_eq!(cpu.sr, old_sr);
}

#[test]
fn exg_data_and_address_registers_swaps_banks() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // EXG D0, A1
    ram.write_word(0x0100, 0xC089).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0xDEAD_BEEF;
    cpu.a[1] = 0x1234_5678;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0x1234_5678);
    assert_eq!(cpu.a[1], 0xDEAD_BEEF);
}
