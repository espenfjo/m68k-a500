use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;
use m68k_emulator::Cpu68000;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn subq_l_dn_to_zero_sets_z() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x7001).unwrap(); // MOVEQ #1,D0
    ram.write_word(0x0102, 0x5380).unwrap(); // SUBQ.L #1,D0

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();
    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0);
    assert!(cpu.z());
    assert!(!cpu.n());
    assert!(!cpu.c());
    assert!(!cpu.v());
}

#[test]
fn subq_l_dn_underflow_sets_ncx() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x7000).unwrap(); // MOVEQ #0,D0
    ram.write_word(0x0102, 0x5380).unwrap(); // SUBQ.L #1,D0

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();
    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0xFFFF_FFFF);
    assert!(!cpu.z());
    assert!(cpu.n());
    assert!(cpu.c());
    assert!(cpu.x());
}

#[test]
fn subq_w_an_updates_address_register_without_touching_ccr() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x5348).unwrap(); // SUBQ.W #1,A0

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x0000_1000;

    cpu.set_n(true);
    cpu.set_z(false);
    cpu.set_v(true);
    cpu.set_c(false);
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[0], 0x0000_0FFF);
    assert!(cpu.n());
    assert!(!cpu.z());
    assert!(cpu.v());
    assert!(!cpu.c());
    assert!(cpu.x());
}

#[test]
fn subq_b_postincrement_memory_writes_back_and_increments_address() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x5318).unwrap(); // SUBQ.B #1,(A0)+

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x0000_0200;
    ram.write_byte(0x0200, 0x05).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(ram.read_byte(0x0200).unwrap(), 0x04);
    assert_eq!(cpu.a[0], 0x0000_0201);
}

#[test]
fn subq_b_postincrement_a7_increments_by_two() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x531F).unwrap(); // SUBQ.B #1,(A7)+

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[7] = 0x0000_0300;
    ram.write_byte(0x0300, 0x02).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(ram.read_byte(0x0300).unwrap(), 0x01);
    assert_eq!(cpu.a[7], 0x0000_0302);
}

#[test]
fn subq_b_predecrement_memory_writes_back_and_decrements_address() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x5320).unwrap(); // SUBQ.B #1,-(A0)

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x0000_0201;
    ram.write_byte(0x0200, 0x09).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[0], 0x0000_0200);
    assert_eq!(ram.read_byte(0x0200).unwrap(), 0x08);
}

#[test]
fn subq_b_predecrement_a7_decrements_by_two() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x5327).unwrap(); // SUBQ.B #1,-(A7)

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[7] = 0x0000_0302;
    ram.write_byte(0x0300, 0x03).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[7], 0x0000_0300);
    assert_eq!(ram.read_byte(0x0300).unwrap(), 0x02);
}
