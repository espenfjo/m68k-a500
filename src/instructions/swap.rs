use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_ccr},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // SWAP
    if ctx.opword & 0xFFF8 == 0x4840 {
        let reg = bits(ctx.opword, 2, 0) as u8;
        trace!("decode SWAP D{}", reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::SWAP { reg },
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
        Opcode::SWAP { reg } => {
            let old = cpu.d[reg as usize];
            let hi = old >> 16;
            let lo = old & 0xFFFF;
            let result = (lo << 16) | hi;
            cpu.d[reg as usize] = result;
            cpu.set_c(false);
            cpu.set_v(false);
            cpu.set_n(result >> 31 & 1 == 1);
            cpu.set_z(result == 0);
            cpu.cycles += 4;
            debug!(
                "exec SWAP D{} {} -> {} ccr={}",
                reg,
                old,
                result,
                format_ccr(cpu.sr)
            );
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
