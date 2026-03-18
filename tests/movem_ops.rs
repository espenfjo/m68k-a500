use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn movem_long_displacement_loads_selected_registers() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: MOVEM.L -0x5556(A6), D1/D3/D5/D7/A1/A3/A5/A7
    // opword: 4CEE, register mask: AAAA, displacement: AAAA
    ram.write_word(0x0100, 0x4CEE).unwrap();
    ram.write_word(0x0102, 0xAAAA).unwrap();
    ram.write_word(0x0104, 0xAAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[6] = 0x0000_8000;

    let base = 0x0000_2AAA;
    let values = [
        0x1111_1111,
        0x3333_3333,
        0x5555_5555,
        0x7777_7777,
        0xAAAA_0001,
        0xAAAA_0003,
        0xAAAA_0005,
        0xAAAA_0007,
    ];

    for (i, value) in values.iter().enumerate() {
        ram.write_long(base + (i as u32) * 4, *value).unwrap();
    }

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0106);
    assert_eq!(cpu.d[1], 0x1111_1111);
    assert_eq!(cpu.d[3], 0x3333_3333);
    assert_eq!(cpu.d[5], 0x5555_5555);
    assert_eq!(cpu.d[7], 0x7777_7777);
    assert_eq!(cpu.a[1], 0xAAAA_0001);
    assert_eq!(cpu.a[3], 0xAAAA_0003);
    assert_eq!(cpu.a[5], 0xAAAA_0005);
    assert_eq!(cpu.a[7], 0xAAAA_0007);
    assert_eq!(cpu.d[0], 0);
    assert_eq!(cpu.a[0], 0);
    assert_eq!(cpu.a[6], 0x0000_8000);
}

#[test]
fn movem_long_displacement_stores_selected_registers() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: MOVEM.L D1/D3/D5/D7/A1/A3/A5/A7, -0x5556(A6)
    // opword: 48EE, register mask: AAAA, displacement: AAAA
    ram.write_word(0x0100, 0x48EE).unwrap();
    ram.write_word(0x0102, 0xAAAA).unwrap();
    ram.write_word(0x0104, 0xAAAA).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[6] = 0x0000_8000;

    cpu.d[1] = 0x1111_1111;
    cpu.d[3] = 0x3333_3333;
    cpu.d[5] = 0x5555_5555;
    cpu.d[7] = 0x7777_7777;
    cpu.a[1] = 0xAAAA_0001;
    cpu.a[3] = 0xAAAA_0003;
    cpu.a[5] = 0xAAAA_0005;
    cpu.a[7] = 0xAAAA_0007;

    let base = 0x0000_2AAA;
    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0106);
    assert_eq!(ram.read_long(base).unwrap(), 0x1111_1111);
    assert_eq!(ram.read_long(base + 0x04).unwrap(), 0x3333_3333);
    assert_eq!(ram.read_long(base + 0x08).unwrap(), 0x5555_5555);
    assert_eq!(ram.read_long(base + 0x0C).unwrap(), 0x7777_7777);
    assert_eq!(ram.read_long(base + 0x10).unwrap(), 0xAAAA_0001);
    assert_eq!(ram.read_long(base + 0x14).unwrap(), 0xAAAA_0003);
    assert_eq!(ram.read_long(base + 0x18).unwrap(), 0xAAAA_0005);
    assert_eq!(ram.read_long(base + 0x1C).unwrap(), 0xAAAA_0007);
    assert_eq!(cpu.a[6], 0x0000_8000);
}

#[test]
fn movem_long_predecrement_uses_reversed_register_mask_encoding() {
    // 0x0100: MOVEM.L D2/D3/A2, -(A7)
    // opword: 48E7, register mask: 3020
    let mut cpu = Cpu68000::default();
    let mut bus = Ram::new(0x4000);

    bus.write_word(0x0100, 0x48E7).unwrap();
    bus.write_word(0x0102, 0x3020).unwrap();

    cpu.pc = 0x0100;
    cpu.a[7] = 0x0200;
    cpu.d[2] = 0x1111_2222;
    cpu.d[3] = 0x3333_4444;
    cpu.a[2] = 0x5555_6666;

    cpu.step(&mut bus).unwrap();

    assert_eq!(cpu.a[7], 0x01F4);
    assert_eq!(bus.read_long(0x01F4).unwrap(), 0x1111_2222);
    assert_eq!(bus.read_long(0x01F8).unwrap(), 0x3333_4444);
    assert_eq!(bus.read_long(0x01FC).unwrap(), 0x5555_6666);
}

#[test]
fn movem_word_sign_extends_loaded_values() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: MOVEM.W (d16,A0), D0/A1
    ram.write_word(0x0100, 0x4CA8).unwrap();
    ram.write_word(0x0102, 0x0201).unwrap();
    ram.write_word(0x0104, 0x0010).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[0] = 0x0000_2000;

    ram.write_word(0x2010, 0x8001).unwrap();
    ram.write_word(0x2012, 0x7FFF).unwrap();

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.pc, 0x0000_0106);
    assert_eq!(cpu.d[0], 0xFFFF_8001);
    assert_eq!(cpu.a[1], 0x0000_7FFF);
}
