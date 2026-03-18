use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;
use m68k_emulator::Cpu68000;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn andi_w_to_sr_masks_status_register() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // ANDI.W #$AAAA, SR
    ram.write_word(0x0100, 0x027C).unwrap();
    ram.write_word(0x0102, 0xAAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.sr = 0xA55A;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0104);
    assert_eq!(cpu.sr, 0xA00A);
}

#[test]
fn andi_w_to_sr_requires_supervisor_mode() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);
    ram.write_long(8 * 4, 0x0000_0200).unwrap();

    ram.write_word(0x0100, 0x027C).unwrap();
    ram.write_word(0x0102, 0xAAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.set_s(false);

    cpu.step(&mut ram).unwrap();

    assert!(cpu.s());
    assert_eq!(cpu.pc, 0x0000_0200);
    assert_eq!(cpu.a[7], 0x0007_FFFA);
    assert_eq!(ram.read_word(0x0007_FFFA).unwrap(), 0x0700);
    assert_eq!(ram.read_long(0x0007_FFFC).unwrap(), 0x0000_0100);
}
