use tracing::debug;

use crate::{
    CpuError, StepResult,
    bus::Bus,
    instructions::{Instruction, Opcode, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    if ctx.opword == 0x4E71 {
        debug!("decode NOP");
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::NOP,
        }));
    } else if ctx.opword == 0x4E72 {
        let imm = ctx.read_ext_word()?;
        debug!("decode STOP imm=0x{:04X}", imm);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::STOP { imm },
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
        Opcode::NOP => {
            cpu.cycles += 4;
            debug!("exec NOP");
        }
        Opcode::STOP { imm } => {
            cpu.sr = imm;
            cpu.halted = true;
            cpu.cycles += 4;
            debug!("exec STOP sr=0x{:04X}", imm);
            return Ok(StepResult::Halt);
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
