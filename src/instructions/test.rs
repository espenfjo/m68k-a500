use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    cpu::n_flag,
    helpers::{EaMode, EaSize, EffectiveAddress},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // TST
    if ctx.opword & 0xFFC0 == 0x4A00 {
        debug!("decode TST opword=0x{:04X}", ctx.opword);
        let size: EaSize = (bits(ctx.opword, 7, 6) as u8).try_into()?;
        let ea: EffectiveAddress = (bits(ctx.opword, 5, 0) as u8).try_into()?;
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::TST { size, ea },
        }));
    }
    // BTST
    if ctx.opword & 0xF380 == 0x0100 {
        debug!("decode BTST opword=0x{:04X}", ctx.opword);

        let reg = bits(ctx.opword, 11, 9);
        let mode: EaMode = (bits(ctx.opword, 5, 3) as u8)
            .try_into()
            .map_err(|_| CpuError::IllegalInstruction(ctx.opword))?;
        let reg_src = bits(ctx.opword, 2, 0) as u8;

        if reg == 0b000 {
            let _bit_num = ctx.read_ext_word()?;
        }
        trace!(
            "Extracted reg: D{}, mode: {:?}, reg_src: {}",
            reg, mode, reg_src
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BTST,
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
        Opcode::TST { size, ea } => {
            debug!("exec TST size={:?} ea={:?}", size, ea);
            ea.pre_adjust(cpu, size);
            let result = ea.read(size, cpu, bus)?;
            trace!("exec TST value=0x{:08X}", result);
            cpu.set_z(result & size.mask() == 0);
            cpu.set_n(n_flag(size, result));
            cpu.set_c(false);
            cpu.set_v(false);
            ea.post_adjust(cpu, size);
        }
        Opcode::BTST => {
            cpu.cycles += 4;
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
