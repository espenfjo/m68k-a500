use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

fn run_single_step(
    opword: u16,
    disp: i16,
    d0: u32,
    z: bool,
) -> (Cpu68000, Ram) {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);
    ram.write_word(0x0100, opword).unwrap();
    ram.write_word(0x0102, disp as u16).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = d0;
    cpu.set_z(z);

    cpu.step(&mut ram).unwrap();
    (cpu, ram)
}

#[test]
fn dbra_branches_using_extension_word_address_as_base() {
    let (cpu, _) = run_single_step(0x51C8, -2, 2, false);

    assert_eq!(cpu.pc, 0x0000_0100);
    assert_eq!(cpu.d[0], 1);
}

#[test]
fn dbra_preserves_upper_word() {
    let (cpu, _) = run_single_step(0x51C8, -2, 0x1234_0001, false);

    assert_eq!(cpu.pc, 0x0000_0100);
    assert_eq!(cpu.d[0], 0x1234_0000);
}

#[test]
fn dbra_falls_through_when_counter_reaches_minus_one() {
    let (cpu, _) = run_single_step(0x51C8, -4, 0xABCD_0000, false);

    assert_eq!(cpu.pc, 0x0000_0104);
    assert_eq!(cpu.d[0], 0xABCD_FFFF);
}

#[test]
fn dbeq_does_not_decrement_when_condition_is_true() {
    let (cpu, _) = run_single_step(0x57C8, 6, 0x1234_0003, true);

    assert_eq!(cpu.pc, 0x0000_0104);
    assert_eq!(cpu.d[0], 0x1234_0003);
}

#[test]
fn dbra_does_not_change_ccr() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);
    ram.write_word(0x0100, 0x51C8).unwrap();
    ram.write_word(0x0102, 0xFFFC).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 1;
    cpu.sr = 0x270F;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.sr, 0x270F);
}
