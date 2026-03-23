use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    cpu::n_flag,
    helpers::{EaSize, EffectiveAddress, ea_r_cycles, ea_w_cycles},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_ccr, format_value},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // MOVEQ
    if ctx.opword & 0xf100 == 0x7000 {
        let reg = bits(ctx.opword, 11, 9);
        let data = bits(ctx.opword, 7, 0) as i8; // sign-extend to 16 bits
        trace!("decode MOVEQ D{} <- #{} (0x{:02X})", reg, data, data as u8);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MOVEQ { reg, data },
        }));
    }
    // MOVE
    if matches!(ctx.opword >> 12, 0x1..=0x3) {
        let size = EaSize::decode(bits(ctx.opword, 13, 12) as u8, true, ctx.opword)?;
        let destination_reg = bits(ctx.opword, 11, 9) as u8;
        let destination_mode = bits(ctx.opword, 8, 6) as u8;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let dst = EffectiveAddress::decode(destination_mode, destination_reg, ctx.opword)?;
        let src = EffectiveAddress::decode(mode, reg, ctx.opword)?;

        trace!("decode MOVE{} {} -> {}", size.suffix(), src, dst);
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
            // MOVEA (destination = address register) does not affect condition codes.
            if dst.mode != crate::helpers::EaMode::AddressRegisterDirect {
                cpu.set_z(result & size.mask() == 0);
                cpu.set_n(n_flag(size, result));
                cpu.set_c(false);
                cpu.set_v(false);
            }
            // MOVE: 4 base + ea read penalty (src) + ea write penalty (dst)
            cpu.cycles += 4 + ea_r_cycles(&src, size) + ea_w_cycles(&dst, size);
            dst.post_adjust(cpu, size);
            src.post_adjust(cpu, size);
            debug!(
                "exec MOVE{} {} -> {} value={} ccr={}",
                size.suffix(),
                src,
                dst,
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }

        Opcode::MOVEQ { reg, data } => {
            let value = data as i32 as u32; // or from imm8 directly
            cpu.d[reg as usize] = value;
            cpu.set_c(false);
            cpu.set_v(false);
            cpu.set_z(data == 0);
            cpu.set_n((value as i32) < 0);
            cpu.cycles += 4;
            debug!(
                "exec MOVEQ #{} -> D{} value={} ccr={}",
                data,
                reg,
                format_value(EaSize::Long, value),
                format_ccr(cpu.sr)
            );
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
