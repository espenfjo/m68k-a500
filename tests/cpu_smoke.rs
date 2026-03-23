use m68k_emulator::bus::{Bus, BusError};
use m68k_emulator::memory::Ram;
use m68k_emulator::{Cpu68000, StepResult};

fn write_vector_table(ram: &mut Ram, initial_sp: u32, initial_pc: u32) {
    ram.write_long(0x0000, initial_sp).unwrap();
    ram.write_long(0x0004, initial_pc).unwrap();
}

#[test]
fn reset_reads_initial_sp_and_pc() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    assert_eq!(cpu.a[7], 0x0008_0000);
    assert_eq!(cpu.pc, 0x0000_0100);
}

#[test]
fn executes_nop_and_advances_pc() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);
    ram.write_word(0x0100, 0x4E71).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    let result = cpu.step(&mut ram).unwrap();
    assert_eq!(result, StepResult::Continue);
    assert_eq!(cpu.pc, 0x0000_0102);
    assert_eq!(cpu.cycles, 4);
}

#[test]
fn stop_halts_cpu() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);
    ram.write_word(0x0100, 0x4E72).unwrap();
    ram.write_word(0x0102, 0x2700).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    let result = cpu.step(&mut ram).unwrap();
    assert_eq!(result, StepResult::Continue);
    assert!(cpu.stopped);
    assert_eq!(cpu.pc, 0x0000_0104);

    let result2 = cpu.step(&mut ram).unwrap();
    assert_eq!(result2, StepResult::Continue);
    assert!(cpu.stopped);
    assert_eq!(cpu.pc, 0x0000_0104);
}

struct InterruptBus {
    ram: Ram,
    pending_level: u8,
    acknowledged_level: Option<u8>,
    advanced_cycles: u64,
}

impl Bus for InterruptBus {
    fn advance_cycles(&mut self, delta_cycles: u64) {
        self.advanced_cycles += delta_cycles;
    }

    fn poll_host_io(&mut self) {}

    fn pending_interrupt_level(&self) -> u8 {
        self.pending_level
    }

    fn acknowledge_interrupt(&mut self, level: u8) {
        self.acknowledged_level = Some(level);
        self.pending_level = 0;
    }

    fn read_byte(&self, addr: u32) -> Result<u8, BusError> {
        self.ram.read_byte(addr)
    }

    fn write_byte(&mut self, addr: u32, value: u8) -> Result<(), BusError> {
        self.ram.write_byte(addr, value)
    }
}

#[test]
fn stop_wakes_on_autovector_interrupt() {
    let mut bus = InterruptBus {
        ram: Ram::new(1024 * 1024),
        pending_level: 0,
        acknowledged_level: None,
        advanced_cycles: 0,
    };
    write_vector_table(&mut bus.ram, 0x0008_0000, 0x0000_0100);
    bus.ram.write_long(26 * 4, 0x0000_0200).unwrap();
    bus.ram.write_word(0x0100, 0x4E72).unwrap();
    bus.ram.write_word(0x0102, 0x2000).unwrap();
    bus.ram.write_word(0x0200, 0x4E71).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut bus).unwrap();

    assert_eq!(cpu.step(&mut bus).unwrap(), StepResult::Continue);
    assert!(cpu.stopped);
    assert_eq!(cpu.pc, 0x0000_0104);

    bus.pending_level = 2;
    assert_eq!(cpu.step(&mut bus).unwrap(), StepResult::Continue);
    assert!(!cpu.stopped);
    assert_eq!(bus.acknowledged_level, Some(2));
    assert_eq!(cpu.pc, 0x0000_0200);
    assert_eq!(cpu.imask(), 2);
    assert_eq!(bus.advanced_cycles, 48);
}

#[test]
fn bra_short_branches_backwards() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: NOP
    // 0x0102: BRA.S -2 (branch to 0x0102, infinite self-loop)
    ram.write_word(0x0100, 0x4E71).unwrap();
    ram.write_word(0x0102, 0x60FE).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();

    let r1 = cpu.step(&mut ram).unwrap();
    assert_eq!(r1, StepResult::Continue);
    assert_eq!(cpu.pc, 0x0000_0102);

    let r2 = cpu.step(&mut ram).unwrap();
    assert_eq!(r2, StepResult::Continue);
    assert_eq!(cpu.pc, 0x0000_0102);
}

#[test]
fn bne_taken_when_z_clear() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: BNE.S +4 -> 0x0106
    ram.write_word(0x0100, 0x6604).unwrap();
    ram.write_word(0x0102, 0x4E71).unwrap(); // NOP (skipped)
    ram.write_word(0x0104, 0x4E71).unwrap(); // NOP (skipped)
    ram.write_word(0x0106, 0x4E71).unwrap(); // NOP (target)

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.set_z(false);

    let result = cpu.step(&mut ram).unwrap();
    assert_eq!(result, StepResult::Continue);
    assert_eq!(cpu.pc, 0x0000_0106);
}

#[test]
fn bne_not_taken_when_z_set() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: BNE.S +4
    ram.write_word(0x0100, 0x6604).unwrap();

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.set_z(true);

    let result = cpu.step(&mut ram).unwrap();
    assert_eq!(result, StepResult::Continue);
    assert_eq!(cpu.pc, 0x0000_0102);
}

#[test]
fn bcs_taken_when_c_set() {
    let mut ram = Ram::new(1024 * 1024);
    write_vector_table(&mut ram, 0x0008_0000, 0x0000_0100);

    // 0x0100: BCS.S +2 -> 0x0104
    ram.write_word(0x0100, 0x6502).unwrap();
    ram.write_word(0x0102, 0x4E71).unwrap(); // skipped
    ram.write_word(0x0104, 0x4E71).unwrap(); // target

    let mut cpu = Cpu68000::new();
    cpu.reset(&mut ram).unwrap();
    cpu.set_c(true);

    let result = cpu.step(&mut ram).unwrap();
    assert_eq!(result, StepResult::Continue);
    assert_eq!(cpu.pc, 0x0000_0104);
}
