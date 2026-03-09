use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BccCondition {
    True = 0b0000,
    False = 0b0001,
    High = 0b0010,
    LowOrSame = 0b0011,
    CarryClear = 0b0100,
    CarrySet = 0b0101,
    NotEqual = 0b0110,
    Equal = 0b0111,
    OverflowClear = 0b1000,
    OverflowSet = 0b1001,
    Plus = 0b1010,
    Minus = 0b1011,
    GreaterOrEqual = 0b1100,
    LessThan = 0b1101,
    GreaterThan = 0b1110,
    LessOrEqual = 0b1111,
}

impl TryFrom<u16> for BccCondition {
    type Error = ();

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            0b0000 => Ok(BccCondition::True),
            0b0001 => Ok(BccCondition::False),
            0b0010 => Ok(BccCondition::High),
            0b0011 => Ok(BccCondition::LowOrSame),
            0b0100 => Ok(BccCondition::CarryClear),
            0b0101 => Ok(BccCondition::CarrySet),
            0b0110 => Ok(BccCondition::NotEqual),
            0b0111 => Ok(BccCondition::Equal),
            0b1000 => Ok(BccCondition::OverflowClear),
            0b1001 => Ok(BccCondition::OverflowSet),
            0b1010 => Ok(BccCondition::Plus),
            0b1011 => Ok(BccCondition::Minus),
            0b1100 => Ok(BccCondition::GreaterOrEqual),
            0b1101 => Ok(BccCondition::LessThan),
            0b1110 => Ok(BccCondition::GreaterThan),
            0b1111 => Ok(BccCondition::LessOrEqual),
            _ => Err(()),
        }
    }
}

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // BRA, BCC
    if ctx.opword & 0xf000 == 0x6000 {
        debug!("decode BRA/Bcc opword=0x{:04X}", ctx.opword);
        let disp = bits(ctx.opword, 7, 0) as i8;
        let condition = BccCondition::try_from(bits(ctx.opword, 11, 8))
            .map_err(|_| CpuError::IllegalInstruction(ctx.opword))?;

        let disp: i16 = if disp == 0x0000 {
            ctx.read_ext_word()? as i16
        } else {
            disp as i16
        };

        debug!("decoded BRA/Bcc cond={:?} disp={}", condition, disp);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BRA { condition, disp },
        }));
    }
    Ok(None)
}

pub fn execute<B: crate::bus::Bus>(
    cpu: &mut crate::cpu::Cpu68000,
    _bus: &mut B,
    instruction: Instruction,
) -> Result<StepResult, crate::cpu::CpuError> {
    match instruction.opcode {
        Opcode::BRA { condition, disp } => {
            let should_branch = match condition {
                BccCondition::True => true,
                BccCondition::False => false,
                BccCondition::High => !cpu.c() && !cpu.z(),
                BccCondition::LowOrSame => cpu.c() || cpu.z(),
                BccCondition::CarryClear => !cpu.c(),
                BccCondition::CarrySet => cpu.c(),
                BccCondition::NotEqual => !cpu.z(),
                BccCondition::Equal => cpu.z(),
                BccCondition::OverflowClear => !cpu.v(),
                BccCondition::OverflowSet => cpu.v(),
                BccCondition::Plus => !cpu.n(),
                BccCondition::Minus => cpu.n(),
                BccCondition::GreaterOrEqual => cpu.n() == cpu.v(),
                BccCondition::LessThan => cpu.n() != cpu.v(),
                BccCondition::GreaterThan => !cpu.z() && (cpu.n() == cpu.v()),
                BccCondition::LessOrEqual => cpu.z() || (cpu.n() != cpu.v()),
            };

            if should_branch {
                cpu.pc = cpu.pc.wrapping_add(disp as i32 as u32);
                trace!(
                    "Executing BRA/BCC with condition {:?}: should_branch={} -> new PC=0x{:08X}",
                    condition, should_branch, cpu.pc
                );
                cpu.cycles += 10;
            } else {
                trace!(
                    "Executing BRA/BCC with condition {:?}: should_branch={} -> PC remains 0x{:08X}",
                    condition, should_branch, cpu.pc
                );
                if disp as u16 & 0xFF00 == 0 {
                    cpu.cycles += 8;
                } else {
                    cpu.cycles += 12;
                }
            }
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
