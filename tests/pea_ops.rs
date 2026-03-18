use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn pea_d16_an_pushes_effective_address() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0000_0800, 0x0000_0100);

    // PEA -0x5556(A2)
    ram.write_word(0x0100, 0x486A).unwrap();
    ram.write_word(0x0102, 0xAAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[2] = 0x0001_0000;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0104);
    assert_eq!(cpu.a[7], 0x0000_07FC);
    assert_eq!(ram.read_long(0x07FC).unwrap(), 0x0000_AAAA);
}

#[test]
fn pea_an_pushes_register_value() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0000_0800, 0x0000_0100);

    // PEA (A2)
    ram.write_word(0x0100, 0x4852).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[2] = 0x1234_5678;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0102);
    assert_eq!(cpu.a[7], 0x0000_07FC);
    assert_eq!(ram.read_long(0x07FC).unwrap(), 0x1234_5678);
}
