use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn lsr_l_immediate_decodes_and_shifts_register() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // LSR.L #1, D0
    ram.write_word(0x0100, 0xE288).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_0006;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0x0000_0003);
    assert!(!cpu.c());
    assert!(!cpu.z());
    assert!(!cpu.n());
}

#[test]
fn lsl_l_immediate_decodes_and_shifts_register() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // LSL.L #3, D0
    ram.write_word(0x0100, 0xE788).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_0006;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0x0000_0030);
    assert!(!cpu.c());
    assert!(!cpu.x());
    assert!(!cpu.z());
    assert!(!cpu.n());
    assert!(!cpu.v());
}

#[test]
fn rol_l_immediate_decodes_and_rotates_register() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // ROL.L #4, D2
    ram.write_word(0x0100, 0xE99A).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[2] = 0x1234_5678;
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[2], 0x2345_6781);
    assert!(cpu.c());
    assert!(cpu.x(), "ROL must not modify X");
    assert!(!cpu.z());
    assert!(!cpu.n());
    assert!(!cpu.v());
}

#[test]
fn asr_b_immediate_count_zero_means_eight_and_sign_extends_low_byte() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // ASR.B #8, D1
    ram.write_word(0x0100, 0xE001).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[1] = 0x1234_0081;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[1], 0x1234_00FF);
    assert!(cpu.c());
    assert!(cpu.x());
    assert!(!cpu.z());
    assert!(cpu.n());
}

#[test]
fn asr_l_register_count_decodes_and_shifts_register() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // ASR.L D2, D0
    ram.write_word(0x0100, 0xE4A0).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x8000_0006;
    cpu.d[2] = 0x0000_0002;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0xE000_0001);
    assert!(cpu.c());
    assert!(cpu.x());
    assert!(!cpu.z());
    assert!(cpu.n());
    assert!(!cpu.v());
}

#[test]
fn roxl_b_immediate_decodes_and_rotates_through_extend() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // ROXL.B #1, D5
    ram.write_word(0x0100, 0xE315).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[5] = 0x1234_0040;
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[5], 0x1234_0081);
    assert!(!cpu.c());
    assert!(!cpu.x());
    assert!(!cpu.z());
    assert!(cpu.n());
    assert!(!cpu.v());
}

#[test]
fn lsr_w_memory_displacement_shifts_word_at_effective_address() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // LSR.W 2(A7)
    ram.write_word(0x0100, 0xE2EF).unwrap();
    ram.write_word(0x0102, 0x0002).unwrap();
    ram.write_word(0x0008_0002, 0x8003).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(ram.read_word(0x0008_0002).unwrap(), 0x4001);
    assert!(cpu.c());
    assert!(cpu.x());
    assert!(!cpu.z());
    assert!(!cpu.n());
}
