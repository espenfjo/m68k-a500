use m68k_emulator::{bus::Bus, cpu::Cpu68000, memory::Ram};

#[test]
fn abcd_b_d1_d1_adds_packed_bcd_in_place() {
    let mut ram = Ram::new(0x2000);
    // ABCD.B D1, D1
    ram.write_word(0x0100, 0xC301).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.pc = 0x0100;
    cpu.d[1] = 0x1234_4545;
    cpu.set_x(false);
    cpu.set_z(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[1], 0x1234_4590);
    assert!(!cpu.x());
    assert!(!cpu.c());
    assert!(!cpu.z());
}

#[test]
fn abcd_b_predecrement_uses_address_register_bytes_and_sets_carry() {
    let mut ram = Ram::new(0x2000);
    // ABCD.B -(A1), -(A0)
    ram.write_word(0x0100, 0xC109).unwrap();
    ram.write_byte(0x0200, 0x01).unwrap();
    ram.write_byte(0x0300, 0x99).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.pc = 0x0100;
    cpu.a[0] = 0x0201;
    cpu.a[1] = 0x0301;
    cpu.set_x(false);
    cpu.set_z(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[0], 0x0200);
    assert_eq!(cpu.a[1], 0x0300);
    assert_eq!(ram.read_byte(0x0200).unwrap(), 0x00);
    assert!(cpu.x());
    assert!(cpu.c());
    assert!(cpu.z());
}
