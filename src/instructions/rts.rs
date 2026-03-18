use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    instructions::{Instruction, Opcode, decode::DecodeCtx, format_value},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // RTS
    if ctx.opword == 0x4E75 {
        trace!("decode RTS");

        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::RTS,
        }));
    }
    Ok(None)
}

pub fn execute<B: crate::bus::Bus>(
    cpu: &mut crate::cpu::Cpu68000,
    bus: &mut B,
    instruction: Instruction,
) -> Result<StepResult, crate::cpu::CpuError> {
    match instruction.opcode {
        Opcode::RTS => {
            let old_pc = cpu.pc;

            let old_sp = cpu.a[7];
            cpu.pc = bus.read_long(cpu.a[7])?;
            cpu.a[7] = cpu.a[7].wrapping_add(4);
            debug!(
                "exec RTS: return {} -> {} SP {} -> {}",
                format_value(crate::helpers::EaSize::Long, old_pc),
                format_value(crate::helpers::EaSize::Long, cpu.pc),
                format_value(crate::helpers::EaSize::Long, old_sp),
                format_value(crate::helpers::EaSize::Long, cpu.a[7])
            );
            cpu.cycles += 16;
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
