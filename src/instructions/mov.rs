use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    cpu::n_flag,
    helpers::{EaSize, EffectiveAddress},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // MOVEQ
    if ctx.opword & 0xf100 == 0x7000 {
        let reg = bits(ctx.opword, 11, 9);
        let data = bits(ctx.opword, 7, 0) as i8; // sign-extend to 16 bits
        trace!(
            "decoded MOVEQ dst=D{} imm={} (0x{:02X})",
            reg, data, data as u8
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MOVEQ { reg, data },
        }));
    }
    // MOVE
    if (ctx.opword >> 12) & 0b11 != 0b00 {
        let size: EaSize = EaSize::parse(bits(ctx.opword, 13, 12) as u8, true)?;
        let destination_reg = bits(ctx.opword, 11, 9) as u8;
        let destination_mode = bits(ctx.opword, 8, 6) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let dst = EffectiveAddress::new(destination_mode, destination_reg)?;
        let src = EffectiveAddress::new(mode, reg)?;

        trace!("decoded MOVE size={:?} src={:?} dst={:?}", size, src, dst);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MOVE { size, dst, src },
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
        Opcode::MOVE { size, dst, src } => {
            dst.pre_adjust(cpu, size);
            src.pre_adjust(cpu, size);
            let result = src.read(size, cpu, bus)?;
            dst.write(cpu, bus, size, result)?;
            debug!(
                "exec MOVE size={:?} src={:?} dst={:?} value=0x{:08X}",
                size, src, dst, result
            );
            cpu.set_z(result & size.mask() == 0);
            cpu.set_n(n_flag(size, result));
            cpu.set_c(false);
            cpu.set_v(false);
            dst.post_adjust(cpu, size);
            src.post_adjust(cpu, size);
        }

        Opcode::MOVEQ { reg, data } => {
            let value = data as i32 as u32; // or from imm8 directly
            cpu.d[reg as usize] = value;
            cpu.set_c(false);
            cpu.set_v(false);
            cpu.set_z(data == 0);
            cpu.set_n((value as i32) < 0);
            cpu.cycles += 4;
            debug!("exec MOVEQ dst=D{} imm={} value=0x{:08X}", reg, data, value);
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
