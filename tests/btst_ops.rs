use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn btst_immediate_register_direct_consumes_extension_and_sets_z_when_clear() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BTST #0,D0
    ram.write_word(0x0100, 0x0800).unwrap();
    ram.write_word(0x0102, 0x0000).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0104);
    assert!(cpu.z());
    assert_eq!(cpu.d[0], 0);
}

#[test]
fn btst_immediate_register_direct_clears_z_when_bit_is_set() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BTST #0,D0
    ram.write_word(0x0100, 0x0800).unwrap();
    ram.write_word(0x0102, 0x0000).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 1;

    cpu.step(&mut ram).unwrap();

    assert!(!cpu.z());
    assert_eq!(cpu.pc, 0x0000_0104);
}

#[test]
fn btst_immediate_register_direct_wraps_bit_index_mod_32() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BTST #32,D0 => tests bit 0
    ram.write_word(0x0100, 0x0800).unwrap();
    ram.write_word(0x0102, 0x0020).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 1;

    cpu.step(&mut ram).unwrap();

    assert!(!cpu.z());
}

#[test]
fn btst_immediate_memory_uses_byte_sized_bit_index() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BTST #3,(A0)
    ram.write_word(0x0100, 0x0810).unwrap();
    ram.write_word(0x0102, 0x0003).unwrap();
    ram.write_byte(0x0200, 0x08).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x0200;

    cpu.step(&mut ram).unwrap();

    assert!(!cpu.z());
    assert_eq!(cpu.pc, 0x0000_0104);
}
