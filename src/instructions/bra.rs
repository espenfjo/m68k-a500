use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    cpu::Cpu68000,
    helpers::{EaMode, EaModeExtended, EaSize, EffectiveAddress, ea_w_cycles},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx, format_ccr},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BccCondition {
    True = 0b0000,
    False = 0b0001,
    High = 0b0010,
    LowOrSame = 0b0011,
    CarryClear = 0b0100,
    CarrySet = 0b0101,
    NotEqual = 0b0110,
    Equal = 0b0111,
    OverflowClear = 0b1000,
    OverflowSet = 0b1001,
    Plus = 0b1010,
    Minus = 0b1011,
    GreaterOrEqual = 0b1100,
    LessThan = 0b1101,
    GreaterThan = 0b1110,
    LessOrEqual = 0b1111,
}

impl TryFrom<u16> for BccCondition {
    type Error = ();

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            0b0000 => Ok(BccCondition::True),
            0b0001 => Ok(BccCondition::False),
            0b0010 => Ok(BccCondition::High),
            0b0011 => Ok(BccCondition::LowOrSame),
            0b0100 => Ok(BccCondition::CarryClear),
            0b0101 => Ok(BccCondition::CarrySet),
            0b0110 => Ok(BccCondition::NotEqual),
            0b0111 => Ok(BccCondition::Equal),
            0b1000 => Ok(BccCondition::OverflowClear),
            0b1001 => Ok(BccCondition::OverflowSet),
            0b1010 => Ok(BccCondition::Plus),
            0b1011 => Ok(BccCondition::Minus),
            0b1100 => Ok(BccCondition::GreaterOrEqual),
            0b1101 => Ok(BccCondition::LessThan),
            0b1110 => Ok(BccCondition::GreaterThan),
            0b1111 => Ok(BccCondition::LessOrEqual),
            _ => Err(()),
        }
    }
}

fn branch_name(condition: BccCondition) -> &'static str {
    match condition {
        BccCondition::True => "BRA",
        BccCondition::False => "B??",
        BccCondition::High => "BHI",
        BccCondition::LowOrSame => "BLS",
        BccCondition::CarryClear => "BCC",
        BccCondition::CarrySet => "BCS",
        BccCondition::NotEqual => "BNE",
        BccCondition::Equal => "BEQ",
        BccCondition::OverflowClear => "BVC",
        BccCondition::OverflowSet => "BVS",
        BccCondition::Plus => "BPL",
        BccCondition::Minus => "BMI",
        BccCondition::GreaterOrEqual => "BGE",
        BccCondition::LessThan => "BLT",
        BccCondition::GreaterThan => "BGT",
        BccCondition::LessOrEqual => "BLE",
    }
}

fn dbcc_name(condition: BccCondition) -> &'static str {
    match condition {
        BccCondition::True => "DBT",
        BccCondition::False => "DBRA",
        BccCondition::High => "DBHI",
        BccCondition::LowOrSame => "DBLS",
        BccCondition::CarryClear => "DBCC",
        BccCondition::CarrySet => "DBCS",
        BccCondition::NotEqual => "DBNE",
        BccCondition::Equal => "DBEQ",
        BccCondition::OverflowClear => "DBVC",
        BccCondition::OverflowSet => "DBVS",
        BccCondition::Plus => "DBPL",
        BccCondition::Minus => "DBMI",
        BccCondition::GreaterOrEqual => "DBGE",
        BccCondition::LessThan => "DBLT",
        BccCondition::GreaterThan => "DBGT",
        BccCondition::LessOrEqual => "DBLE",
    }
}

fn scc_name(condition: BccCondition) -> &'static str {
    match condition {
        BccCondition::True => "ST",
        BccCondition::False => "SF",
        BccCondition::High => "SHI",
        BccCondition::LowOrSame => "SLS",
        BccCondition::CarryClear => "SCC",
        BccCondition::CarrySet => "SCS",
        BccCondition::NotEqual => "SNE",
        BccCondition::Equal => "SEQ",
        BccCondition::OverflowClear => "SVC",
        BccCondition::OverflowSet => "SVS",
        BccCondition::Plus => "SPL",
        BccCondition::Minus => "SMI",
        BccCondition::GreaterOrEqual => "SGE",
        BccCondition::LessThan => "SLT",
        BccCondition::GreaterThan => "SGT",
        BccCondition::LessOrEqual => "SLE",
    }
}

fn condition_satisfied(cpu: &Cpu68000, condition: BccCondition) -> bool {
    match condition {
        BccCondition::True => true,
        BccCondition::False => false,
        BccCondition::High => !cpu.c() && !cpu.z(),
        BccCondition::LowOrSame => cpu.c() || cpu.z(),
        BccCondition::CarryClear => !cpu.c(),
        BccCondition::CarrySet => cpu.c(),
        BccCondition::NotEqual => !cpu.z(),
        BccCondition::Equal => cpu.z(),
        BccCondition::OverflowClear => !cpu.v(),
        BccCondition::OverflowSet => cpu.v(),
        BccCondition::Plus => !cpu.n(),
        BccCondition::Minus => cpu.n(),
        BccCondition::GreaterOrEqual => cpu.n() == cpu.v(),
        BccCondition::LessThan => cpu.n() != cpu.v(),
        BccCondition::GreaterThan => !cpu.z() && (cpu.n() == cpu.v()),
        BccCondition::LessOrEqual => cpu.z() || (cpu.n() != cpu.v()),
    }
}

fn is_valid_scc_ea(ea: EffectiveAddress) -> bool {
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
    // DBcc / DBRA
    if ctx.opword & 0xF0F8 == 0x50C8 {
        let condition = BccCondition::try_from(bits(ctx.opword, 11, 8))
            .map_err(|_| CpuError::IllegalInstruction(ctx.opword))?;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let disp = ctx.read_ext_word()? as i16;

        trace!(
            "decode {} D{} disp={} (0x{:04X})",
            dbcc_name(condition),
            reg,
            disp,
            ctx.opword
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::DBCC {
                condition,
                reg,
                disp,
            },
        }));
    }

    // Scc
    if ctx.opword & 0xF0C0 == 0x50C0 {
        let condition = BccCondition::try_from(bits(ctx.opword, 11, 8))
            .map_err(|_| CpuError::IllegalInstruction(ctx.opword))?;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::decode(mode, reg, ctx.opword)?;
        if !is_valid_scc_ea(ea) {
            return Err(CpuError::IllegalInstruction(ctx.opword));
        }

        trace!("decode {} {}", scc_name(condition), ea);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::SCC { condition, ea },
        }));
    }

    // BSR
    if ctx.opword & 0xF000 == 0x6000 && bits(ctx.opword, 11, 8) == 0b0001 {
        let disp8 = bits(ctx.opword, 7, 0) as i8;
        let disp = if disp8 == 0 {
            ctx.read_ext_word()? as i16
        } else {
            disp8 as i16
        };

        trace!("decode BSR disp={} (0x{:04X})", disp, ctx.opword);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BSR { disp },
        }));
    }

    // BRA, Bcc
    if ctx.opword & 0xf000 == 0x6000 {
        let disp = bits(ctx.opword, 7, 0) as i8;
        let condition = BccCondition::try_from(bits(ctx.opword, 11, 8))
            .map_err(|_| CpuError::IllegalInstruction(ctx.opword))?;

        let disp: i16 = if disp == 0x0000 {
            ctx.read_ext_word()? as i16
        } else {
            disp as i16
        };

        trace!(
            "decode {} disp={} (0x{:04X})",
            branch_name(condition),
            disp,
            ctx.opword
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::BRA { condition, disp },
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
        Opcode::BRA { condition, disp } => {
            // For BRA/Bcc, the displacement is relative to the PC at the word
            // immediately following the opcode word. For the 16-bit form, that
            // means the extension word address, not the post-extension PC.
            let branch_pc = if instruction.raw & 0x00FF == 0x00 {
                cpu.pc.wrapping_sub(2)
            } else {
                cpu.pc
            };
            let target_pc = branch_pc.wrapping_add(disp as i32 as u32);
            let should_branch = condition_satisfied(cpu, condition);

            if should_branch {
                cpu.pc = target_pc;
                cpu.cycles += 10;
            } else {
                if disp as u16 & 0xFF00 == 0 {
                    cpu.cycles += 8;
                } else {
                    cpu.cycles += 12;
                }
            }
            debug!(
                "exec {} disp={} taken={} target=0x{:08X} fallthrough=0x{:08X} ccr={}",
                branch_name(condition),
                disp,
                should_branch,
                target_pc,
                branch_pc,
                format_ccr(cpu.sr)
            );
            trace!(
                "{} decision={} pc=0x{:08X}",
                branch_name(condition),
                if should_branch {
                    "branch"
                } else {
                    "fallthrough"
                },
                cpu.pc
            );
        }
        Opcode::BSR { disp } => {
            let branch_pc = if instruction.raw & 0x00FF == 0x00 {
                cpu.pc.wrapping_sub(2)
            } else {
                cpu.pc
            };
            let return_pc = cpu.pc;
            let target_pc = branch_pc.wrapping_add(disp as i32 as u32);
            let old_sp = cpu.a[7];

            cpu.a[7] = cpu.a[7].wrapping_sub(4);
            _bus.write_long(cpu.a[7], return_pc)?;
            cpu.pc = target_pc;
            cpu.cycles += 18;

            debug!(
                "exec BSR disp={} return=0x{:08X} SP 0x{:08X} -> 0x{:08X} target=0x{:08X}",
                disp, return_pc, old_sp, cpu.a[7], target_pc
            );
            trace!("BSR decision=branch pc=0x{:08X}", cpu.pc);
        }
        Opcode::DBCC {
            condition,
            reg,
            disp,
        } => {
            let fallthrough_pc = cpu.pc;
            let branch_pc = cpu.pc.wrapping_sub(2);
            let target_pc = branch_pc.wrapping_add(disp as i32 as u32);
            let condition_true = condition_satisfied(cpu, condition);

            let before_low = (cpu.d[reg as usize] & 0xFFFF) as u16;
            let mut after_low = before_low;
            let taken = if condition_true {
                cpu.cycles += 12;
                false
            } else {
                after_low = before_low.wrapping_sub(1);
                cpu.d[reg as usize] = (cpu.d[reg as usize] & 0xFFFF_0000) | after_low as u32;

                if after_low != 0xFFFF {
                    cpu.pc = target_pc;
                    cpu.cycles += 10;
                    true
                } else {
                    cpu.cycles += 14;
                    false
                }
            };

            debug!(
                "exec {} D{} disp={} condition_true={} taken={} low=0x{:04X}->0x{:04X} target=0x{:08X} fallthrough=0x{:08X} ccr={}",
                dbcc_name(condition),
                reg,
                disp,
                condition_true,
                taken,
                before_low,
                after_low,
                target_pc,
                fallthrough_pc,
                format_ccr(cpu.sr)
            );
            trace!(
                "{} decision={} pc=0x{:08X}",
                dbcc_name(condition),
                if taken { "branch" } else { "fallthrough" },
                cpu.pc
            );
        }
        Opcode::SCC { condition, ea } => {
            let size = EaSize::Byte;
            let value = if condition_satisfied(cpu, condition) {
                0xFF
            } else {
                0x00
            };

            ea.pre_adjust(cpu, size);
            ea.write(cpu, _bus, size, value)?;
            ea.post_adjust(cpu, size);

            cpu.cycles += match ea.mode {
                EaMode::DataRegisterDirect => 6,
                _ => 8 + ea_w_cycles(&ea, size),
            };

            debug!(
                "exec {} {} value=0x{:02X} ccr={}",
                scc_name(condition),
                ea,
                value,
                format_ccr(cpu.sr)
            );
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
