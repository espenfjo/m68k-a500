use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    cpu::n_flag,
    helpers::{EaMode, EaSize, EffectiveAddress, ea_r_cycles},
    instructions::{
        BitTestSource, Instruction, Opcode, bits, decode::DecodeCtx, format_ccr, format_value,
    },
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // TST
    if ctx.opword & 0xFF00 == 0x4A00 {
        let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
        let ea = EffectiveAddress::decode(
            bits(ctx.opword, 5, 3) as u8,
            bits(ctx.opword, 2, 0) as u8,
            ctx.opword,
        )?;
        trace!("decode TST{} {}", size.suffix(), ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::TST { size, ea },
        }));
    }
    // BSET dynamic: BSET Dn,<ea>
    if ctx.opword & 0xF1C0 == 0x01C0 {
        let source_reg = bits(ctx.opword, 11, 9) as u8;
        let ea = EffectiveAddress::decode(
            bits(ctx.opword, 5, 3) as u8,
            bits(ctx.opword, 2, 0) as u8,
            ctx.opword,
        )?;
        trace!("decode BSET D{} with {}", source_reg, ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BSET {
                source: BitTestSource::Register(source_reg),
                ea,
            },
        }));
    }
    // BCHG dynamic: BCHG Dn,<ea>
    if ctx.opword & 0xF1C0 == 0x0140 {
        let source_reg = bits(ctx.opword, 11, 9) as u8;
        let ea = EffectiveAddress::decode(
            bits(ctx.opword, 5, 3) as u8,
            bits(ctx.opword, 2, 0) as u8,
            ctx.opword,
        )?;
        trace!("decode BCHG D{} with {}", source_reg, ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BCHG {
                source: BitTestSource::Register(source_reg),
                ea,
            },
        }));
    }
    // BCLR dynamic: BCLR Dn,<ea>
    if ctx.opword & 0xF1C0 == 0x0180 {
        let source_reg = bits(ctx.opword, 11, 9) as u8;
        let ea = EffectiveAddress::decode(
            bits(ctx.opword, 5, 3) as u8,
            bits(ctx.opword, 2, 0) as u8,
            ctx.opword,
        )?;
        trace!("decode BCLR D{} with {}", source_reg, ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BCLR {
                source: BitTestSource::Register(source_reg),
                ea,
            },
        }));
    }
    // BTST dynamic: BTST Dn,<ea>
    if ctx.opword & 0xF1C0 == 0x0100 {
        let source_reg = bits(ctx.opword, 11, 9) as u8;
        let ea = EffectiveAddress::decode(
            bits(ctx.opword, 5, 3) as u8,
            bits(ctx.opword, 2, 0) as u8,
            ctx.opword,
        )?;
        trace!("decode BTST D{} with {}", source_reg, ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BTST {
                source: BitTestSource::Register(source_reg),
                ea,
            },
        }));
    }

    // BSET static immediate: BSET #imm,<ea>
    if ctx.opword & 0xFFC0 == 0x08C0 {
        let ea = EffectiveAddress::decode(
            bits(ctx.opword, 5, 3) as u8,
            bits(ctx.opword, 2, 0) as u8,
            ctx.opword,
        )?;
        let bit_num = (ctx.read_ext_word()? & 0x00FF) as u8;
        trace!("decode BSET #{} with {}", bit_num, ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BSET {
                source: BitTestSource::Immediate(bit_num),
                ea,
            },
        }));
    }

    // BCLR static immediate: BCLR #imm,<ea>
    if ctx.opword & 0xFFC0 == 0x0880 {
        let ea = EffectiveAddress::decode(
            bits(ctx.opword, 5, 3) as u8,
            bits(ctx.opword, 2, 0) as u8,
            ctx.opword,
        )?;
        let bit_num = (ctx.read_ext_word()? & 0x00FF) as u8;
        trace!("decode BCLR #{} with {}", bit_num, ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BCLR {
                source: BitTestSource::Immediate(bit_num),
                ea,
            },
        }));
    }

    // BCHG static immediate: BCHG #imm,<ea>
    if ctx.opword & 0xFFC0 == 0x0840 {
        let ea = EffectiveAddress::decode(
            bits(ctx.opword, 5, 3) as u8,
            bits(ctx.opword, 2, 0) as u8,
            ctx.opword,
        )?;
        let bit_num = (ctx.read_ext_word()? & 0x00FF) as u8;
        trace!("decode BCHG #{} with {}", bit_num, ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BCHG {
                source: BitTestSource::Immediate(bit_num),
                ea,
            },
        }));
    }

    // BTST static immediate: BTST #imm,<ea>
    if ctx.opword & 0xFFC0 == 0x0800 {
        let ea = EffectiveAddress::decode(
            bits(ctx.opword, 5, 3) as u8,
            bits(ctx.opword, 2, 0) as u8,
            ctx.opword,
        )?;
        let bit_num = (ctx.read_ext_word()? & 0x00FF) as u8;
        trace!("decode BTST #{} with {}", bit_num, ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BTST {
                source: BitTestSource::Immediate(bit_num),
                ea,
            },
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
            ea.pre_adjust(cpu, size);
            let result = ea.read(size, cpu, bus)?;
            cpu.set_z(result & size.mask() == 0);
            cpu.set_n(n_flag(size, result));
            cpu.set_c(false);
            cpu.set_v(false);
            // TST Dn/An: 4; memory: 4 + ea_r_cycles
            cpu.cycles += 4 + ea_r_cycles(&ea, size);
            ea.post_adjust(cpu, size);
            debug!(
                "exec TST{} {} value={} ccr={}",
                size.suffix(),
                ea,
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::BTST { source, ea } => {
            let size = if ea.mode == EaMode::DataRegisterDirect {
                EaSize::Long
            } else {
                EaSize::Byte
            };
            ea.pre_adjust(cpu, size);
            let value = ea.read(size, cpu, bus)?;
            ea.post_adjust(cpu, size);

            let raw_bit = match source {
                BitTestSource::Immediate(bit) => bit as u32,
                BitTestSource::Register(reg) => cpu.d[reg as usize],
            };
            let bit_index = if ea.mode == EaMode::DataRegisterDirect {
                raw_bit & 31
            } else {
                raw_bit & 7
            };
            let bit_set = ((value >> bit_index) & 1) != 0;
            cpu.set_z(!bit_set);
            cpu.cycles += match (ea.mode == EaMode::DataRegisterDirect, &source) {
                (true, BitTestSource::Register(_)) => 6,   // BTST Dn,Dn
                (true, BitTestSource::Immediate(_)) => 10, // BTST #n,Dn
                (false, BitTestSource::Register(_)) => 4 + ea_r_cycles(&ea, EaSize::Byte),
                (false, BitTestSource::Immediate(_)) => 8 + ea_r_cycles(&ea, EaSize::Byte),
            };
            debug!(
                "exec BTST bit={} with {} value={} tested_bit={} ccr={}",
                bit_index,
                ea,
                format_value(size, value),
                if bit_set { 1 } else { 0 },
                format_ccr(cpu.sr)
            );
        }
        Opcode::BCHG { source, ea } => {
            let size = if ea.mode == EaMode::DataRegisterDirect {
                EaSize::Long
            } else {
                EaSize::Byte
            };
            ea.pre_adjust(cpu, size);

            let latched_addr = if matches!(
                ea.mode,
                EaMode::AddressIndirectDisplacement
                    | EaMode::AddressIndirectIndex
                    | EaMode::Extended
            ) {
                Some(ea.resolve_addr(cpu, bus)?)
            } else {
                None
            };

            let raw_bit = match source {
                BitTestSource::Immediate(bit) => bit as u32,
                BitTestSource::Register(reg) => cpu.d[reg as usize],
            };
            let bit_index = if ea.mode == EaMode::DataRegisterDirect {
                raw_bit & 31
            } else {
                raw_bit & 7
            };

            let (before, after) = match size {
                EaSize::Byte => {
                    let before = if let Some(addr) = latched_addr {
                        bus.read_byte(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xFF) as u8
                    };
                    let after = before ^ (1u8 << bit_index);
                    if let Some(addr) = latched_addr {
                        bus.write_byte(addr, after)?;
                    } else {
                        ea.write(cpu, bus, size, after as u32)?;
                    }
                    (before as u32, after as u32)
                }
                EaSize::Long => {
                    let before = if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    };
                    let after = before ^ (1u32 << bit_index);
                    if let Some(addr) = latched_addr {
                        bus.write_long(addr, after)?;
                    } else {
                        ea.write(cpu, bus, size, after)?;
                    }
                    (before, after)
                }
                EaSize::Word => unreachable!(),
            };

            ea.post_adjust(cpu, size);

            let bit_was_set = ((before >> bit_index) & 1) != 0;
            cpu.set_z(!bit_was_set);
            cpu.cycles += match (ea.mode == EaMode::DataRegisterDirect, &source) {
                (true, BitTestSource::Register(_)) => 8,
                (true, BitTestSource::Immediate(_)) => 12,
                (false, BitTestSource::Register(_)) => 8 + ea_r_cycles(&ea, EaSize::Byte),
                (false, BitTestSource::Immediate(_)) => 12 + ea_r_cycles(&ea, EaSize::Byte),
            };
            debug!(
                "exec BCHG bit={} with {}: {} -> {} tested_bit={} ccr={}",
                bit_index,
                ea,
                format_value(size, before),
                format_value(size, after),
                if bit_was_set { 1 } else { 0 },
                format_ccr(cpu.sr)
            );
        }
        Opcode::BCLR { source, ea } => {
            let size = if ea.mode == EaMode::DataRegisterDirect {
                EaSize::Long
            } else {
                EaSize::Byte
            };
            ea.pre_adjust(cpu, size);

            let latched_addr = if matches!(
                ea.mode,
                EaMode::AddressIndirectDisplacement
                    | EaMode::AddressIndirectIndex
                    | EaMode::Extended
            ) {
                Some(ea.resolve_addr(cpu, bus)?)
            } else {
                None
            };

            let raw_bit = match source {
                BitTestSource::Immediate(bit) => bit as u32,
                BitTestSource::Register(reg) => cpu.d[reg as usize],
            };
            let bit_index = if ea.mode == EaMode::DataRegisterDirect {
                raw_bit & 31
            } else {
                raw_bit & 7
            };

            let (before, after) = match size {
                EaSize::Byte => {
                    let before = if let Some(addr) = latched_addr {
                        bus.read_byte(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xFF) as u8
                    };
                    let after = before & !(1u8 << bit_index);
                    if let Some(addr) = latched_addr {
                        bus.write_byte(addr, after)?;
                    } else {
                        ea.write(cpu, bus, size, after as u32)?;
                    }
                    (before as u32, after as u32)
                }
                EaSize::Long => {
                    let before = if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    };
                    let after = before & !(1u32 << bit_index);
                    if let Some(addr) = latched_addr {
                        bus.write_long(addr, after)?;
                    } else {
                        ea.write(cpu, bus, size, after)?;
                    }
                    (before, after)
                }
                EaSize::Word => unreachable!(),
            };

            ea.post_adjust(cpu, size);

            let bit_was_set = ((before >> bit_index) & 1) != 0;
            cpu.set_z(!bit_was_set);
            cpu.cycles += match (ea.mode == EaMode::DataRegisterDirect, &source) {
                (true, BitTestSource::Register(_)) => 8,
                (true, BitTestSource::Immediate(_)) => 12,
                (false, BitTestSource::Register(_)) => 8 + ea_r_cycles(&ea, EaSize::Byte),
                (false, BitTestSource::Immediate(_)) => 12 + ea_r_cycles(&ea, EaSize::Byte),
            };
            debug!(
                "exec BCLR bit={} with {}: {} -> {} tested_bit={} ccr={}",
                bit_index,
                ea,
                format_value(size, before),
                format_value(size, after),
                if bit_was_set { 1 } else { 0 },
                format_ccr(cpu.sr)
            );
        }
        Opcode::BSET { source, ea } => {
            let size = if ea.mode == EaMode::DataRegisterDirect {
                EaSize::Long
            } else {
                EaSize::Byte
            };
            ea.pre_adjust(cpu, size);

            let latched_addr = if matches!(
                ea.mode,
                EaMode::AddressIndirectDisplacement
                    | EaMode::AddressIndirectIndex
                    | EaMode::Extended
            ) {
                Some(ea.resolve_addr(cpu, bus)?)
            } else {
                None
            };

            let raw_bit = match source {
                BitTestSource::Immediate(bit) => bit as u32,
                BitTestSource::Register(reg) => cpu.d[reg as usize],
            };
            let bit_index = if ea.mode == EaMode::DataRegisterDirect {
                raw_bit & 31
            } else {
                raw_bit & 7
            };

            let (before, after) = match size {
                EaSize::Byte => {
                    let before = if let Some(addr) = latched_addr {
                        bus.read_byte(addr)?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xFF) as u8
                    };
                    let after = before | (1u8 << bit_index);
                    if let Some(addr) = latched_addr {
                        bus.write_byte(addr, after)?;
                    } else {
                        ea.write(cpu, bus, size, after as u32)?;
                    }
                    (before as u32, after as u32)
                }
                EaSize::Long => {
                    let before = if let Some(addr) = latched_addr {
                        bus.read_long(addr)?
                    } else {
                        ea.read(size, cpu, bus)?
                    };
                    let after = before | (1u32 << bit_index);
                    if let Some(addr) = latched_addr {
                        bus.write_long(addr, after)?;
                    } else {
                        ea.write(cpu, bus, size, after)?;
                    }
                    (before, after)
                }
                EaSize::Word => unreachable!(),
            };

            ea.post_adjust(cpu, size);

            let bit_was_set = ((before >> bit_index) & 1) != 0;
            cpu.set_z(!bit_was_set);
            cpu.cycles += match (ea.mode == EaMode::DataRegisterDirect, &source) {
                (true, BitTestSource::Register(_)) => 8,
                (true, BitTestSource::Immediate(_)) => 12,
                (false, BitTestSource::Register(_)) => 8 + ea_r_cycles(&ea, EaSize::Byte),
                (false, BitTestSource::Immediate(_)) => 12 + ea_r_cycles(&ea, EaSize::Byte),
            };
            debug!(
                "exec BSET bit={} with {}: {} -> {} tested_bit={} ccr={}",
                bit_index,
                ea,
                format_value(size, before),
                format_value(size, after),
                if bit_was_set { 1 } else { 0 },
                format_ccr(cpu.sr)
            );
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
