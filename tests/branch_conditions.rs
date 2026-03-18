use m68k_emulator::Cpu68000;
use m68k_emulator::bus::Bus;
use m68k_emulator::memory::Ram;

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

fn run_branch_short(cond: u16, n: bool, z: bool, v: bool, c: bool) -> u32 {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // Bcc.s +2
    let opword = 0x6000 | ((cond & 0xF) << 8) | 0x0002;
    ram.write_word(0x0100, opword).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.set_n(n);
    cpu.set_z(z);
    cpu.set_v(v);
    cpu.set_c(c);

    cpu.step(&mut ram).unwrap();
    cpu.pc
}

#[test]
fn bra_always_taken() {
    // cond=0b0000 in current implementation
    let pc = run_branch_short(0x0, false, false, false, false);
    assert_eq!(pc, 0x0000_0104);
}

#[test]
fn bcc_condition_matrix() {
    // Cond 1 is BSR on real 68000, but current core models it as "False".
    let cases = [
        // cond, n, z, v, c, should_branch
        (0x2, false, false, false, false, true),  // BHI
        (0x2, false, true, false, false, false),  // BHI
        (0x3, false, false, false, true, true),   // BLS
        (0x3, false, false, false, false, false), // BLS
        (0x4, false, false, false, false, true),  // BCC
        (0x4, false, false, false, true, false),  // BCC
        (0x5, false, false, false, true, true),   // BCS
        (0x5, false, false, false, false, false), // BCS
        (0x6, false, false, false, false, true),  // BNE
        (0x6, false, true, false, false, false),  // BNE
        (0x7, false, true, false, false, true),   // BEQ
        (0x7, false, false, false, false, false), // BEQ
        (0x8, false, false, false, false, true),  // BVC
        (0x8, false, false, true, false, false),  // BVC
        (0x9, false, false, true, false, true),   // BVS
        (0x9, false, false, false, false, false), // BVS
        (0xA, false, false, false, false, true),  // BPL
        (0xA, true, false, false, false, false),  // BPL
        (0xB, true, false, false, false, true),   // BMI
        (0xB, false, false, false, false, false), // BMI
        (0xC, false, false, false, false, true),  // BGE (N==V)
        (0xC, true, false, false, false, false),  // BGE
        (0xD, true, false, false, false, true),   // BLT (N!=V)
        (0xD, false, false, false, false, false), // BLT
        (0xE, false, false, false, false, true),  // BGT (!Z && N==V)
        (0xE, false, true, false, false, false),  // BGT
        (0xF, false, true, false, false, true),   // BLE (Z || N!=V)
        (0xF, false, false, false, false, false), // BLE
    ];

    for (cond, n, z, v, c, should_branch) in cases {
        let pc = run_branch_short(cond, n, z, v, c);
        let expected = if should_branch {
            0x0000_0104
        } else {
            0x0000_0102
        };
        assert_eq!(
            pc, expected,
            "cond=0x{cond:X} n={n} z={z} v={v} c={c} expected_branch={should_branch}"
        );
    }
}
