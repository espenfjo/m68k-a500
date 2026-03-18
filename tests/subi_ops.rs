use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn subi_l_updates_data_register_long() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // SUBI.L #$AAAAAAAA, D0
    ram.write_word(0x0100, 0x0480).unwrap();
    ram.write_long(0x0102, 0xAAAA_AAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0xBBBB_BBBB;
    cpu.set_x(false);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0106);
    assert_eq!(cpu.d[0], 0x1111_1111);
    assert!(!cpu.n());
    assert!(!cpu.z());
    assert!(!cpu.v());
    assert!(!cpu.c());
    assert!(!cpu.x());
}

#[test]
fn subi_b_updates_low_byte_only() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // SUBI.B #$03, D1
    ram.write_word(0x0100, 0x0401).unwrap();
    ram.write_word(0x0102, 0x0003).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[1] = 0x1234_5607;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[1], 0x1234_5604);
}
