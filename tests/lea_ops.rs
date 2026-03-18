use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn lea_an_indirect_copies_base_address() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x43D0).unwrap(); // LEA (A0),A1

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x0012_3456;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[1], 0x0012_3456);
}

#[test]
fn lea_an_displacement_applies_signed_word_offset() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x43E8).unwrap(); // LEA (d16,A0),A1
    ram.write_word(0x0102, 0xFFF0).unwrap(); // -16

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x0000_2000;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[1], 0x0000_1FF0);
}

#[test]
fn lea_an_index_uses_index_register_and_disp8() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x43F0).unwrap(); // LEA (d8,A0,Xn),A1
    ram.write_word(0x0102, 0x1004).unwrap(); // D1.W + 4

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x0000_2000;
    cpu.d[1] = 0x0000_0002;

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[1], 0x0000_2006);
}

#[test]
fn lea_absolute_short_sign_extends_address() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x43F8).unwrap(); // LEA (xxx).W,A1
    ram.write_word(0x0102, 0xFFF0).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.a[1], 0xFFFF_FFF0);
}

#[test]
fn lea_pc_relative_forms_use_extension_word_address_as_base() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    ram.write_word(0x0100, 0x43FA).unwrap(); // LEA (d16,PC),A1
    ram.write_word(0x0102, 0x0004).unwrap(); // base 0x0102 + 4 = 0x0106

    ram.write_word(0x0104, 0x45FB).unwrap(); // LEA (d8,PC,Xn),A2
    ram.write_word(0x0106, 0x1004).unwrap(); // D1.W + 4, base 0x0106

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.d[1] = 0x0000_0002;

    cpu.step(&mut ram).unwrap();
    assert_eq!(cpu.a[1], 0x0000_0106);

    cpu.step(&mut ram).unwrap();
    assert_eq!(cpu.a[2], 0x0000_010C);
}
