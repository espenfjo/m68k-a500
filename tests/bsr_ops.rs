use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn bsr_short_branches_and_pushes_return_address() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BSR.S +2 -> branch from 0x0102 to 0x0104.
    ram.write_word(0x0100, 0x6102).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0104);
    assert_eq!(cpu.a[7], 0x0007_FFFC);
    assert_eq!(ram.read_long(cpu.a[7]).unwrap(), 0x0000_0102);
}

#[test]
fn bsr_word_uses_extension_word_address_as_base() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BSR.W +4 -> branch from 0x0102 to 0x0106, return to 0x0104.
    ram.write_word(0x0100, 0x6100).unwrap();
    ram.write_word(0x0102, 0x0004).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0106);
    assert_eq!(cpu.a[7], 0x0007_FFFC);
    assert_eq!(ram.read_long(cpu.a[7]).unwrap(), 0x0000_0104);
}

#[test]
fn bsr_byte_uses_post_opcode_pc_as_base() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BSR.B +0x6E -> branch from 0x0102 to 0x0170, return to 0x0102.
    ram.write_word(0x0100, 0x616E).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0170);
    assert_eq!(cpu.a[7], 0x0007_FFFC);
    assert_eq!(ram.read_long(cpu.a[7]).unwrap(), 0x0000_0102);
}
