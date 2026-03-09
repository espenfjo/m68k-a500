use tracing::debug;

use crate::{
    CpuError, StepResult,
    bus::Bus,
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // EXT
    if ctx.opword & 0xFFB8 == 0x4880 {
        let opmode = bits(ctx.opword, 8, 6) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;

        if opmode != 0b010 && opmode != 0b011 {
            return Err(CpuError::IllegalInstruction(ctx.opword));
        }
        debug!(
            "decoded EXT opword={:04X} opmode={:03b} reg={:03b}",
            ctx.opword, opmode, reg
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::EXT { opmode, reg },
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
        Opcode::EXT { opmode, reg } => {
            match opmode {
                0b010 => {
                    let old = cpu.d[reg as usize];
                    let b = (old & 0x00FF) as u8;
                    let w = (b as i8 as i16) as u16; // sign-extend 8 -> 16
                    cpu.d[reg as usize] = (old & 0xFFFF_0000) | (w as u32);
                    cpu.set_n(w >> 15 & 0x1 != 0);
                    cpu.set_z(w == 0);
                }
                0b011 => {
                    let old = cpu.d[reg as usize];
                    let b = (old & 0xFFFF) as u16;
                    let l = (b as i16 as i32) as u32; // sign-extend 16 -> 32
                    cpu.d[reg as usize] = l;
                    cpu.set_n(l >> 31 & 0x1 != 0);
                    cpu.set_z(l == 0);
                }
                _ => unreachable!(),
            }
            cpu.set_v(false);
            cpu.set_c(false);
            debug!("exec EXT");
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
