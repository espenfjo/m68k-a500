use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn suba_w_sign_extends_word_source() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x92C0).unwrap(); // SUBA.W D0,A1

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_FFFF;
    cpu.a[1] = 0x0000_1000;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[1], 0x0000_1001);
    assert_eq!(cpu.d[0], 0x0000_FFFF);
}

#[test]
fn suba_w_updates_full_32_bit_address_register_and_preserves_ccr() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x92C0).unwrap(); // SUBA.W D0,A1

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_0001;
    cpu.d[1] = 0x1234_5678;
    cpu.a[1] = 0x1234_0000;

    cpu.set_n(true);
    cpu.set_z(false);
    cpu.set_v(true);
    cpu.set_c(false);
    cpu.set_x(true);
    let old_sr = cpu.sr;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[1], 0x1233_FFFF);
    assert_eq!(cpu.d[1], 0x1234_5678);
    assert_eq!(cpu.sr, old_sr);
}

#[test]
fn suba_l_subtracts_long_source_into_address_register_and_preserves_ccr() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x93C0).unwrap(); // SUBA.L D0,A1

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_0020;
    cpu.d[1] = 0xCAFE_BABE;
    cpu.a[1] = 0x0000_1000;

    cpu.set_n(false);
    cpu.set_z(true);
    cpu.set_v(false);
    cpu.set_c(true);
    cpu.set_x(false);
    let old_sr = cpu.sr;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[1], 0x0000_0FE0);
    assert_eq!(cpu.d[0], 0x0000_0020);
    assert_eq!(cpu.d[1], 0xCAFE_BABE);
    assert_eq!(cpu.sr, old_sr);
}
