use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn and_w_register_to_displacement_destination_updates_memory() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // AND.W D0, -0x5556(A6)
    ram.write_word(0x0100, 0xC16E).unwrap();
    ram.write_word(0x0102, 0xAAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[6] = 0x0000_8000;
    cpu.d[0] = 0x1234_00F0;
    cpu.set_x(true);

    ram.write_word(0x2AAA, 0x0FF3).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0104);
    assert_eq!(ram.read_word(0x2AAA).unwrap(), 0x00F0);
    assert!(!cpu.z());
    assert!(!cpu.n());
    assert!(!cpu.v());
    assert!(!cpu.c());
    assert!(cpu.x());
}

#[test]
fn and_w_effective_address_to_data_register_updates_low_word() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // AND.W D0, D1 encoded as AND.W <ea>,D1 with source D0
    ram.write_word(0x0100, 0xC240).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_0FF0;
    cpu.d[1] = 0xAAAA_F0F0;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[1], 0xAAAA_00F0);
    assert!(!cpu.z());
    assert!(!cpu.n());
}
