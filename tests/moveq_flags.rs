use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;
use m68k_emulator::Cpu68000;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn moveq_zero_sets_z_and_clears_nvc() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);
    ram.write_word(0x0100, 0x7000).unwrap(); // MOVEQ #0,D0

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0);
    assert!(cpu.z());
    assert!(!cpu.n());
    assert!(!cpu.v());
    assert!(!cpu.c());
}

#[test]
fn moveq_negative_sign_extends_and_sets_n() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);
    ram.write_word(0x0100, 0x70FF).unwrap(); // MOVEQ #-1,D0

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0xFFFF_FFFF);
    assert!(!cpu.z());
    assert!(cpu.n());
    assert!(!cpu.v());
    assert!(!cpu.c());
}
