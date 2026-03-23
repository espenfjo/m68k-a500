use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::{EaMode, EaModeExtended, EaSize, EffectiveAddress},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_value},
};

fn is_valid_mem_to_regs_ea(ea: EffectiveAddress) -> bool {
    match ea.mode {
        EaMode::AddressRegisterIndirect
        | EaMode::AddressRegisterIndirectPostInc
        | EaMode::AddressIndirectDisplacement
        | EaMode::AddressIndirectIndex => true,
        EaMode::Extended => matches!(
            ea.extended_mode,
            Some(EaModeExtended::AbsoluteShort)
                | Some(EaModeExtended::AbsoluteLong)
                | Some(EaModeExtended::PcDisplacement)
                | Some(EaModeExtended::PcIndex)
        ),
        _ => false,
    }
}

fn is_valid_regs_to_mem_ea(ea: EffectiveAddress) -> bool {
    match ea.mode {
        EaMode::AddressRegisterIndirect
        | EaMode::AddressRegisterIndirectPreDec
        | EaMode::AddressIndirectDisplacement
        | EaMode::AddressIndirectIndex => true,
        EaMode::Extended => matches!(
            ea.extended_mode,
            Some(EaModeExtended::AbsoluteShort) | Some(EaModeExtended::AbsoluteLong)
        ),
        _ => false,
    }
}

fn register_name(idx: u8) -> String {
    if idx < 8 {
        format!("D{}", idx)
    } else {
        format!("A{}", idx - 8)
    }
}

fn selected_registers(mask: u16) -> impl Iterator<Item = u8> {
    (0..16u8).filter(move |idx| (mask & (1u16 << idx)) != 0)
}

fn selected_registers_predecrement(mask: u16) -> impl Iterator<Item = u8> {
    // MOVEM register masks are encoded in reverse register order for the
    // predecrement register-to-memory form. Bit 15 maps to D0 and bit 0 maps
    // to A7, so decode that form explicitly instead of normalizing and
    // reversing later.
    (0..16u8).filter(move |idx| (mask & (1u16 << (15 - idx))) != 0)
}

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // MOVEM <register list>, <ea>
    if ctx.opword & 0xFF80 == 0x4880 {
        let size = if bits(ctx.opword, 6, 6) == 0 {
            EaSize::Word
        } else {
            EaSize::Long
        };
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;

        if !is_valid_regs_to_mem_ea(ea) {
            return Err(CpuError::IllegalInstruction(ctx.opword));
        }

        let reg_mask = ctx.read_ext_word()?;
        trace!(
            "decode MOVEM{} mask=0x{:04X} -> {}",
            size.suffix(),
            reg_mask,
            ea
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MOVEM {
                size,
                ea,
                reg_mask,
                mem_to_regs: false,
            },
        }));
    }

    // MOVEM <ea>, <register list>
    if ctx.opword & 0xFF80 == 0x4C80 {
        let size = if bits(ctx.opword, 6, 6) == 0 {
            EaSize::Word
        } else {
            EaSize::Long
        };
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;

        if !is_valid_mem_to_regs_ea(ea) {
            return Err(CpuError::IllegalInstruction(ctx.opword));
        }

        let reg_mask = ctx.read_ext_word()?;
        trace!(
            "decode MOVEM{} {} -> mask=0x{:04X}",
            size.suffix(),
            ea,
            reg_mask
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::MOVEM {
                size,
                ea,
                reg_mask,
                mem_to_regs: true,
            },
        }));
    }

    Ok(None)
}

pub fn execute<B: Bus>(
    cpu: &mut crate::cpu::Cpu68000,
    bus: &mut B,
    instruction: Instruction,
) -> Result<StepResult, CpuError> {
    match instruction.opcode {
        Opcode::MOVEM {
            size,
            ea,
            reg_mask,
            mem_to_regs,
        } => {
            let stride = match size {
                EaSize::Word => 2u32,
                EaSize::Long => 4u32,
                EaSize::Byte => unreachable!(),
            };
            let register_count = reg_mask.count_ones();
            if mem_to_regs {
                let start_addr = ea.resolve_addr(cpu, bus)?;
                let final_addr = start_addr.wrapping_add(stride.wrapping_mul(register_count));
                let mut addr = start_addr;
                let mut changes = Vec::new();

                for reg_idx in selected_registers(reg_mask) {
                    let raw = match size {
                        EaSize::Word => bus.read_word(addr)? as u32,
                        EaSize::Long => bus.read_long(addr)?,
                        EaSize::Byte => unreachable!(),
                    };
                    let value = match size {
                        EaSize::Word => (raw as u16 as i16 as i32) as u32,
                        EaSize::Long => raw,
                        EaSize::Byte => unreachable!(),
                    };

                    let name = register_name(reg_idx);
                    trace!(
                        "MOVEM{} read {} @0x{:08X} -> {}",
                        size.suffix(),
                        name,
                        addr,
                        format_value(EaSize::Long, value)
                    );

                    if ea.mode == EaMode::AddressRegisterIndirectPostInc && reg_idx == (8 + ea.reg)
                    {
                        changes.push(format!(
                            "{}={}",
                            name,
                            format_value(EaSize::Long, final_addr)
                        ));
                    } else if reg_idx < 8 {
                        cpu.d[reg_idx as usize] = value;
                        changes.push(format!("{}={}", name, format_value(EaSize::Long, value)));
                    } else {
                        cpu.a[(reg_idx - 8) as usize] = value;
                        changes.push(format!("{}={}", name, format_value(EaSize::Long, value)));
                    }

                    addr = addr.wrapping_add(stride);
                }

                if ea.mode == EaMode::AddressRegisterIndirectPostInc {
                    cpu.a[ea.reg as usize] = final_addr;
                }

                debug!(
                    "exec MOVEM{} {} -> regs start=0x{:08X} end=0x{:08X} [{}]",
                    size.suffix(),
                    ea,
                    start_addr,
                    final_addr,
                    changes.join(", ")
                );
            } else {
                let d_snapshot = cpu.d;
                let a_snapshot = cpu.a;
                let regs: Vec<u8> = if ea.mode == EaMode::AddressRegisterIndirectPreDec {
                    selected_registers_predecrement(reg_mask).collect()
                } else {
                    selected_registers(reg_mask).collect()
                };

                let start_addr = if ea.mode == EaMode::AddressRegisterIndirectPreDec {
                    let start =
                        cpu.a[ea.reg as usize].wrapping_sub(stride.wrapping_mul(register_count));
                    cpu.a[ea.reg as usize] = start;
                    start
                } else {
                    ea.resolve_addr(cpu, bus)?
                };
                let final_addr = start_addr.wrapping_add(stride.wrapping_mul(register_count));
                let mut addr = start_addr;
                let mut changes = Vec::new();

                for reg_idx in regs {
                    let value = if reg_idx < 8 {
                        d_snapshot[reg_idx as usize]
                    } else {
                        a_snapshot[(reg_idx - 8) as usize]
                    };
                    let write_value = match size {
                        EaSize::Word => value as u16 as u32,
                        EaSize::Long => value,
                        EaSize::Byte => unreachable!(),
                    };
                    let name = register_name(reg_idx);

                    trace!(
                        "MOVEM{} write {} @0x{:08X} <- {}",
                        size.suffix(),
                        name,
                        addr,
                        format_value(size, write_value)
                    );

                    match size {
                        EaSize::Word => bus.write_word(addr, write_value as u16)?,
                        EaSize::Long => bus.write_long(addr, write_value)?,
                        EaSize::Byte => unreachable!(),
                    }

                    changes.push(format!("{}={}", name, format_value(EaSize::Long, value)));
                    addr = addr.wrapping_add(stride);
                }

                debug!(
                    "exec MOVEM{} regs -> {} start=0x{:08X} end=0x{:08X} [{}]",
                    size.suffix(),
                    ea,
                    start_addr,
                    final_addr,
                    changes.join(", ")
                );
            }
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
