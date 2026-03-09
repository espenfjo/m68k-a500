use tracing::{debug, trace};

use crate::{
    CpuError, StepResult, alu,
    bus::Bus,
    helpers::{EaMode, EaSize, EffectiveAddress},
    instructions::{Instruction, Opcode, bits, decode::DecodeCtx},
};

pub fn try_decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Option<Instruction>, CpuError> {
    // ADD/SUB
    if ctx.opword & 0xf000 == 0x5000 {
        let mut data = bits(ctx.opword, 11, 9) as u8;
        let size: EaSize = (bits(ctx.opword, 7, 6) as u8).try_into()?;
        let mode = bits(ctx.opword, 5, 3) as u8;
        let reg = bits(ctx.opword, 2, 0) as u8;

        // When the data field is 0, it means 8, otherwise it's the value of the data field
        data = match (data) & 0x7 {
            0 => 8,
            n => n,
        };
        let ea = EffectiveAddress::new(mode, reg)?;

        match bits(ctx.opword, 8, 8) {
            0 => {
                debug!("decode ADDQ opword=0x{:04X} data={} size={:?} ea={:?}", ctx.opword, data, size, ea);
                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::ADD { data, size, ea },
                }));
            }
            1 => {
                debug!("decode SUBQ opword=0x{:04X} data={} size={:?} ea={:?}", ctx.opword, data, size, ea);

                return Ok(Some(Instruction {
                    raw: ctx.opword,
                    opcode: Opcode::SUB { data, size, ea },
                }));
            }

            _ => unreachable!(),
        }
    }
    Ok(None)
}

pub fn execute<B: crate::bus::Bus>(
    cpu: &mut crate::cpu::Cpu68000,
    bus: &mut B,
    instruction: Instruction,
) -> Result<StepResult, crate::cpu::CpuError> {
    match instruction.opcode {
        // X — Set to the value of the carry bit.
        // N — Set if the result is negative; cleared otherwise.
        // Z — Set if the result is zero; cleared otherwise.
        // V — Set if an overflow occurs; cleared otherwise.
        // C — Set if a borrow occurs; cleared otherwise.

        // Address registers are sign extended to 32 bits
        Opcode::SUB { data, size, ea } => {
            debug!("exec SUBQ data={} size={:?} ea={:?}", data, size, ea);
            ea.pre_adjust(cpu, size);

            // IMPORTANT: for extension-word EAs (d16,An / d8,An,Xn / mode 111 forms),
            // resolving the address consumes extension words from the instruction stream.
            // Latch once here so read+write does not consume extensions twice.
            let latched_addr = if matches!(
                ea.mode,
                EaMode::AddressIndirectDisplacement | EaMode::AddressIndirectIndex | EaMode::Extended
            ) {
                Some(ea.resolve_addr(cpu, bus)?)
            } else {
                None
            };

            match size {
                EaSize::Byte => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_byte(addr).map_err(|e| CpuError::BusError(e.to_string()))? as u8
                    } else {
                        (ea.read(size, cpu, bus)? & 0xff) as u8
                    };
                    let result = alu::sub_8(dst, data);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_byte(addr, result.result)
                            .map_err(|e| CpuError::BusError(e.to_string()))?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    cpu.cycles += 4;
                }
                EaSize::Word => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_word(addr).map_err(|e| CpuError::BusError(e.to_string()))?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xffff) as u16
                    };
                    let result = alu::sub_16(dst, data as u16);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_word(addr, result.result)
                            .map_err(|e| CpuError::BusError(e.to_string()))?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    cpu.cycles += 4;
                }
                EaSize::Long => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_long(addr).map_err(|e| CpuError::BusError(e.to_string()))?
                    } else {
                        ea.read(size, cpu, bus)?
                    };
                    let result = alu::sub_32(dst, data as u32);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_long(addr, result.result)
                            .map_err(|e| CpuError::BusError(e.to_string()))?;
                    } else {
                        ea.write(cpu, bus, size, result.result)?;
                    }
                    cpu.cycles += 8;
                }
            };
            ea.post_adjust(cpu, size);
            trace!("exec SUBQ complete size={:?} ea={:?} SR=0x{:04X}", size, ea, cpu.sr);
        }
        Opcode::ADD { data, size, ea } => {
            debug!("exec ADDQ data={} size={:?} ea={:?}", data, size, ea);
            ea.pre_adjust(cpu, size);

            // Same latch rationale as SUBQ path: some EA resolutions consume extension words.
            // We resolve once and reuse the concrete address for both read and write.
            let latched_addr = if matches!(
                ea.mode,
                EaMode::AddressIndirectDisplacement | EaMode::AddressIndirectIndex | EaMode::Extended
            ) {
                Some(ea.resolve_addr(cpu, bus)?)
            } else {
                None
            };

            match size {
                EaSize::Byte => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_byte(addr).map_err(|e| CpuError::BusError(e.to_string()))? as u8
                    } else {
                        (ea.read(size, cpu, bus)? & 0xff) as u8
                    };
                    let result = alu::add_8(dst, data);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_byte(addr, result.result)
                            .map_err(|e| CpuError::BusError(e.to_string()))?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    cpu.cycles += 4;
                }
                EaSize::Word => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_word(addr).map_err(|e| CpuError::BusError(e.to_string()))?
                    } else {
                        (ea.read(size, cpu, bus)? & 0xffff) as u16
                    };
                    let result = alu::add_16(dst, data as u16);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_word(addr, result.result)
                            .map_err(|e| CpuError::BusError(e.to_string()))?;
                    } else {
                        ea.write(cpu, bus, size, result.result as u32)?;
                    }
                    cpu.cycles += 4;
                }
                EaSize::Long => {
                    let dst = if let Some(addr) = latched_addr {
                        bus.read_long(addr).map_err(|e| CpuError::BusError(e.to_string()))?
                    } else {
                        ea.read(size, cpu, bus)?
                    };
                    let result = alu::add_32(dst, data as u32);
                    if ea.mode != EaMode::AddressRegisterDirect {
                        cpu.set_n(result.n);
                        cpu.set_z(result.z);
                        cpu.set_c(result.c);
                        cpu.set_x(result.x);
                        cpu.set_v(result.v);
                    }
                    if let Some(addr) = latched_addr {
                        bus.write_long(addr, result.result)
                            .map_err(|e| CpuError::BusError(e.to_string()))?;
                    } else {
                        ea.write(cpu, bus, size, result.result)?;
                    }
                    cpu.cycles += 8;
                }
            };

            ea.post_adjust(cpu, size);
            trace!("exec ADDQ complete size={:?} ea={:?} SR=0x{:04X}", size, ea, cpu.sr);
        }
        _ => unreachable!(),
    }

    Ok(StepResult::Continue)
}
