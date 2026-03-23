use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn and_l_immediate_source_to_d6_masks_full_register() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // AND.L #$AAAAAAAA, D6
    ram.write_word(0x0100, 0xCCBC).unwrap();
    ram.write_long(0x0102, 0xAAAA_AAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[6] = 0x1234_5678;
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0106);
    assert_eq!(cpu.d[6], 0x0220_0228);
    assert!(cpu.x());
    assert!(!cpu.z());
    assert!(!cpu.v());
    assert!(!cpu.c());
    assert!(!cpu.n());
}
