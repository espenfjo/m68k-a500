use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn sub_l_dn_to_dn_updates_destination_register() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // SUB.L D0, D1
    ram.write_word(0x0100, 0x9280).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 30;
    cpu.d[1] = 30;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[1], 0);
    assert!(cpu.z());
    assert!(!cpu.n());
}
