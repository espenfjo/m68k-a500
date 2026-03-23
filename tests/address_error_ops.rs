use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn odd_instruction_fetch_raises_address_error_with_group0_frame() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0101);
    ram.write_long(3 * 4, 0x0000_0200).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0200);
    assert_eq!(cpu.a[7], 0x0007_FFF2);

    assert_eq!(ram.read_word(0x0007_FFF2).unwrap(), 0x0816);
    assert_eq!(ram.read_word(0x0007_FFF4).unwrap(), 0x0000);
    assert_eq!(ram.read_word(0x0007_FFF6).unwrap(), 0x0101);
    assert_eq!(ram.read_word(0x0007_FFF8).unwrap(), 0x0000);
    assert_eq!(ram.read_word(0x0007_FFFA).unwrap(), 0x2700);
    assert_eq!(ram.read_word(0x0007_FFFC).unwrap(), 0x0000);
    assert_eq!(ram.read_word(0x0007_FFFE).unwrap(), 0x0101);
}
