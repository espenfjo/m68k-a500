use tracing::{debug, trace};

use crate::{
    CpuError, StepResult, alu,
    bus::Bus,
    helpers::{EaMode, EaSize, EffectiveAddress},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // CMP
    if ctx.opword & 0xff00 == 0x0C00 {
        debug!("decode CMPI opword=0x{:04X}", ctx.opword);
        let size: EaSize = (bits(ctx.opword, 7, 6) as u8).try_into()?;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;
        let ea = EffectiveAddress::new(mode, reg)?;
        let data: u32 = match size {
            EaSize::Byte => (ctx.read_ext_word()? & 0xff) as u8 as u32,
            EaSize::Word => ctx.read_ext_word()? as u32,
            EaSize::Long => {
                let hi = ctx.read_ext_word()?;
                let lo = ctx.read_ext_word()?;
                (hi as u32) << 16 | (lo as u32)
            }
        };
        debug!("decoded CMPI size={:?} ea={:?} imm=0x{:08X}", size, ea, data);
        return Ok(Some(Instruction {
            raw: ctx.opword,
            opcode: Opcode::CMP { data, size, ea },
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
        Opcode::CMP { data, size, ea } => {
            debug!("exec CMPI size={:?} ea={:?} imm=0x{:08X}", size, ea, data);
            ea.pre_adjust(cpu, size);
            match size {
                EaSize::Byte => {
                    let dst = (ea.read(size, cpu, bus)? & 0xff) as u8;

                    let result = alu::sub_8(dst, (data & 0xff) as u8);
                    trace!("exec CMPI.B dst=0x{:02X} imm=0x{:02X} res=0x{:02X}", dst, (data & 0xff), result.result);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        // If the destination is an address register, the result  is
                        // written back and the flags are not affected
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_v(result.v);
                    }
                    cpu.cycles += 4; // TODO: adjust cycles based on addressing mode
                }
                EaSize::Word => {
                    let dst = (ea.read(size, cpu, bus)? & 0xffff) as u16;
                    let result = alu::sub_16(dst, (data & 0xffff) as u16);
                    trace!("exec CMPI.W dst=0x{:04X} imm=0x{:04X} res=0x{:04X}", dst, (data & 0xffff), result.result);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_v(result.v);
                    }
                    cpu.cycles += 4; // TODO: adjust cycles based on addressing mode
                }
                EaSize::Long => {
                    let dst = ea.read(size, cpu, bus)?;
                    let result = alu::sub_32(dst, data);
                    trace!("exec CMPI.L dst=0x{:08X} imm=0x{:08X} res=0x{:08X}", dst, data, result.result);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_v(result.v);
                    }
                    cpu.cycles += 8; // TODO: adjust cycles based on addressing mode
                }
            };
            ea.post_adjust(cpu, size);
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
