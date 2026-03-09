use std::fmt::Display;

use crate::bus::Bus;
use crate::helpers::EaSize;
use crate::instructions::decode::DecodeCtx;

use crate::instructions::{
    Instruction, Opcode, add_sub, bra, cmp, decode, ext, jump, lea, link, mov, nop_stop, or, pea,
    rts, test,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CpuError {
    InstructionParseError(String),
    IllegalInstruction(u16),
    UnimplementedInstruction(u16),
    BusError(String),
}

impl Display for CpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CpuError::IllegalInstruction(raw) => write!(f, "Illegal instruction: 0x{raw:04X}"),
            CpuError::UnimplementedInstruction(raw) => {
                write!(f, "Unimplemented instruction: 0x{raw:04X}")
            }
            CpuError::BusError(msg) => write!(f, "Bus error: {msg}"),
            CpuError::InstructionParseError(msg) => write!(f, "Instruction parse error: {msg}"),
        }
    }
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
    pub pc: u32,
    pub sr: u16,
    pub cycles: u64,
    pub halted: bool,
}

impl Default for Cpu68000 {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu68000 {
    pub fn new() -> Self {
        Self {
            d: [0; 8],
            a: [0; 8],
            pc: 0,
            sr: 0,
            cycles: 0,
            halted: false,
        }
    }

    pub fn reset<B: Bus>(&mut self, bus: &mut B) -> Result<(), CpuError> {
        let initial_sp = bus
            .read_long(0)
            .map_err(|e| CpuError::BusError(e.to_string()))?;
        let initial_pc = bus
            .read_long(4)
            .map_err(|e| CpuError::BusError(e.to_string()))?;

        self.a[7] = initial_sp;
        self.pc = initial_pc;
        self.sr = 0;
        self.cycles = 0;
        self.halted = false;
        Ok(())
    }

    pub fn step<B: Bus>(&mut self, bus: &mut B) -> Result<StepResult, CpuError> {
        if self.halted {
            return Ok(StepResult::Halt);
        }

        let opword = bus
            .read_word(self.pc)
            .map_err(|e| CpuError::BusError(e.to_string()))?;

        let mut ctx = DecodeCtx {
            bus,
            opword,
            start_pc: self.pc,
            next_pc: self.pc + 2,
        };
        let instruction = decode(&mut ctx)?;

        self.pc = ctx.next_pc;

        // debug!(
        //     "decode->exec instr=0x{:04X} ({}) at PC=0x{:08X}",
        //     instruction.raw, instruction.opcode, ctx.start_pc
        // );
        self.execute(bus, instruction)
    }

    fn execute<B: Bus>(
        &mut self,
        bus: &mut B,
        instruction: Instruction,
    ) -> Result<StepResult, CpuError> {
        match instruction.opcode {
            Opcode::BRA { .. } => bra::execute(self, bus, instruction),
            Opcode::BTST { .. } | Opcode::TST { .. } => test::execute(self, bus, instruction),
            Opcode::CMP { .. } => cmp::execute(self, bus, instruction),
            Opcode::JSR { .. } => jump::execute(self, bus, instruction),
            Opcode::LEA { .. } => lea::execute(self, bus, instruction),
            Opcode::PEA { .. } => pea::execute(self, bus, instruction),
            Opcode::LINK { .. } | Opcode::UNLK { .. } => link::execute(self, bus, instruction),
            Opcode::MOVEQ { .. } | Opcode::MOVE { .. } => mov::execute(self, bus, instruction),
            Opcode::NOP | Opcode::STOP { .. } => nop_stop::execute(self, bus, instruction),
            Opcode::ORI { .. } | Opcode::ORItoSR { .. } => or::execute(self, bus, instruction),
            Opcode::RTS { .. } => rts::execute(self, bus, instruction),
            Opcode::SUB { .. } | Opcode::ADD { .. } => add_sub::execute(self, bus, instruction),
            Opcode::EXT { .. } => ext::execute(self, bus, instruction),

            Opcode::Unknown(raw) => Err(CpuError::IllegalInstruction(raw)),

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
    sr_flag_accessors!(c, set_c, SR_C);
    sr_flag_accessors!(v, set_v, SR_V);
    sr_flag_accessors!(z, set_z, SR_Z);
    sr_flag_accessors!(n, set_n, SR_N);
    sr_flag_accessors!(x, set_x, SR_X);
    sr_flag_accessors!(s, set_s, SR_S);
    sr_flag_accessors!(t, set_t, SR_T);

    #[inline(always)]
    pub fn imask(&self) -> u8 {
        ((self.sr & SR_IMASK) >> 8) as u8
    }

    #[inline(always)]
    pub fn set_imask(&mut self, val: u8) {
        let val = val & 0b111; // clamp to 0..7
        self.sr = (self.sr & !SR_IMASK) | ((val as u16) << 8);
    }
}
