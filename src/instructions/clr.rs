use tracing::{debug, trace};

use crate::{
    CpuError, StepResult, alu,
    bus::Bus,
    cpu::n_flag,
    helpers::{EaMode, EaSize, EffectiveAddress, ea_r_cycles},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_ccr, format_value},
};

fn valid_unary_ea(ea: &EffectiveAddress) -> bool {
    !(matches!(ea.mode, EaMode::AddressRegisterDirect | EaMode::Extended)
        && (!matches!(ea.mode, EaMode::Extended)
            || matches!(
                ea.extended_mode,
                Some(
                    crate::helpers::EaModeExtended::PcDisplacement
                        | crate::helpers::EaModeExtended::PcIndex
                        | crate::helpers::EaModeExtended::Immediate
                )
            )))
}

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // NEG
    if ctx.opword & 0xFF00 == 0x4400 {
        let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;

        if !valid_unary_ea(&ea) {
            return Err(CpuError::IllegalInstruction(ctx.opword));
        }

        trace!("decode NEG{} {}", size.suffix(), ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::NEG { ea, size },
        }));
    }

    // CLR
    if ctx.opword & 0xFF00 == 0x4200 {
        let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;

        trace!("decode CLR {}", ea,);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::CLR { ea, size },
        }));
    }

    // NOT
    if ctx.opword & 0xFF00 == 0x4600 {
        let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;

        if !valid_unary_ea(&ea) {
            return Err(CpuError::IllegalInstruction(ctx.opword));
        }

        trace!("decode NOT{} {}", size.suffix(), ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::NOT { ea, size },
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
        Opcode::CLR { ea, size } => {
            ea.pre_adjust(cpu, size);
            ea.write(cpu, bus, size, 0)?;
            ea.post_adjust(cpu, size);
            cpu.set_c(false);
            cpu.set_v(false);
            cpu.set_z(true);
            cpu.set_n(false);

            debug!("exec CLR ea={}", ea,);
            cpu.cycles += match ea.mode {
                EaMode::DataRegisterDirect => {
                    if matches!(size, EaSize::Long) {
                        6
                    } else {
                        4
                    }
                }
                _ => {
                    if matches!(size, EaSize::Long) {
                        12 + ea_r_cycles(&ea, EaSize::Long)
                    } else {
                        8 + ea_r_cycles(&ea, size)
                    }
                }
            };
        }
        Opcode::NEG { ea, size } => {
            ea.pre_adjust(cpu, size);
            let before = ea.read(size, cpu, bus)?;
            let result = match size {
                EaSize::Byte => {
                    let r = alu::sub_8(0, before as u8);
                    cpu.set_c(r.c);
                    cpu.set_v(r.v);
                    cpu.set_z(r.z);
                    cpu.set_n(r.n);
                    cpu.set_x(r.x);
                    r.result as u32
                }
                EaSize::Word => {
                    let r = alu::sub_16(0, before as u16);
                    cpu.set_c(r.c);
                    cpu.set_v(r.v);
                    cpu.set_z(r.z);
                    cpu.set_n(r.n);
                    cpu.set_x(r.x);
                    r.result as u32
                }
                EaSize::Long => {
                    let r = alu::sub_32(0, before);
                    cpu.set_c(r.c);
                    cpu.set_v(r.v);
                    cpu.set_z(r.z);
                    cpu.set_n(r.n);
                    cpu.set_x(r.x);
                    r.result
                }
            };
            ea.write(cpu, bus, size, result)?;
            ea.post_adjust(cpu, size);

            cpu.cycles += match ea.mode {
                EaMode::DataRegisterDirect => {
                    if matches!(size, EaSize::Long) {
                        6
                    } else {
                        4
                    }
                }
                _ => {
                    if matches!(size, EaSize::Long) {
                        8 + ea_r_cycles(&ea, EaSize::Long)
                    } else {
                        8 + ea_r_cycles(&ea, size)
                    }
                }
            };

            debug!(
                "exec NEG{} {}: {} -> {} ccr={}",
                size.suffix(),
                ea,
                format_value(size, before),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::NOT { ea, size } => {
            ea.pre_adjust(cpu, size);
            let before = ea.read(size, cpu, bus)?;
            let result = (!before) & size.mask();
            ea.write(cpu, bus, size, result)?;
            ea.post_adjust(cpu, size);

            cpu.set_c(false);
            cpu.set_v(false);
            cpu.set_z(result == 0);
            cpu.set_n(n_flag(size, result));
            // NOT Dn: 4 (B/W), 6 (L); memory: same base + ea_r + 4 for write
            cpu.cycles += match ea.mode {
                EaMode::DataRegisterDirect => {
                    if matches!(size, EaSize::Long) {
                        6
                    } else {
                        4
                    }
                }
                _ => {
                    if matches!(size, EaSize::Long) {
                        8 + ea_r_cycles(&ea, EaSize::Long)
                    } else {
                        8 + ea_r_cycles(&ea, size)
                    }
                }
            };

            debug!(
                "exec NOT{} {}: {} -> {} ccr={}",
                size.suffix(),
                ea,
                format_value(size, before),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
