use tracing::debug;

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::{EaMode, EaModeExtended, EffectiveAddress},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // PEA
    if ctx.opword & 0xFFC0 == 0x4840 {
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::new(mode, reg)?;

        let addr = match ea.mode {
            EaMode::AddressRegisterIndirect => 0,
            EaMode::Extended => match ea.extended_mode {
                Some(EaModeExtended::AbsoluteShort) => ctx.read_ext_word()? as i16 as i32 as u32,
                Some(EaModeExtended::AbsoluteLong) => ctx.read_ext_long()?,
                _ => return Err(CpuError::UnimplementedInstruction(ctx.opword)),
            },
            _ => return Err(CpuError::UnimplementedInstruction(ctx.opword)),
        };

        debug!("decoded PEA opword={:04X} ea={:?} addr=0x{:08X}", ctx.opword, ea, addr);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::PEA { ea, addr },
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
        Opcode::PEA { ea, addr } => {
            let push_addr = match ea.mode {
                EaMode::AddressRegisterIndirect => cpu.a[ea.reg as usize],
                _ => addr,
            };

            cpu.a[7] = cpu.a[7].wrapping_sub(4);
            bus.write_long(cpu.a[7], push_addr)
                .map_err(|e| CpuError::BusError(e.to_string()))?;
            debug!("exec PEA ea={:?} pushed_addr=0x{:08X} sp=0x{:08X}", ea, push_addr, cpu.a[7]);
            cpu.cycles += 12;
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
