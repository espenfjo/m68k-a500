use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn eor_l_d1_to_displaced_a1_xors_memory() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // EOR.L D1, -0x5556(A1)
    ram.write_word(0x0100, 0xB3A9).unwrap();
    ram.write_word(0x0102, 0xAAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[1] = 0x0001_0000;
    cpu.d[1] = 0x1234_5678;
    cpu.set_x(true);

    ram.write_long(0x0000_AAAA, 0x89AB_CDEF).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0104);
    assert_eq!(ram.read_long(0x0000_AAAA).unwrap(), 0x9B9F_9B97);
    assert!(cpu.x());
    assert!(cpu.n());
    assert!(!cpu.z());
    assert!(!cpu.v());
    assert!(!cpu.c());
}

#[test]
fn eor_b_d1_to_d0_updates_data_register_direct() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // EOR.B D1, D0
    ram.write_word(0x0100, 0xB300).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_00A5;
    cpu.d[1] = 0x0000_00FF;
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0102);
    assert_eq!(cpu.d[0], 0x0000_005A);
    assert!(cpu.x());
    assert!(!cpu.n());
    assert!(!cpu.z());
    assert!(!cpu.v());
    assert!(!cpu.c());
}
