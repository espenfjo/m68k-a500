use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn bra_word_negative_branches_to_self() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BRA.W -2 (base is the extension-word address 0x0102, back to 0x0100)
    ram.write_word(0x0100, 0x6000).unwrap();
    ram.write_word(0x0102, 0xFFFE).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();
    assert_eq!(cpu.pc, 0x0000_0100);
}

#[test]
fn bne_word_not_taken_advances_pc_past_extension() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BNE.W +2 (not taken because Z=1)
    ram.write_word(0x0100, 0x6600).unwrap();
    ram.write_word(0x0102, 0x0002).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.set_z(true);

    cpu.step(&mut ram).unwrap();
    assert_eq!(cpu.pc, 0x0000_0104);
}

#[test]
fn bne_word_taken_uses_extension_word_address_as_base() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // BNE.W -2 => target 0x0100 (base is 0x0102)
    ram.write_word(0x0100, 0x6600).unwrap();
    ram.write_word(0x0102, 0xFFFE).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.set_z(false);

    cpu.step(&mut ram).unwrap();
    assert_eq!(cpu.pc, 0x0000_0100);
}
