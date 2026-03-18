use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn mulu_w_multiplies_low_words_into_32_bit_result() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // MULU.W (4,A7), D1
    ram.write_word(0x0100, 0xC2EF).unwrap();
    ram.write_word(0x0102, 0x0004).unwrap();
    ram.write_word(0x0204, 0x0008).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.a[7] = 0x0000_0200;
    cpu.d[1] = 0x0000_0007;
    cpu.set_x(true);

    cpu.step(&mut ram).unwrap();

    assert_eq!(cpu.d[1], 56);
    assert!(!cpu.z());
    assert!(!cpu.n());
    assert!(cpu.x(), "MULU must not modify X");
}
