use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn cmp_l_ea_to_dn_sets_flags_without_writing_back() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // CMP.L (4,A6), D0
    ram.write_word(0x0100, 0xB0AE).unwrap();
    ram.write_word(0x0102, 0x0004).unwrap();
    ram.write_long(0x0204, 0x0000_0003).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[6] = 0x0000_0200;
    cpu.d[0] = 0x0000_0005;
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(
        cpu.d[0], 0x0000_0005,
        "CMP must not write the destination register"
    );
    assert!(!cpu.z());
    assert!(!cpu.n());
    assert!(!cpu.c());
    assert!(cpu.x(), "CMP must not modify X");
}

#[test]
fn cmpa_l_a1_a0_sets_z_without_writing_back() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0xB1C9).unwrap(); // CMPA.L A1,A0

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x00F0_0000;
    cpu.a[1] = 0x00F0_0000;
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[0], 0x00F0_0000);
    assert_eq!(cpu.a[1], 0x00F0_0000);
    assert!(cpu.z());
    assert!(!cpu.n());
    assert!(!cpu.c());
    assert!(cpu.x(), "CMPA must not modify X");
}

#[test]
fn cmpa_w_sign_extends_source_before_compare() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0xB2C0).unwrap(); // CMPA.W D0,A1

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_FFFF;
    cpu.a[1] = 0x0000_0000;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[1], 0x0000_0000);
    assert!(!cpu.z());
    assert!(!cpu.n());
    assert!(cpu.c());
}

#[test]
fn cmpm_b_postincrements_both_address_registers_and_sets_flags() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0xB308).unwrap(); // CMPM.B (A0)+,(A1)+
    ram.write_byte(0x0200, 0x12).unwrap();
    ram.write_byte(0x0300, 0x34).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x0000_0200;
    cpu.a[1] = 0x0000_0300;
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[0], 0x0000_0201);
    assert_eq!(cpu.a[1], 0x0000_0301);
    assert!(!cpu.z());
    assert!(!cpu.n());
    assert!(!cpu.c());
    assert!(cpu.x(), "CMPM must not modify X");
}
