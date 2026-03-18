use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn bclr_immediate_absolute_long_clears_memory_bit_and_uses_single_target_address() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BCLR #3,(0x00000200).L
    ram.write_word(0x0100, 0x08B9).unwrap();
    ram.write_word(0x0102, 0x0003).unwrap();
    ram.write_long(0x0104, 0x0000_0200).unwrap();
    ram.write_word(0x0108, 0x4E71).unwrap();
    ram.write_byte(0x0200, 0x0F).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0108);
    assert_eq!(ram.read_byte(0x0200).unwrap(), 0x07);
    assert!(!cpu.z());
}

#[test]
fn bclr_immediate_register_direct_clears_bit_mod_32_and_preserves_other_bits() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BCLR #33,D0 => clears bit 1
    ram.write_word(0x0100, 0x0880).unwrap();
    ram.write_word(0x0102, 0x0021).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x8000_0003;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0x8000_0001);
    assert!(!cpu.z());
    assert_eq!(cpu.pc, 0x0000_0104);
}
