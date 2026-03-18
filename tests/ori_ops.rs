use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn ori_b_absolute_long_uses_single_latched_address() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // ORI.B #$03, (xxx).L with target at 0x00000201.
    ram.write_word(0x0100, 0x0039).unwrap();
    ram.write_word(0x0102, 0x0003).unwrap();
    ram.write_word(0x0104, 0x0000).unwrap();
    ram.write_word(0x0106, 0x0201).unwrap();

    // These bytes would be mis-consumed as a second absolute-long address if
    // the executor resolved the EA again on write.
    ram.write_word(0x0108, 0x0000).unwrap();
    ram.write_word(0x010A, 0x0301).unwrap();

    ram.write_byte(0x0201, 0x00).unwrap();
    ram.write_byte(0x0301, 0xAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0108);
    assert_eq!(ram.read_byte(0x0201).unwrap(), 0x03);
    assert_eq!(ram.read_byte(0x0301).unwrap(), 0xAA);
}
