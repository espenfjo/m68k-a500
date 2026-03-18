use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn jmp_address_register_indirect_jumps_without_touching_stack() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: JMP (A5)
    ram.write_word(0x0100, 0x4ED5).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[5] = 0x0000_2340;

    let old_sp = cpu.a[7];
    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_2340);
    assert_eq!(cpu.a[7], old_sp);
}

#[test]
fn jmp_pc_displacement_uses_extension_word_base() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: JMP (d16,PC)
    // 0x0102: +0x0010 => base is extension-word PC (0x0102), target 0x0112
    ram.write_word(0x0100, 0x4EFA).unwrap();
    ram.write_word(0x0102, 0x0010).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    let old_sp = cpu.a[7];
    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0112);
    assert_eq!(cpu.a[7], old_sp);
}
