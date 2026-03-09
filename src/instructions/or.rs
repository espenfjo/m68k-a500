use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    cpu::n_flag,
    helpers::{EaSize, EffectiveAddress},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // ORI
    if ctx.opword & 0xff00 == 0x0000 {
        if ctx.opword == 0x003C {
            trace!("ORI TO CCR");
            todo!();
        } else if ctx.opword == 0x007c {
            trace!("ORI TO SR");
            let data = ctx.read_ext_word()?;
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::ORItoSR { data },
            }));
        } else {
            let size: EaSize = EaSize::parse(bits(ctx.opword, 7, 6) as u8, false)?;
            let ea: EffectiveAddress = (bits(ctx.opword, 5, 0) as u8).try_into()?;
            let data = match size {
                EaSize::Byte => (ctx.read_ext_word()? & 0xff) as u32,
                EaSize::Word => ctx.read_ext_word()? as u32,
                EaSize::Long => ctx.read_ext_long()?,
            };
            trace!("decoded ORI size={:?} ea={:?}", size, ea);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::ORI { size, ea, data },
            }));
        }
    }
    Ok(None)
}

pub fn execute<B: crate::bus::Bus>(
    cpu: &mut crate::cpu::Cpu68000,
    bus: &mut B,
    instruction: Instruction,
) -> Result<StepResult, crate::cpu::CpuError> {
    match instruction.opcode {
        Opcode::ORI { size, ea, data } => {
            ea.pre_adjust(cpu, size);

            let dst = ea.read(size, cpu, bus)?;
            let result = dst | (data & size.mask());
            debug!(
                "exec ORI size={:?} ea={:?} value=0x{:08X}",
                size, ea, result
            );
            ea.write(cpu, bus, size, result)?;
            cpu.set_z(result & size.mask() == 0);
            cpu.set_n(n_flag(size, result));
            cpu.set_c(false);
            cpu.set_v(false);
            ea.post_adjust(cpu, size);
        }
        Opcode::ORItoSR { data } => {
            cpu.sr |= data;
            trace!("ORI to SR: sr={:16b}", cpu.sr);
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
