use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn jsr_pc_displacement_pushes_return_and_jumps() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: JSR (d16,PC)
    // 0x0102: +0x0010 => base is extension-word PC (0x0102), target 0x0112
    ram.write_word(0x0100, 0x4EBA).unwrap();
    ram.write_word(0x0102, 0x0010).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    let old_sp = cpu.a[7];
    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0112);
    assert_eq!(cpu.a[7], old_sp.wrapping_sub(4));
    assert_eq!(ram.read_long(cpu.a[7]).unwrap(), 0x0000_0104);
}

#[test]
fn jsr_pc_index_uses_index_register_and_disp8() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: JSR (d8,PC,Xn)
    // mode=111 reg=011 => 0x4EBB
    // extension:
    //   index = D0.L (type=Dn, reg=0, size=long)
    //   disp8 = +4
    //   ext = 0x0804
    // base is extension-word PC = 0x0102
    // with D0=0x20 => target 0x0102 + 4 + 0x20 = 0x0126
    ram.write_word(0x0100, 0x4EBB).unwrap();
    ram.write_word(0x0102, 0x0804).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[0] = 0x0000_0020;

    let old_sp = cpu.a[7];
    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0126);
    assert_eq!(cpu.a[7], old_sp.wrapping_sub(4));
    assert_eq!(ram.read_long(cpu.a[7]).unwrap(), 0x0000_0104);
}

#[test]
fn jsr_address_displacement_pushes_return_and_jumps() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: JSR -0x5556(A6)
    ram.write_word(0x0100, 0x4EAE).unwrap();
    ram.write_word(0x0102, 0xAAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[6] = 0x0000_8000;

    let old_sp = cpu.a[7];
    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_2AAA);
    assert_eq!(cpu.a[7], old_sp.wrapping_sub(4));
    assert_eq!(ram.read_long(cpu.a[7]).unwrap(), 0x0000_0104);
}
