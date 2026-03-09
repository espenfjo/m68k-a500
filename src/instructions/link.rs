use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // ORI
    if ctx.opword & 0xFFF8 == 0x4E50 {
        let reg = bits(ctx.opword, 2, 0) as u8;
        let word = ctx.read_ext_word()? as i16 as i32;
        trace!("decoded LINK reg={:3b} word={:04x}", reg, word);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::LINK { reg, word },
        }));
    } else if ctx.opword & 0xFFF8 == 0x4E58 {
        let reg = bits(ctx.opword, 2, 0) as u8;
        trace!("decoded UNLK reg={:3b}", reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::UNLK { reg },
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
        Opcode::LINK { reg, word } => {
            cpu.a[7] = cpu.a[7].wrapping_sub(4);
            bus.write_long(cpu.a[7], cpu.a[reg as usize])
                .map_err(|e| CpuError::BusError(e.to_string()))?;
            cpu.a[reg as usize] = cpu.a[7];
            cpu.a[7] = cpu.a[7].wrapping_add((word as i16 as i32) as u32);

            debug!("exec LINK reg {} word {}", reg, word as i32);
        }
        Opcode::UNLK { reg } => {
            cpu.a[7] = cpu.a[reg as usize];
            cpu.a[reg as usize] = bus
                .read_long(cpu.a[7])
                .map_err(|e| CpuError::BusError(e.to_string()))?;
            cpu.a[7] = cpu.a[7].wrapping_add(4);

            debug!("exec UNLK reg {}", reg);
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
