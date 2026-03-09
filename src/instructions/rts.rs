use tracing::debug;

use crate::{
    CpuError, StepResult,
    bus::Bus,
    instructions::{Instruction, Opcode, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // RTS
    if ctx.opword == 0x4E75 {
        debug!("decode RTS opword=0x{:04X}", ctx.opword);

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
            cpu.pc = bus
                .read_long(cpu.a[7])
                .map_err(|e| CpuError::BusError(e.to_string()))?;
            cpu.a[7] = cpu.a[7].wrapping_add(4);
            debug!("exec RTS old_pc=0x{:08X} new_pc=0x{:08X} old_sp=0x{:08X} new_sp=0x{:08X}", old_pc, cpu.pc, old_sp, cpu.a[7]);
            cpu.cycles += 16;
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
