use tracing::{debug, trace};

use crate::{
    CpuError, StepResult,
    bus::Bus,
    helpers::EaSize,
    instructions::{ExgKind, Instruction, Opcode, bits, decode::DecodeCtx, format_ccr, format_value},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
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
                    let tmp = cpu.d[rx as usize];
                    cpu.d[rx as usize] = cpu.a[ry as usize];
                    cpu.a[ry as usize] = tmp;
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
