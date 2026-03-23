use m68k_emulator::{bus::Bus, cpu::Cpu68000, memory::Ram};

#[test]
fn divs_w_immediate_updates_d0_with_signed_quotient_and_remainder() {
    let mut ram = Ram::new(0x2000);
    // DIVS.W #$AAAA, D0
    ram.write_word(0x0100, 0x81FC).unwrap();
    ram.write_word(0x0102, 0xAAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.pc = 0x0100;
    cpu.d[0] = 0xFFFF_5554; // -43692
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0x0000_0002);
    assert!(!cpu.n());
    assert!(!cpu.z());
    assert!(!cpu.v());
    assert!(!cpu.c());
    assert!(cpu.x(), "DIVS must not modify X");
}

#[test]
fn divs_w_sets_overflow_when_signed_quotient_does_not_fit_word() {
    let mut ram = Ram::new(0x2000);
    // DIVS.W #1, D0
    ram.write_word(0x0100, 0x81FC).unwrap();
    ram.write_word(0x0102, 0x0001).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.pc = 0x0100;
    cpu.d[0] = 0x0001_0000;

    cpu.step(&mut ram).unwrap();

    assert_eq!(
        cpu.d[0], 0x0001_0000,
        "overflow must leave destination unchanged"
    );
    assert!(cpu.v());
    assert!(!cpu.c());
}
