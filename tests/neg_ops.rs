use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn neg_long_data_register_updates_value_and_flags() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // NEG.L D0
    ram.write_word(0x0100, 0x4480).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_0001;
    cpu.set_x(false);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0102);
    assert_eq!(cpu.d[0], 0xFFFF_FFFF);
    assert!(cpu.n());
    assert!(!cpu.z());
    assert!(!cpu.v());
    assert!(cpu.c());
    assert!(cpu.x());
}

#[test]
fn neg_long_zero_result_clears_c_and_x_and_sets_z() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // NEG.L D0
    ram.write_word(0x0100, 0x4480).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_0000;
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0x0000_0000);
    assert!(!cpu.n());
    assert!(cpu.z());
    assert!(!cpu.v());
    assert!(!cpu.c());
    assert!(!cpu.x());
}
