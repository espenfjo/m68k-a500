use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn cmpi_b_equal_sets_z_and_does_not_write_back() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // CMPI.B #$12, D0
    ram.write_word(0x0100, 0x0C00).unwrap();
    ram.write_word(0x0102, 0x0012).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x1234_5612;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0x1234_5612, "CMPI must not write destination");
    assert!(cpu.z());
    assert!(!cpu.n());
}

#[test]
fn cmpi_does_not_modify_x_flag() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // CMPI.B #$01, D0  (0 - 1 => borrow, but X should remain unchanged for CMP/CMPI)
    ram.write_word(0x0100, 0x0C00).unwrap();
    ram.write_word(0x0102, 0x0001).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_0000;
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert!(cpu.x(), "CMPI must not change X flag");
}

#[test]
fn cmpi_l_immediate_word_order_is_correct() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .init();
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // CMPI.L #$12345678, D0
    ram.write_word(0x0100, 0x0C80).unwrap();
    ram.write_word(0x0102, 0x1234).unwrap();
    ram.write_word(0x0104, 0x5678).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x1234_5678;

    cpu.step(&mut ram).unwrap();

    assert!(
        cpu.z(),
        "CMPI.L should compare full 32-bit immediate in correct word order"
    );
}
