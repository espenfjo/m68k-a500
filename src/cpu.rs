use std::process::exit;

use thiserror::Error;
use tracing::{debug, error, trace};

use crate::bus::{Bus, BusError};
use crate::exception::Exception::{self, IllegalInstruction};
use crate::helpers::EaSize;
use crate::instructions::decode::DecodeCtx;
use crate::instructions::{
    Instruction, Opcode, add_sub, bra, clr, cmp, decode, div_mul, ext, format_sr, jump, lea, link,
    mov, movem, nop_stop, or, pea, rts, shift, swap, test,
};

#[derive(Debug, Error)]
pub enum CpuError {
    #[error("parse error: {0}")]
    InstructionParseError(String),
    #[error("illegal instruction opword=0x{0:04X}")]
    IllegalInstruction(u16),
    #[error("unimplemented instruction opword=0x{0:04X}")]
    UnimplementedInstruction(u16),

    #[error(transparent)]
    Bus(#[from] BusError),

    #[error("division by zero {0}")]
    DivisionByZero(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepResult {
    Continue,
    Halt,
}

#[derive(Debug, Clone)]
pub struct Cpu68000 {
    pub d: [u32; 8],
    pub a: [u32; 8],
    pub usp: u32,
    pub ssp: u32,
    pub pc: u32,
    pub sr: u16,
    pub cycles: u64,
    pub halted: bool,
    pub stopped: bool,
}

impl Default for Cpu68000 {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu68000 {
    fn handle_bus_exception<B: Bus>(
        &mut self,
        bus: &mut B,
        bus_error: BusError,
        stacked_pc: u32,
        ir: u16,
        is_instruction: bool,
    ) -> Result<StepResult, CpuError> {
        match bus_error {
            BusError::AddressErrorRead { addr, .. } => self.raise_group0_exception(
                bus,
                Exception::AddressError,
                stacked_pc,
                addr,
                ir,
                true,
                is_instruction,
                if is_instruction {
                    self.program_fc()
                } else {
                    self.data_fc()
                },
            ),
            BusError::AddressErrorWrite { addr, .. } => self.raise_group0_exception(
                bus,
                Exception::AddressError,
                stacked_pc,
                addr,
                ir,
                false,
                is_instruction,
                if is_instruction {
                    self.program_fc()
                } else {
                    self.data_fc()
                },
            ),
            BusError::UnmappedRead { addr, size } | BusError::OverlayHiddenRead { addr, size } => {
                error!("Unmapped read 0x{addr:08X} size={size}");
                exit(1);
                self.raise_group0_exception(
                    bus,
                    Exception::BusError,
                    stacked_pc,
                    addr,
                    ir,
                    true,
                    is_instruction,
                    if is_instruction {
                        self.program_fc()
                    } else {
                        self.data_fc()
                    },
                )
            }
            BusError::UnmappedWrite { addr, size, .. }
            | BusError::OverlayHiddenWrite { addr, size, .. } => {
                error!("Unmapped write 0x{addr:08X} size={size}");
                self.raise_group0_exception(
                    bus,
                    Exception::AccessFault,
                    stacked_pc,
                    addr,
                    ir,
                    false,
                    is_instruction,
                    if is_instruction {
                        self.program_fc()
                    } else {
                        self.data_fc()
                    },
                )
            }
            BusError::RomWrite { .. } => Ok(StepResult::Continue),
            _ => Err(CpuError::Bus(bus_error)),
        }
    }

    pub fn new() -> Self {
        Self {
            d: [0; 8],
            a: [0; 8],
            usp: 0,
            ssp: 0,
            pc: 0,
            sr: 0,
            cycles: 0,
            halted: false,
            stopped: false,
        }
    }

    pub fn reset<B: Bus>(&mut self, bus: &mut B) -> Result<(), CpuError> {
        let initial_sp = bus.read_long(0)?;
        let initial_pc = bus.read_long(4)?;

        self.ssp = initial_sp;
        self.usp = 0;

        self.a[7] = self.ssp;
        self.pc = initial_pc;
        self.sr = 0x2700;
        self.cycles = 0;
        self.halted = false;
        self.stopped = false;
        Ok(())
    }

    fn service_pending_interrupt<B: Bus>(
        &mut self,
        bus: &mut B,
    ) -> Result<Option<StepResult>, CpuError> {
        let level = bus.pending_interrupt_level();
        if level > self.imask() {
            let cycles_before = self.cycles;
            bus.acknowledge_interrupt(level);
            self.halted = false;
            self.stopped = false;
            let result = self.raise_interrupt(bus, level, self.pc)?;
            bus.advance_cycles(self.cycles - cycles_before);
            return Ok(Some(result));
        }

        Ok(None)
    }

    pub fn step<B: Bus>(&mut self, bus: &mut B) -> Result<StepResult, CpuError> {
        if self.halted {
            return Ok(StepResult::Halt);
        }

        bus.poll_host_io();

        if let Some(result) = self.service_pending_interrupt(bus)? {
            return Ok(result);
        }

        if self.stopped {
            const STOP_IDLE_CYCLES: u64 = 4;
            self.cycles += STOP_IDLE_CYCLES;
            bus.advance_cycles(STOP_IDLE_CYCLES);

            if let Some(result) = self.service_pending_interrupt(bus)? {
                return Ok(result);
            }

            trace!(
                "stopped pc=0x{:08X} sr={} cycles={}",
                self.pc,
                format_sr(self.sr),
                self.cycles
            );
            return Ok(StepResult::Continue);
        }

        let fetch_pc = self.pc;
        let opword = match bus.read_word(self.pc) {
            Ok(w) => w,
            Err(bus_error) => return self.handle_bus_exception(bus, bus_error, fetch_pc, 0, true),
        };
        trace!("fetch pc=0x{fetch_pc:08X} opword=0x{opword:04X}");

        let mut ctx = DecodeCtx {
            bus,
            opword,
            start_pc: self.pc,
            next_pc: self.pc + 2,
        };
        let instruction = match decode(&mut ctx) {
            Ok(i) => i,
            Err(err) => match err {
                CpuError::Bus(bus_error) => {
                    return self.handle_bus_exception(
                        bus,
                        bus_error,
                        ctx.start_pc,
                        ctx.opword,
                        true,
                    );
                }
                CpuError::InstructionParseError(_) => {
                    self.raise_exception(bus, IllegalInstruction, ctx.start_pc)?;
                    return Ok(StepResult::Continue);
                }
                CpuError::IllegalInstruction(_) => {
                    self.raise_exception(bus, IllegalInstruction, ctx.start_pc)?;
                    return Ok(StepResult::Continue);
                }
                _ => return Err(err),
            },
        };
        trace!(
            "decode pc=0x{:08X} opword=0x{:04X} next_pc=0x{:08X} instr={}",
            ctx.start_pc, instruction.raw, ctx.next_pc, instruction.opcode
        );

        let start_pc = ctx.start_pc;
        let next_pc = ctx.next_pc;

        self.pc = next_pc;
        let cycles_before = self.cycles;
        let ir = instruction.raw;
        let result = match self.execute(bus, instruction, start_pc) {
            Ok(sr) => sr,
            Err(CpuError::Bus(bus_error)) => {
                self.handle_bus_exception(bus, bus_error, start_pc, ir, false)?
            }
            Err(err) => return Err(err),
        };

        // Advance bus cycles for video frames?
        bus.advance_cycles(self.cycles - cycles_before);

        trace!(
            "complete pc=0x{:08X} sr={} cycles={} halted={}",
            self.pc,
            format_sr(self.sr),
            self.cycles,
            self.halted
        );
        Ok(result)
    }

    fn execute<B: Bus>(
        &mut self,
        bus: &mut B,
        instruction: Instruction,
        previous_pc: u32,
    ) -> Result<StepResult, CpuError> {
        match instruction.opcode {
            Opcode::BRA { .. } | Opcode::BSR { .. } | Opcode::DBCC { .. } | Opcode::SCC { .. } => {
                bra::execute(self, bus, instruction)
            }
            Opcode::BCHG { .. }
            | Opcode::BTST { .. }
            | Opcode::BCLR { .. }
            | Opcode::BSET { .. }
            | Opcode::TST { .. } => test::execute(self, bus, instruction),
            Opcode::CMP { .. }
            | Opcode::CMPR { .. }
            | Opcode::CMPA { .. }
            | Opcode::CMPM { .. } => cmp::execute(self, bus, instruction),
            Opcode::JMP { .. } | Opcode::JSR { .. } => jump::execute(self, bus, instruction),
            Opcode::LEA { .. } => lea::execute(self, bus, instruction),
            Opcode::PEA { .. } => pea::execute(self, bus, instruction),
            Opcode::LINK { .. }
            | Opcode::UNLK { .. }
            | Opcode::MOVEUSP { .. }
            | Opcode::MOVEFROMSR { .. }
            | Opcode::MOVETOSR { .. } => link::execute(self, bus, instruction),
            Opcode::MOVEQ { .. } | Opcode::MOVE { .. } => mov::execute(self, bus, instruction),
            Opcode::MOVEM { .. } => movem::execute(self, bus, instruction),
            Opcode::TRAP { .. }
            | Opcode::RESET
            | Opcode::NOP
            | Opcode::STOP { .. }
            | Opcode::RTE => nop_stop::execute(self, bus, instruction),
            Opcode::AND { .. }
            | Opcode::EOR { .. }
            | Opcode::OR { .. }
            | Opcode::ORI { .. }
            | Opcode::EORI { .. }
            | Opcode::ANDI { .. }
            | Opcode::ORItoSR { .. }
            | Opcode::EORItoSR { .. }
            | Opcode::ANDItoSR { .. } => or::execute(self, bus, instruction),
            Opcode::RTS => rts::execute(self, bus, instruction),
            Opcode::ADDI { .. }
            | Opcode::SUBI { .. }
            | Opcode::SUB { .. }
            | Opcode::SUBR { .. }
            | Opcode::ADD { .. }
            | Opcode::ADDA { .. }
            | Opcode::ADDR { .. }
            | Opcode::SUBA { .. } => add_sub::execute(self, bus, instruction),
            Opcode::ABCD { .. } | Opcode::EXG { .. } | Opcode::EXT { .. } => {
                ext::execute(self, bus, instruction)
            }
            Opcode::CLR { .. } | Opcode::NEG { .. } | Opcode::NOT { .. } => {
                clr::execute(self, bus, instruction)
            }
            Opcode::ASL { .. }
            | Opcode::ASLReg { .. }
            | Opcode::ASR { .. }
            | Opcode::ASRM { .. }
            | Opcode::LSL { .. }
            | Opcode::LSLReg { .. }
            | Opcode::LSR { .. }
            | Opcode::LSRM { .. }
            | Opcode::ROLReg { .. }
            | Opcode::RORReg { .. }
            | Opcode::ROXLReg { .. }
            | Opcode::ROXRReg { .. } => shift::execute(self, bus, instruction),
            Opcode::SWAP { .. } => swap::execute(self, bus, instruction),
            Opcode::DIVS { .. }
            | Opcode::DIVU { .. }
            | Opcode::MULS { .. }
            | Opcode::MULU { .. } => div_mul::execute(self, bus, instruction),

            Opcode::Unknown(raw) => match raw >> 12 {
                0xA => self.raise_exception(bus, Exception::LineAEmulator, previous_pc),
                0xF => self.raise_exception(bus, Exception::LineFEmulator, previous_pc),
                _ if raw == 0x4E7B || raw == 0x4E7A => {
                    self.raise_exception(bus, Exception::IllegalInstruction, previous_pc)
                }
                _ => Err(CpuError::UnimplementedInstruction(raw)),
            },

            _ => Err(CpuError::UnimplementedInstruction(instruction.raw)),
        }
    }
}

pub fn n_flag(size: EaSize, result: u32) -> bool {
    match size {
        EaSize::Byte => (result & 0x80) != 0,
        EaSize::Word => (result & 0x8000) != 0,
        EaSize::Long => (result & 0x8000_0000) != 0,
    }
}

const SR_IMASK: u16 = 0b111 << 8; // bits 10..8
const SR_C: u16 = 1 << 0;
const SR_V: u16 = 1 << 1;
const SR_Z: u16 = 1 << 2;
const SR_N: u16 = 1 << 3;
const SR_X: u16 = 1 << 4;
const SR_S: u16 = 1 << 13;
const SR_T: u16 = 1 << 15;

macro_rules! sr_flag_accessors {
    ($get:ident, $set:ident, $mask:ident) => {
        #[inline(always)]
        pub fn $get(&self) -> bool {
            (self.sr & $mask) != 0
        }

        #[inline(always)]
        pub fn $set(&mut self, val: bool) {
            if val {
                self.sr |= $mask;
            } else {
                self.sr &= !$mask;
            }
        }
    };
}

impl Cpu68000 {
    pub fn s(&self) -> bool {
        (self.sr & SR_S) != 0
    }

    fn switch_supervisor_mode(&mut self, new_s: bool) {
        if self.s() == new_s {
            return;
        }

        if new_s {
            debug!("Cpu entering supervisor mode");
            self.usp = self.a[7];
            self.a[7] = self.ssp;
        } else {
            debug!("Cpu entering user mode");
            self.ssp = self.a[7];
            self.a[7] = self.usp;
        }
    }

    pub fn set_sr_word(&mut self, new_sr: u16) {
        let new_s = (new_sr & SR_S) != 0;
        self.switch_supervisor_mode(new_s);
        self.sr = new_sr;
    }

    pub fn set_s(&mut self, val: bool) {
        self.switch_supervisor_mode(val);

        if val {
            self.sr |= SR_S;
        } else {
            self.sr &= !SR_S;
        }
    }

    sr_flag_accessors!(c, set_c, SR_C);
    sr_flag_accessors!(v, set_v, SR_V);
    sr_flag_accessors!(z, set_z, SR_Z);
    sr_flag_accessors!(n, set_n, SR_N);
    sr_flag_accessors!(x, set_x, SR_X);

    sr_flag_accessors!(t, set_t, SR_T);

    #[inline(always)]
    pub fn imask(&self) -> u8 {
        ((self.sr & SR_IMASK) >> 8) as u8
    }

    #[inline(always)]
    pub fn data_fc(&self) -> u8 {
        if self.s() { 0b101 } else { 0b001 }
    }

    #[inline(always)]
    pub fn program_fc(&self) -> u8 {
        if self.s() { 0b110 } else { 0b010 }
    }

    #[inline(always)]
    pub fn set_imask(&mut self, val: u8) {
        let val = val & 0b111; // clamp to 0..7
        self.sr = (self.sr & !SR_IMASK) | ((val as u16) << 8);
    }
}

#[cfg(test)]
mod tests {
    use super::Cpu68000;

    #[test]
    fn set_s_does_not_switch_stack_banks_when_mode_is_unchanged() {
        let mut cpu = Cpu68000::new();
        cpu.sr = 0x2700;
        cpu.a[7] = 0x1000;
        cpu.ssp = 0x1000;
        cpu.usp = 0x2000;

        cpu.set_s(true);

        assert_eq!(cpu.a[7], 0x1000);
        assert_eq!(cpu.ssp, 0x1000);
        assert_eq!(cpu.usp, 0x2000);
    }

    #[test]
    fn set_sr_word_only_switches_stack_banks_on_s_transition() {
        let mut cpu = Cpu68000::new();
        cpu.sr = 0x2700;
        cpu.a[7] = 0x1234;
        cpu.ssp = 0x1234;
        cpu.usp = 0x5678;

        cpu.set_sr_word(0x2000);

        assert_eq!(cpu.a[7], 0x1234);
        assert_eq!(cpu.ssp, 0x1234);
        assert_eq!(cpu.usp, 0x5678);

        cpu.set_sr_word(0x0000);

        assert_eq!(cpu.a[7], 0x5678);
        assert_eq!(cpu.ssp, 0x1234);
        assert_eq!(cpu.usp, 0x5678);
    }
}
