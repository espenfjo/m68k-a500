use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn sne_d0_writes_ff_when_condition_true_and_preserves_ccr() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // SNE D0
    ram.write_word(0x0100, 0x56C0).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x1234_5600;
    cpu.sr = 0x2711;
    cpu.set_z(false);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[0], 0x1234_56FF);
    assert_eq!(cpu.sr, 0x2711);
    assert_eq!(cpu.pc, 0x0000_0102);
}

#[test]
fn st_postincrement_writes_ff_and_advances_a3() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // ST (A3)+
    ram.write_word(0x0100, 0x50DB).unwrap();
    ram.write_byte(0x0200, 0x00).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[3] = 0x0000_0200;
    cpu.sr = 0x2704;

    cpu.step(&mut ram).unwrap();

    assert_eq!(ram.read_byte(0x0200).unwrap(), 0xFF);
    assert_eq!(cpu.a[3], 0x0000_0201);
    assert_eq!(cpu.sr, 0x2704);
    assert_eq!(cpu.pc, 0x0000_0102);
}
