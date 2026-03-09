pub mod add_sub;
pub mod bra;
pub mod cmp;
pub mod decode;
pub mod ext;
pub mod jump;
pub mod lea;
pub mod link;
pub mod mov;
pub mod nop_stop;
pub mod or;
pub mod pea;
pub mod rts;
pub mod test;

use std::fmt::Display;

use crate::{
    bus::Bus,
    cpu::CpuError,
    helpers::{EaSize, EffectiveAddress},
    instructions::{self, bra::BccCondition, decode::DecodeCtx},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    ADBC,
    ADD {
        data: u8,
        size: EaSize,
        ea: EffectiveAddress,
    },
    AND,
    ASL,
    ASR,
    BCHQ,
    BCLR,
    BRA {
        condition: BccCondition,
        disp: i16,
    },
    BSET,
    BSR,
    BTST,
    CHK,
    CLR,
    CMP {
        data: u32,
        size: EaSize,
        ea: EffectiveAddress,
    },
    DBCC,
    DIVS,
    DIVU,
    EOR,
    EXG,
    EXT {
        opmode: u8,
        reg: u8,
    },
    JMP,
    JSR {
        ea: EffectiveAddress,
        target: u32,
        pc_index: Option<jump::PcIndexSpec>,
        pc_index_base: u32,
    },
    LEA {
        ea: EffectiveAddress,
        reg: u8,
        data: u32,
    },
    LINK {
        reg: u8,
        word: i32,
    },
    LSL,
    LSR,
    MOVE {
        size: EaSize,
        dst: EffectiveAddress,
        src: EffectiveAddress,
    },
    MOVEQ {
        reg: u16,
        data: i8,
    },
    MULS,
    MULU,
    NBCD,
    NEG,
    NOP,
    NOT,
    OR,
    ORI {
        size: EaSize,
        ea: EffectiveAddress,
        data: u32,
    },
    ORItoSR {
        data: u16,
    },
    PEA {
        ea: EffectiveAddress,
        addr: u32,
    },
    RESET,
    ROL,
    ROR,
    ROXL,
    ROXR,
    RTE,
    RTR,
    RTS,
    SBCD,
    SCC,
    STOP {
        imm: u16,
    },
    SUB {
        data: u8,
        size: EaSize,
        ea: EffectiveAddress,
    },
    SWAP,
    TAS,
    TRAP,
    TRAPV,
    TST {
        size: EaSize,
        ea: EffectiveAddress,
    },
    UNLK {
        reg: u8,
    },

    Unknown(u16),
}

impl Display for Opcode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Opcode::Unknown(raw) => write!(f, "Unknown(0x{:04X})", raw),
            _ => write!(f, "{:?}", self),
        }
    }
}

pub struct Unknown {
    pub raw: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instruction {
    pub raw: u16,
    pub opcode: Opcode,
}

#[rustfmt::skip]
pub fn decode<B: Bus>(ctx: &mut DecodeCtx<B>) -> Result<Instruction, CpuError> {
    if let Some(i) = instructions::add_sub::try_decode(ctx)? {return Ok(i);}  
    if let Some(i) = instructions::bra::try_decode(ctx)? {return Ok(i);}  
    if let Some(i) = instructions::cmp::try_decode(ctx)? {return Ok(i);}  
    if let Some(i) = instructions::nop_stop::try_decode(ctx)? {return Ok(i);}    
    if let Some(i) = instructions::test::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::jump::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::rts::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::lea::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::or::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::link::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::pea::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::ext::try_decode(ctx)? {return Ok(i);}


    // MOVE is silly, so we parse it last
    if let Some(i) = instructions::mov::try_decode(ctx)? {return Ok(i);}  


    Ok(Instruction { raw: ctx.opword, opcode: Opcode::Unknown(ctx.opword) })

}

#[inline(always)]
pub fn bits(value: u16, hi: u8, lo: u8) -> u16 {
    (value >> lo) & ((1u16 << (hi - lo + 1)) - 1)
}
