use tracing::{debug, info, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    exception::Exception,
    instructions::{Instruction, Opcode, decode::DecodeCtx, format_sr},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    if (ctx.opword & 0xFFF0) == 0x4E40 {
        let vector = (ctx.opword & 0x000F) as u8;
        trace!("decode TRAP #{}", vector);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::TRAP { vector },
        }));
    } else if ctx.opword == 0x4E70 {
        trace!("decode RESET");
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::RESET,
        }));
    } else if ctx.opword == 0x4E71 {
        trace!("decode NOP");
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::NOP,
        }));
    } else if ctx.opword == 0x4E72 {
        let imm = ctx.read_ext_word()?;
        trace!("decode STOP sr={}", format_sr(imm));
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::STOP { imm },
        }));
    } else if ctx.opword == 0x4E73 {
        trace!("decode RTE");
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::RTE,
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
        Opcode::TRAP { vector } => {
            cpu.cycles += 34;
            debug!("exec TRAP #{} return_pc=0x{:08X}", vector, cpu.pc);
            return cpu.raise_trap(_bus, vector, cpu.pc.wrapping_sub(2), cpu.pc);
        }
        Opcode::RESET => {
            info!("Got RESET");
            if !cpu.s() {
                return cpu.raise_exception(
                    _bus,
                    Exception::PrivilegeViolation,
                    cpu.pc.wrapping_sub(2),
                );
            }

            // RESET is privileged and resets external devices on real hardware.
            // Keep CPU core state intact, but let the active machine restore
            // reset-time device wiring such as the Amiga ROM overlay.
            _bus.reset_devices()?;
            cpu.cycles += 132;
            debug!("exec RESET (devices reset)");
        }
        Opcode::RTE => {
            if !cpu.s() {
                return cpu.raise_exception(
                    _bus,
                    Exception::PrivilegeViolation,
                    cpu.pc.wrapping_sub(2),
                );
            }

            let old_sp = cpu.a[7];
            let new_sr = _bus.read_word(cpu.a[7])?;
            let new_pc = _bus.read_long(cpu.a[7].wrapping_add(2))?;
            cpu.a[7] = cpu.a[7].wrapping_add(6);
            cpu.set_sr_word(new_sr);
            cpu.pc = new_pc;
            cpu.cycles += 20;

            debug!(
                "exec RTE: SP 0x{:08X} -> 0x{:08X} SR -> {} PC -> 0x{:08X}",
                old_sp,
                cpu.a[7],
                format_sr(cpu.sr),
                cpu.pc
            );
        }
        Opcode::NOP => {
            cpu.cycles += 4;
            debug!("exec NOP pc stays at 0x{:08X}", cpu.pc);
        }
        Opcode::STOP { imm } => {
            if !cpu.s() {
                return cpu.raise_exception(
                    _bus,
                    Exception::PrivilegeViolation,
                    cpu.pc.wrapping_sub(2),
                );
            }

            let old_sr = cpu.sr;
            cpu.set_sr_word(imm);
            cpu.stopped = true;
            cpu.cycles += 4;
            debug!(
                "exec STOP sr {} -> {}",
                format_sr(old_sr),
                format_sr(cpu.sr)
            );
            return Ok(StepResult::Continue);
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
