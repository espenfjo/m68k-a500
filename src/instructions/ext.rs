use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::EaSize,
    instructions::{
        ExgKind, Instruction, Opcode, bits, decode::DecodeCtx, format_ccr, format_value,
    },
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // ABCD
    if ctx.opword & 0xF1F0 == 0xC100 {
        let ry = bits(ctx.opword, 11, 9) as u8;
        let rx = bits(ctx.opword, 2, 0) as u8;
        let predecrement = bits(ctx.opword, 3, 3) != 0;
        if predecrement {
            trace!("decode ABCD.B -(A{}), -(A{})", rx, ry);
        } else {
            trace!("decode ABCD.B D{}, D{}", rx, ry);
        }
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::ABCD {
                rx,
                ry,
                predecrement,
            },
        }));
    }

    // EXG
    if ctx.opword & 0xF000 == 0xC000 {
        let rx = bits(ctx.opword, 11, 9) as u8;
        let ry = bits(ctx.opword, 2, 0) as u8;
        let opmode = bits(ctx.opword, 7, 3) as u8;
        let kind = match opmode {
            0b01000 => ExgKind::DataData,
            0b01001 => ExgKind::AddrAddr,
            0b10001 => ExgKind::DataAddr,
            _ => return Ok(None),
        };

        trace!("decode EXG {:?} rx={} ry={}", kind, rx, ry);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::EXG { rx, ry, kind },
        }));
    }

    // EXT
    if ctx.opword & 0xFFB8 == 0x4880 {
        let opmode = bits(ctx.opword, 8, 6) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;

        if opmode != 0b010 && opmode != 0b011 {
            return Err(CpuError::IllegalInstruction(ctx.opword));
        }
        trace!(
            "decode EXT opword={:04X} opmode={:03b} reg=D{}",
            ctx.opword, opmode, reg
        );
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::EXT { opmode, reg },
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
        Opcode::ABCD {
            rx,
            ry,
            predecrement,
        } => {
            let x = if cpu.x() { 1u8 } else { 0u8 };

            let (src, dst_before) = if predecrement {
                let src_ea = crate::helpers::EffectiveAddress::new(0b100, rx)?;
                let dst_ea = crate::helpers::EffectiveAddress::new(0b100, ry)?;
                src_ea.pre_adjust(cpu, EaSize::Byte);
                dst_ea.pre_adjust(cpu, EaSize::Byte);
                let src = (src_ea.read(EaSize::Byte, cpu, _bus)? & 0xFF) as u8;
                let dst = (dst_ea.read(EaSize::Byte, cpu, _bus)? & 0xFF) as u8;
                (src, dst)
            } else {
                (
                    (cpu.d[rx as usize] & 0xFF) as u8,
                    (cpu.d[ry as usize] & 0xFF) as u8,
                )
            };

            let mut lo = (src & 0x0F) + (dst_before & 0x0F) + x;
            let mut carry = 0u8;
            if lo > 9 {
                lo -= 10;
                carry = 1;
            }

            let mut hi = ((src >> 4) & 0x0F) + ((dst_before >> 4) & 0x0F) + carry;
            let carry_out = hi > 9;
            if carry_out {
                hi -= 10;
            }

            let result = (hi << 4) | lo;

            cpu.set_x(carry_out);
            cpu.set_c(carry_out);
            if result != 0 {
                cpu.set_z(false);
            }

            if predecrement {
                let dst_ea = crate::helpers::EffectiveAddress::new(0b100, ry)?;
                dst_ea.write(cpu, _bus, EaSize::Byte, result as u32)?;
                cpu.cycles += 18;
                debug!(
                    "exec ABCD.B -(A{}), -(A{}): {} + {} + X={} -> {} ccr={}",
                    rx,
                    ry,
                    format_value(EaSize::Byte, src as u32),
                    format_value(EaSize::Byte, dst_before as u32),
                    x,
                    format_value(EaSize::Byte, result as u32),
                    format_ccr(cpu.sr)
                );
            } else {
                cpu.d[ry as usize] = (cpu.d[ry as usize] & 0xFFFF_FF00) | result as u32;
                cpu.cycles += 6;
                debug!(
                    "exec ABCD.B D{}, D{}: {} + {} + X={} -> {} ccr={}",
                    rx,
                    ry,
                    format_value(EaSize::Byte, src as u32),
                    format_value(EaSize::Byte, dst_before as u32),
                    x,
                    format_value(EaSize::Byte, result as u32),
                    format_ccr(cpu.sr)
                );
            }
        }
        Opcode::EXG { rx, ry, kind } => {
            match kind {
                ExgKind::DataData => {
                    let old_rx = cpu.d[rx as usize];
                    let old_ry = cpu.d[ry as usize];
                    cpu.d.swap(rx as usize, ry as usize);
                    debug!(
                        "exec EXG D{}, D{}: {} <-> {}",
                        rx,
                        ry,
                        format_value(EaSize::Long, old_rx),
                        format_value(EaSize::Long, old_ry)
                    );
                }
                ExgKind::AddrAddr => {
                    let old_rx = cpu.a[rx as usize];
                    let old_ry = cpu.a[ry as usize];
                    cpu.a.swap(rx as usize, ry as usize);
                    debug!(
                        "exec EXG A{}, A{}: {} <-> {}",
                        rx,
                        ry,
                        format_value(EaSize::Long, old_rx),
                        format_value(EaSize::Long, old_ry)
                    );
                }
                ExgKind::DataAddr => {
                    let old_dx = cpu.d[rx as usize];
                    let old_ay = cpu.a[ry as usize];
                    std::mem::swap(&mut cpu.d[rx as usize], &mut cpu.a[ry as usize]);
                    debug!(
                        "exec EXG D{}, A{}: {} <-> {}",
                        rx,
                        ry,
                        format_value(EaSize::Long, old_dx),
                        format_value(EaSize::Long, old_ay)
                    );
                }
            }
            cpu.cycles += 4; // EXT.W and EXT.L Dn are both 4 cycles
        }
        Opcode::EXT { opmode, reg } => {
            let old = cpu.d[reg as usize];
            match opmode {
                0b010 => {
                    let b = (old & 0x00FF) as u8;
                    let w = (b as i8 as i16) as u16; // sign-extend 8 -> 16
                    cpu.d[reg as usize] = (old & 0xFFFF_0000) | (w as u32);
                    cpu.set_n(w >> 15 & 0x1 != 0);
                    cpu.set_z(w == 0);
                }
                0b011 => {
                    let old = cpu.d[reg as usize];
                    let b = (old & 0xFFFF) as u16;
                    let l = (b as i16 as i32) as u32; // sign-extend 16 -> 32
                    cpu.d[reg as usize] = l;
                    cpu.set_n(l >> 31 & 0x1 != 0);
                    cpu.set_z(l == 0);
                }
                _ => unreachable!(),
            }
            cpu.set_v(false);
            cpu.set_c(false);
            debug!(
                "exec EXT{} D{}: {} -> {} ccr={}",
                if opmode == 0b010 { ".W" } else { ".L" },
                reg,
                format_value(EaSize::Long, old),
                format_value(EaSize::Long, cpu.d[reg as usize]),
                format_ccr(cpu.sr)
            );
        }

        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
