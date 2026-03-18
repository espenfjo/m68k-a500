use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::{EaMode, EaModeExtended, EaSize, EffectiveAddress, ea_r_cycles, ea_w_cycles},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_sr, format_value},
};

fn is_valid_move_from_sr_ea(ea: EffectiveAddress) -> bool {
    match ea.mode {
        EaMode::DataRegisterDirect
        | EaMode::AddressRegisterIndirect
        | EaMode::AddressRegisterIndirectPostInc
        | EaMode::AddressRegisterIndirectPreDec
        | EaMode::AddressIndirectDisplacement
        | EaMode::AddressIndirectIndex => true,
        EaMode::AddressRegisterDirect => false,
        EaMode::Extended => matches!(
            ea.extended_mode,
            Some(EaModeExtended::AbsoluteShort) | Some(EaModeExtended::AbsoluteLong)
        ),
    }
}

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    if ctx.opword & 0xFFC0 == 0x40C0 {
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;
        if !is_valid_move_from_sr_ea(ea) {
            return Err(CpuError::IllegalInstruction(ctx.opword));
        }

        trace!("decode MOVE.W SR -> {}", ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MOVEFROMSR { ea },
        }));
    }

    if ctx.opword & 0xFFC0 == 0x46C0 {
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;
        trace!("decode MOVE.W {} -> SR", ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MOVETOSR { ea },
        }));
    }

    if ctx.opword & 0xFFF8 == 0x4E60 {
        let reg = bits(ctx.opword, 2, 0) as u8;
        trace!("decode MOVE A{} -> USP", reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MOVEUSP {
                reg,
                an_to_usp: true,
            },
        }));
    } else if ctx.opword & 0xFFF8 == 0x4E68 {
        let reg = bits(ctx.opword, 2, 0) as u8;
        trace!("decode MOVE USP -> A{}", reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MOVEUSP {
                reg,
                an_to_usp: false,
            },
        }));
    } else if ctx.opword & 0xFFF8 == 0x4E50 {
        let reg = bits(ctx.opword, 2, 0) as u8;
        let word = ctx.read_ext_word()? as i16 as i32;
        trace!("decode LINK A{} #{word}", reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::LINK { reg, word },
        }));
    } else if ctx.opword & 0xFFF8 == 0x4E58 {
        let reg = bits(ctx.opword, 2, 0) as u8;
        trace!("decode UNLK A{}", reg);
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
        Opcode::MOVEFROMSR { ea } => {
            let value = cpu.sr;

            ea.pre_adjust(cpu, EaSize::Word);
            ea.write(cpu, bus, EaSize::Word, value as u32)?;
            ea.post_adjust(cpu, EaSize::Word);

            cpu.cycles += match ea.mode {
                EaMode::DataRegisterDirect => 6,
                _ => 8 + ea_w_cycles(&ea, EaSize::Word),
            };

            debug!("exec MOVE.W SR -> {}: {}", ea, format_sr(value));
        }
        Opcode::MOVETOSR { ea } => {
            if !cpu.s() {
                return Err(CpuError::InstructionParseError(
                    "MOVE to SR requires supervisor mode".into(),
                ));
            }

            ea.pre_adjust(cpu, EaSize::Word);
            let old_sr = cpu.sr;
            let value = ea.read(EaSize::Word, cpu, bus)? as u16;
            cpu.set_sr_word(value);
            cpu.cycles += 12 + ea_r_cycles(&ea, EaSize::Word);
            ea.post_adjust(cpu, EaSize::Word);

            debug!(
                "exec MOVE.W {} -> SR: {} -> {}",
                ea,
                format_sr(old_sr),
                format_sr(cpu.sr)
            );
        }
        Opcode::MOVEUSP { reg, an_to_usp } => {
            if !cpu.s() {
                return Err(CpuError::InstructionParseError(
                    "MOVE USP requires supervisor mode".into(),
                ));
            }

            cpu.cycles += 4;
            if an_to_usp {
                let old_usp = cpu.usp;
                cpu.usp = cpu.a[reg as usize];
                debug!(
                    "exec MOVE A{} -> USP: {} -> {}",
                    reg,
                    format_value(EaSize::Long, old_usp),
                    format_value(EaSize::Long, cpu.usp)
                );
            } else {
                let old = cpu.a[reg as usize];
                cpu.a[reg as usize] = cpu.usp;
                debug!(
                    "exec MOVE USP -> A{}: {} -> {}",
                    reg,
                    format_value(EaSize::Long, old),
                    format_value(EaSize::Long, cpu.a[reg as usize])
                );
            }
        }
        Opcode::LINK { reg, word } => {
            let old_sp = cpu.a[7];
            let old_frame = cpu.a[reg as usize];
            cpu.a[7] = cpu.a[7].wrapping_sub(4);
            bus.write_long(cpu.a[7], cpu.a[reg as usize])?;
            cpu.a[reg as usize] = cpu.a[7];
            cpu.a[7] = cpu.a[7].wrapping_add((word as i16 as i32) as u32);

            cpu.cycles += 16;
            debug!(
                "exec LINK A{} #{word}: SP {} -> {}, A{} {} -> {}",
                reg,
                format_value(EaSize::Long, old_sp),
                format_value(EaSize::Long, cpu.a[7]),
                reg,
                format_value(EaSize::Long, old_frame),
                format_value(EaSize::Long, cpu.a[reg as usize])
            );
        }
        Opcode::UNLK { reg } => {
            let old_sp = cpu.a[7];
            let old_frame = cpu.a[reg as usize];
            cpu.a[7] = cpu.a[reg as usize];
            cpu.a[reg as usize] = bus.read_long(cpu.a[7])?;
            cpu.a[7] = cpu.a[7].wrapping_add(4);

            cpu.cycles += 12;
            debug!(
                "exec UNLK A{}: SP {} -> {}, A{} {} -> {}",
                reg,
                format_value(EaSize::Long, old_sp),
                format_value(EaSize::Long, cpu.a[7]),
                reg,
                format_value(EaSize::Long, old_frame),
                format_value(EaSize::Long, cpu.a[reg as usize])
            );
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
