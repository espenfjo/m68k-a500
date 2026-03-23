use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::{EaMode, EaModeExtended, EaSize, EffectiveAddress},
    instructions::{
        Instruction, Opcode, ShiftCountSource, bits, decode::DecodeCtx, format_ccr, format_value,
    },
};

fn valid_memory_shift_ea(ea: &EffectiveAddress) -> bool {
    match ea.mode {
        EaMode::AddressRegisterIndirect
        | EaMode::AddressRegisterIndirectPostInc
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

fn shift_count_value(cpu: &crate::cpu::Cpu68000, count: ShiftCountSource) -> u8 {
    match count {
        ShiftCountSource::Immediate(value) => value,
        ShiftCountSource::Register(reg) => (cpu.d[reg as usize] & 0x3f) as u8,
    }
}

fn shift_count_desc(count: ShiftCountSource) -> String {
    match count {
        ShiftCountSource::Immediate(value) => format!("#{value}"),
        ShiftCountSource::Register(reg) => format!("D{reg}"),
    }
}

fn roxl_once(value: u32, size: EaSize, x_in: bool) -> (u32, bool) {
    let msb_mask = match size {
        EaSize::Byte => 0x80,
        EaSize::Word => 0x8000,
        EaSize::Long => 0x8000_0000,
    };
    let carry = (value & msb_mask) != 0;
    let shifted = ((value << 1) | u32::from(x_in)) & size.mask();
    (shifted, carry)
}

fn roxr_once(value: u32, size: EaSize, x_in: bool) -> (u32, bool) {
    let carry = (value & 0x01) != 0;
    let x_mask = if x_in {
        match size {
            EaSize::Byte => 0x80,
            EaSize::Word => 0x8000,
            EaSize::Long => 0x8000_0000,
        }
    } else {
        0
    };
    let shifted = ((value >> 1) | x_mask) & size.mask();
    (shifted, carry)
}

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // Memory shift/rotate group. Support AS/LS word shifts on memory.
    if ctx.opword & 0xF0C0 == 0xE0C0 && bits(ctx.opword, 11, 9) <= 0b011 {
        let ea = EffectiveAddress::decode(
            bits(ctx.opword, 5, 3) as u8,
            bits(ctx.opword, 2, 0) as u8,
            ctx.opword,
        )?;
        if !valid_memory_shift_ea(&ea) {
            return Ok(None);
        }

        let opcode = match bits(ctx.opword, 11, 8) {
            0b0000 => {
                trace!("decode ASR.W {}", ea);
                Opcode::ASRM { ea }
            }
            0b0001 => {
                trace!("decode ASL.W {}", ea);
                Opcode::ASL { ea }
            }
            0b0010 => {
                trace!("decode LSR.W {}", ea);
                Opcode::LSRM { ea }
            }
            0b0011 => {
                trace!("decode LSL.W {}", ea);
                Opcode::LSL { ea }
            }
            _ => return Ok(None),
        };

        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode,
        }));
    }

    // Register shift/rotate group. Support immediate/register-count shifts and
    // rotates on data registers.
    if ctx.opword & 0xF000 == 0xE000 {
        let direction_left = bits(ctx.opword, 8, 8) != 0;
        let count_from_reg = bits(ctx.opword, 5, 5) != 0;
        let count_bits = bits(ctx.opword, 11, 9) as u8;
        let count = if count_from_reg {
            ShiftCountSource::Register(count_bits)
        } else {
            let value = if count_bits == 0 { 8 } else { count_bits };
            ShiftCountSource::Immediate(value)
        };
        let count_desc = match count {
            ShiftCountSource::Immediate(value) => format!("#{value}"),
            ShiftCountSource::Register(src_reg) => format!("D{src_reg}"),
        };
        let size = EaSize::decode(bits(ctx.opword, 7, 6) as u8, false, ctx.opword)?;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let kind = bits(ctx.opword, 4, 3);

        if kind == 0b00 && !direction_left {
            trace!("decode ASR{} {} -> D{}", size.suffix(), count_desc, reg);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::ASR { reg, size, count },
            }));
        }

        if kind == 0b00 && direction_left {
            trace!("decode ASL{} {} -> D{}", size.suffix(), count_desc, reg);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::ASLReg { reg, size, count },
            }));
        }

        if kind == 0b01 && !direction_left {
            trace!("decode LSR{} {} -> D{}", size.suffix(), count_desc, reg);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::LSR { reg, size, count },
            }));
        }

        if kind == 0b01 && direction_left {
            trace!("decode LSL{} {} -> D{}", size.suffix(), count_desc, reg);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::LSLReg { reg, size, count },
            }));
        }

        if kind == 0b10 && !direction_left {
            trace!("decode ROXR{} {} -> D{}", size.suffix(), count_desc, reg);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::ROXRReg { reg, size, count },
            }));
        }

        if kind == 0b10 && direction_left {
            trace!("decode ROXL{} {} -> D{}", size.suffix(), count_desc, reg);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::ROXLReg { reg, size, count },
            }));
        }

        if kind == 0b11 && !direction_left {
            trace!("decode ROR{} {} -> D{}", size.suffix(), count_desc, reg);
            return Ok(Some(Instruction {
                raw: ctx.opword,
                opcode: Opcode::RORReg { reg, size, count },
            }));
        }

        trace!("decode ROL{} {} -> D{}", size.suffix(), count_desc, reg);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::ROLReg { reg, size, count },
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
        Opcode::ASL { ea } => {
            let size = EaSize::Word;
            ea.pre_adjust(cpu, size);
            let addr = ea.resolve_addr(cpu, _bus)?;
            let before = _bus.read_word(addr)?;
            let after = before.wrapping_shl(1);
            let carry = (before & 0x8000) != 0;
            _bus.write_word(addr, after)?;
            ea.post_adjust(cpu, size);

            cpu.set_c(carry);
            cpu.set_x(carry);
            cpu.set_v(((before ^ after) & 0x8000) != 0);
            cpu.set_n(crate::cpu::n_flag(size, after as u32));
            cpu.set_z(after == 0);
            cpu.cycles += 8 + 4;

            debug!(
                "exec ASL.W {}: {} -> {} ccr={}",
                ea,
                format_value(size, before as u32),
                format_value(size, after as u32),
                format_ccr(cpu.sr)
            );
        }
        Opcode::ASLReg { reg, size, count } => {
            let old = cpu.d[reg as usize];
            let count_value = shift_count_value(cpu, count);
            let (result, carry, overflow) = match size {
                EaSize::Byte => {
                    let mut value = (old & 0x00FF) as u8;
                    let mut carry = false;
                    let mut overflow = false;
                    for _ in 0..count_value {
                        let sign_before = (value & 0x80) != 0;
                        carry = (value & 0x80) != 0;
                        value = value.wrapping_shl(1);
                        let sign_after = (value & 0x80) != 0;
                        overflow |= sign_before != sign_after;
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_FF00) | value as u32;
                    (cpu.d[reg as usize], carry, overflow)
                }
                EaSize::Word => {
                    let mut value = (old & 0xFFFF) as u16;
                    let mut carry = false;
                    let mut overflow = false;
                    for _ in 0..count_value {
                        let sign_before = (value & 0x8000) != 0;
                        carry = (value & 0x8000) != 0;
                        value = value.wrapping_shl(1);
                        let sign_after = (value & 0x8000) != 0;
                        overflow |= sign_before != sign_after;
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_0000) | value as u32;
                    (cpu.d[reg as usize], carry, overflow)
                }
                EaSize::Long => {
                    let mut value = old;
                    let mut carry = false;
                    let mut overflow = false;
                    for _ in 0..count_value {
                        let sign_before = (value & 0x8000_0000) != 0;
                        carry = (value & 0x8000_0000) != 0;
                        value = value.wrapping_shl(1);
                        let sign_after = (value & 0x8000_0000) != 0;
                        overflow |= sign_before != sign_after;
                    }
                    cpu.d[reg as usize] = value;
                    (value, carry, overflow)
                }
            };

            cpu.set_c(carry);
            cpu.set_x(carry);
            cpu.set_v(overflow);
            cpu.set_n(crate::cpu::n_flag(size, result));
            cpu.set_z((result & size.mask()) == 0);
            cpu.cycles += match size {
                EaSize::Long => 8 + (count_value as u64 * 2),
                _ => 6 + (count_value as u64 * 2),
            };

            debug!(
                "exec ASL{} {} -> D{}: {} -> {} ccr={}",
                size.suffix(),
                shift_count_desc(count),
                reg,
                format_value(size, old),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::ASR { reg, size, count } => {
            let old = cpu.d[reg as usize];
            let count_value = shift_count_value(cpu, count);
            let (result, carry) = match size {
                EaSize::Byte => {
                    let mut value = (old & 0x00FF) as u8;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x01) != 0;
                        value = ((value as i8) >> 1) as u8;
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_FF00) | value as u32;
                    (cpu.d[reg as usize], carry)
                }
                EaSize::Word => {
                    let mut value = (old & 0xFFFF) as u16;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x0001) != 0;
                        value = ((value as i16) >> 1) as u16;
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_0000) | value as u32;
                    (cpu.d[reg as usize], carry)
                }
                EaSize::Long => {
                    let mut value = old;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x0000_0001) != 0;
                        value = ((value as i32) >> 1) as u32;
                    }
                    cpu.d[reg as usize] = value;
                    (value, carry)
                }
            };

            cpu.set_c(carry);
            cpu.set_x(carry);
            cpu.set_v(false);
            cpu.set_n(crate::cpu::n_flag(size, result));
            cpu.set_z((result & size.mask()) == 0);
            cpu.cycles += match size {
                EaSize::Long => 8 + (count_value as u64 * 2),
                _ => 6 + (count_value as u64 * 2),
            };

            debug!(
                "exec ASR{} {} -> D{}: {} -> {} ccr={}",
                size.suffix(),
                shift_count_desc(count),
                reg,
                format_value(size, old),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::ASRM { ea } => {
            let size = EaSize::Word;
            ea.pre_adjust(cpu, size);
            let addr = ea.resolve_addr(cpu, _bus)?;
            let before = _bus.read_word(addr)?;
            let carry = (before & 0x0001) != 0;
            let after = ((before as i16) >> 1) as u16;
            _bus.write_word(addr, after)?;
            ea.post_adjust(cpu, size);

            cpu.set_c(carry);
            cpu.set_x(carry);
            cpu.set_v(false);
            cpu.set_n(crate::cpu::n_flag(size, after as u32));
            cpu.set_z(after == 0);
            cpu.cycles += 8 + 4;

            debug!(
                "exec ASR.W {}: {} -> {} ccr={}",
                ea,
                format_value(size, before as u32),
                format_value(size, after as u32),
                format_ccr(cpu.sr)
            );
        }
        Opcode::LSL { ea } => {
            let size = EaSize::Word;
            ea.pre_adjust(cpu, size);
            let addr = ea.resolve_addr(cpu, _bus)?;
            let before = _bus.read_word(addr)?;
            let carry = (before & 0x8000) != 0;
            let after = before.wrapping_shl(1);
            _bus.write_word(addr, after)?;
            ea.post_adjust(cpu, size);

            cpu.set_c(carry);
            cpu.set_x(carry);
            cpu.set_v(false);
            cpu.set_n(crate::cpu::n_flag(size, after as u32));
            cpu.set_z(after == 0);
            cpu.cycles += 8 + 4;

            debug!(
                "exec LSL.W {}: {} -> {} ccr={}",
                ea,
                format_value(size, before as u32),
                format_value(size, after as u32),
                format_ccr(cpu.sr)
            );
        }
        Opcode::LSLReg { reg, size, count } => {
            let old = cpu.d[reg as usize];
            let count_value = shift_count_value(cpu, count);
            let (result, carry) = match size {
                EaSize::Byte => {
                    let mut value = (old & 0x00FF) as u8;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x80) != 0;
                        value = value.wrapping_shl(1);
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_FF00) | value as u32;
                    (cpu.d[reg as usize], carry)
                }
                EaSize::Word => {
                    let mut value = (old & 0xFFFF) as u16;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x8000) != 0;
                        value = value.wrapping_shl(1);
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_0000) | value as u32;
                    (cpu.d[reg as usize], carry)
                }
                EaSize::Long => {
                    let mut value = old;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x8000_0000) != 0;
                        value = value.wrapping_shl(1);
                    }
                    cpu.d[reg as usize] = value;
                    (value, carry)
                }
            };

            cpu.set_c(carry);
            cpu.set_x(carry);
            cpu.set_v(false);
            cpu.set_n(crate::cpu::n_flag(size, result));
            cpu.set_z((result & size.mask()) == 0);
            cpu.cycles += match size {
                EaSize::Long => 8 + (count_value as u64 * 2),
                _ => 6 + (count_value as u64 * 2),
            };

            debug!(
                "exec LSL{} {} -> D{}: {} -> {} ccr={}",
                size.suffix(),
                shift_count_desc(count),
                reg,
                format_value(size, old),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::ROLReg { reg, size, count } => {
            let old = cpu.d[reg as usize];
            let count_value = shift_count_value(cpu, count);
            let (result, carry) = match size {
                EaSize::Byte => {
                    let mut value = (old & 0x00FF) as u8;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x80) != 0;
                        value = value.rotate_left(1);
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_FF00) | value as u32;
                    (cpu.d[reg as usize], carry)
                }
                EaSize::Word => {
                    let mut value = (old & 0xFFFF) as u16;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x8000) != 0;
                        value = value.rotate_left(1);
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_0000) | value as u32;
                    (cpu.d[reg as usize], carry)
                }
                EaSize::Long => {
                    let mut value = old;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x8000_0000) != 0;
                        value = value.rotate_left(1);
                    }
                    cpu.d[reg as usize] = value;
                    (value, carry)
                }
            };

            cpu.set_c(carry);
            cpu.set_v(false);
            cpu.set_n(crate::cpu::n_flag(size, result));
            cpu.set_z((result & size.mask()) == 0);
            cpu.cycles += match size {
                EaSize::Long => 8 + (count_value as u64 * 2),
                _ => 6 + (count_value as u64 * 2),
            };

            debug!(
                "exec ROL{} {} -> D{}: {} -> {} ccr={}",
                size.suffix(),
                shift_count_desc(count),
                reg,
                format_value(size, old),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::RORReg { reg, size, count } => {
            let old = cpu.d[reg as usize];
            let count_value = shift_count_value(cpu, count);
            let (result, carry) = match size {
                EaSize::Byte => {
                    let mut value = (old & 0x00FF) as u8;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x01) != 0;
                        value = value.rotate_right(1);
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_FF00) | value as u32;
                    (cpu.d[reg as usize], carry)
                }
                EaSize::Word => {
                    let mut value = (old & 0xFFFF) as u16;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x0001) != 0;
                        value = value.rotate_right(1);
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_0000) | value as u32;
                    (cpu.d[reg as usize], carry)
                }
                EaSize::Long => {
                    let mut value = old;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x0000_0001) != 0;
                        value = value.rotate_right(1);
                    }
                    cpu.d[reg as usize] = value;
                    (value, carry)
                }
            };

            cpu.set_c(carry);
            cpu.set_v(false);
            cpu.set_n(crate::cpu::n_flag(size, result));
            cpu.set_z((result & size.mask()) == 0);
            cpu.cycles += match size {
                EaSize::Long => 8 + (count_value as u64 * 2),
                _ => 6 + (count_value as u64 * 2),
            };

            debug!(
                "exec ROR{} {} -> D{}: {} -> {} ccr={}",
                size.suffix(),
                shift_count_desc(count),
                reg,
                format_value(size, old),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::ROXLReg { reg, size, count } => {
            let old = cpu.d[reg as usize];
            let count_value = shift_count_value(cpu, count);
            let mut value = old & size.mask();
            let mut carry = cpu.c();
            let mut x = cpu.x();

            for _ in 0..count_value {
                let (shifted, next_carry) = roxl_once(value, size, x);
                value = shifted;
                carry = next_carry;
                x = next_carry;
            }

            let result = match size {
                EaSize::Byte => (old & 0xFFFF_FF00) | value,
                EaSize::Word => (old & 0xFFFF_0000) | value,
                EaSize::Long => value,
            };
            cpu.d[reg as usize] = result;

            cpu.set_c(carry);
            cpu.set_x(x);
            cpu.set_v(false);
            cpu.set_n(crate::cpu::n_flag(size, result));
            cpu.set_z((result & size.mask()) == 0);
            cpu.cycles += match size {
                EaSize::Long => 8 + (count_value as u64 * 2),
                _ => 6 + (count_value as u64 * 2),
            };

            debug!(
                "exec ROXL{} {} -> D{}: {} -> {} ccr={}",
                size.suffix(),
                shift_count_desc(count),
                reg,
                format_value(size, old),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::ROXRReg { reg, size, count } => {
            let old = cpu.d[reg as usize];
            let count_value = shift_count_value(cpu, count);
            let mut value = old & size.mask();
            let mut carry = cpu.c();
            let mut x = cpu.x();

            for _ in 0..count_value {
                let (shifted, next_carry) = roxr_once(value, size, x);
                value = shifted;
                carry = next_carry;
                x = next_carry;
            }

            let result = match size {
                EaSize::Byte => (old & 0xFFFF_FF00) | value,
                EaSize::Word => (old & 0xFFFF_0000) | value,
                EaSize::Long => value,
            };
            cpu.d[reg as usize] = result;

            cpu.set_c(carry);
            cpu.set_x(x);
            cpu.set_v(false);
            cpu.set_n(crate::cpu::n_flag(size, result));
            cpu.set_z((result & size.mask()) == 0);
            cpu.cycles += match size {
                EaSize::Long => 8 + (count_value as u64 * 2),
                _ => 6 + (count_value as u64 * 2),
            };

            debug!(
                "exec ROXR{} {} -> D{}: {} -> {} ccr={}",
                size.suffix(),
                shift_count_desc(count),
                reg,
                format_value(size, old),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::LSR { reg, size, count } => {
            let old = cpu.d[reg as usize];
            let count_value = shift_count_value(cpu, count);
            let (result, carry) = match size {
                EaSize::Byte => {
                    let mut value = (old & 0x00FF) as u8;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x01) != 0;
                        value >>= 1;
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_FF00) | value as u32;
                    (cpu.d[reg as usize], carry)
                }
                EaSize::Word => {
                    let mut value = (old & 0xFFFF) as u16;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x0001) != 0;
                        value >>= 1;
                    }
                    cpu.d[reg as usize] = (old & 0xFFFF_0000) | value as u32;
                    (cpu.d[reg as usize], carry)
                }
                EaSize::Long => {
                    let mut value = old;
                    let mut carry = false;
                    for _ in 0..count_value {
                        carry = (value & 0x0000_0001) != 0;
                        value >>= 1;
                    }
                    cpu.d[reg as usize] = value;
                    (value, carry)
                }
            };

            cpu.set_c(carry);
            cpu.set_x(carry);
            cpu.set_v(false);
            cpu.set_n(crate::cpu::n_flag(size, result));
            cpu.set_z((result & size.mask()) == 0);
            cpu.cycles += match size {
                EaSize::Long => 8 + (count_value as u64 * 2),
                _ => 6 + (count_value as u64 * 2),
            };

            debug!(
                "exec LSR{} {} -> D{}: {} -> {} ccr={}",
                size.suffix(),
                shift_count_desc(count),
                reg,
                format_value(size, old),
                format_value(size, result),
                format_ccr(cpu.sr)
            );
        }
        Opcode::LSRM { ea } => {
            let size = EaSize::Word;
            ea.pre_adjust(cpu, size);
            let addr = ea.resolve_addr(cpu, _bus)?;
            let before = _bus.read_word(addr)?;
            let carry = (before & 0x0001) != 0;
            let after = before >> 1;
            _bus.write_word(addr, after)?;
            ea.post_adjust(cpu, size);

            cpu.set_c(carry);
            cpu.set_x(carry);
            cpu.set_v(false);
            cpu.set_n(crate::cpu::n_flag(size, after as u32));
            cpu.set_z(after == 0);
            cpu.cycles += 8 + 4;

            debug!(
                "exec LSR.W {}: {} -> {} ccr={}",
                ea,
                format_value(size, before as u32),
                format_value(size, after as u32),
                format_ccr(cpu.sr)
            );
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
