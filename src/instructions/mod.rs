pub mod add_sub;
pub mod bra;
pub mod clr;
pub mod cmp;
pub mod decode;
pub mod div_mul;
pub mod ext;
pub mod jump;
pub mod lea;
pub mod link;
pub mod mov;
pub mod movem;
pub mod nop_stop;
pub mod or;
pub mod pea;
pub mod rts;
pub mod shift;
pub mod swap;
pub mod test;

use std::fmt::Display;

use crate::{
    bus::Bus,
    cpu::CpuError,
    helpers::{EaSize, EffectiveAddress},
    instructions::{self, bra::BccCondition, decode::DecodeCtx},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitTestSource {
    Immediate(u8),
    Register(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExgKind {
    DataData,
    AddrAddr,
    DataAddr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftCountSource {
    Immediate(u8),
    Register(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    ABCD {
        rx: u8,
        ry: u8,
        predecrement: bool,
    },
    ANDItoSR {
        data: u16,
    },
    ANDI {
        size: EaSize,
        ea: EffectiveAddress,
        data: u32,
    },
    ADD {
        data: u8,
        size: EaSize,
        ea: EffectiveAddress,
    },
    ADDI {
        data: u32,
        size: EaSize,
        ea: EffectiveAddress,
    },
    ADDA {
        reg: u8,
        size: EaSize,
        ea: EffectiveAddress,
    },
    ADDR {
        reg: u8,
        size: EaSize,
        ea: EffectiveAddress,
        ea_to_reg: bool,
    },
    AND {
        reg: u8,
        size: EaSize,
        ea: EffectiveAddress,
        ea_to_reg: bool,
    },
    ASL {
        ea: EffectiveAddress,
    },
    ASLReg {
        reg: u8,
        size: EaSize,
        count: ShiftCountSource,
    },
    ASR {
        reg: u8,
        size: EaSize,
        count: ShiftCountSource,
    },
    ASRM {
        ea: EffectiveAddress,
    },
    BCHG {
        source: BitTestSource,
        ea: EffectiveAddress,
    },
    BCLR {
        source: BitTestSource,
        ea: EffectiveAddress,
    },
    BRA {
        condition: BccCondition,
        disp: i16,
    },
    BSET {
        source: BitTestSource,
        ea: EffectiveAddress,
    },
    BSR {
        disp: i16,
    },
    BTST {
        source: BitTestSource,
        ea: EffectiveAddress,
    },
    CHK,
    CLR {
        ea: EffectiveAddress,
        size: EaSize,
    },
    CMP {
        data: u32,
        size: EaSize,
        ea: EffectiveAddress,
    },
    CMPR {
        reg: u8,
        size: EaSize,
        ea: EffectiveAddress,
    },
    CMPA {
        reg: u8,
        size: EaSize,
        ea: EffectiveAddress,
    },
    CMPM {
        ax: u8,
        ay: u8,
        size: EaSize,
    },
    DBCC {
        condition: BccCondition,
        reg: u8,
        disp: i16,
    },
    SCC {
        condition: BccCondition,
        ea: EffectiveAddress,
    },
    DIVS {
        reg: u8,
        ea: EffectiveAddress,
        size: EaSize,
    },
    DIVU {
        reg: u8,
        ea: EffectiveAddress,
        size: EaSize,
    },
    EORI {
        size: EaSize,
        ea: EffectiveAddress,
        data: u32,
    },
    EOR {
        reg: u8,
        size: EaSize,
        ea: EffectiveAddress,
    },
    EORItoSR {
        data: u16,
    },
    EXG {
        rx: u8,
        ry: u8,
        kind: ExgKind,
    },
    EXT {
        opmode: u8,
        reg: u8,
    },
    JMP {
        ea: EffectiveAddress,
        target: jump::JumpTarget,
    },
    JSR {
        ea: EffectiveAddress,
        target: jump::JumpTarget,
    },
    LEA {
        ea: EffectiveAddress,
        reg: u8,
        target: lea::LeaTarget,
    },
    LINK {
        reg: u8,
        word: i32,
    },
    LSL {
        ea: EffectiveAddress,
    },
    LSLReg {
        reg: u8,
        size: EaSize,
        count: ShiftCountSource,
    },
    LSR {
        reg: u8,
        size: EaSize,
        count: ShiftCountSource,
    },
    LSRM {
        ea: EffectiveAddress,
    },
    MOVE {
        size: EaSize,
        dst: EffectiveAddress,
        src: EffectiveAddress,
    },
    MOVEUSP {
        reg: u8,
        an_to_usp: bool,
    },
    MOVEFROMSR {
        ea: EffectiveAddress,
    },
    MOVETOSR {
        ea: EffectiveAddress,
    },
    MOVEM {
        size: EaSize,
        ea: EffectiveAddress,
        reg_mask: u16,
        mem_to_regs: bool,
    },
    MOVEQ {
        reg: u16,
        data: i8,
    },
    MULS {
        reg: u8,
        ea: EffectiveAddress,
    },
    MULU {
        reg: u8,
        ea: EffectiveAddress,
    },
    NBCD,
    NEG {
        ea: EffectiveAddress,
        size: EaSize,
    },
    NOP,
    NOT {
        ea: EffectiveAddress,
        size: EaSize,
    },
    OR {
        reg: u8,
        size: EaSize,
        ea: EffectiveAddress,
        ea_to_reg: bool,
    },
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
        target: pea::PeaTarget,
    },
    RESET,
    ROLReg {
        reg: u8,
        size: EaSize,
        count: ShiftCountSource,
    },
    RORReg {
        reg: u8,
        size: EaSize,
        count: ShiftCountSource,
    },
    ROXLReg {
        reg: u8,
        size: EaSize,
        count: ShiftCountSource,
    },
    ROXRReg {
        reg: u8,
        size: EaSize,
        count: ShiftCountSource,
    },
    RTE,
    RTR,
    RTS,
    SBCD,
    STOP {
        imm: u16,
    },
    SUBI {
        data: u32,
        size: EaSize,
        ea: EffectiveAddress,
    },
    SUB {
        data: u8,
        size: EaSize,
        ea: EffectiveAddress,
    },
    SUBR {
        reg: u8,
        size: EaSize,
        ea: EffectiveAddress,
        ea_to_reg: bool,
    },
    SUBA {
        reg: u8,
        size: EaSize,
        ea: EffectiveAddress,
    },
    SWAP {
        reg: u8,
    },
    TAS,
    TRAP {
        vector: u8,
    },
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
            Opcode::ADD { data, size, ea } => {
                write!(f, "ADDQ{} #{} -> {}", size.suffix(), data, ea)
            }
            Opcode::ANDItoSR { data } => write!(f, "ANDI #0x{data:04X} -> SR"),
            Opcode::ABCD {
                rx,
                ry,
                predecrement,
            } => {
                if *predecrement {
                    write!(f, "ABCD.B -(A{}), -(A{})", rx, ry)
                } else {
                    write!(f, "ABCD.B D{}, D{}", rx, ry)
                }
            }
            Opcode::ANDI { size, ea, data } => {
                write!(
                    f,
                    "ANDI{} #{} -> {}",
                    size.suffix(),
                    format_value(*size, *data),
                    ea
                )
            }
            Opcode::AND {
                reg,
                size,
                ea,
                ea_to_reg,
            } => {
                if *ea_to_reg {
                    write!(f, "AND{} {} -> D{}", size.suffix(), ea, reg)
                } else {
                    write!(f, "AND{} D{} -> {}", size.suffix(), reg, ea)
                }
            }
            Opcode::BCHG { source, ea } => match source {
                BitTestSource::Immediate(bit) => write!(f, "BCHG #{} with {}", bit, ea),
                BitTestSource::Register(reg) => write!(f, "BCHG D{} with {}", reg, ea),
            },
            Opcode::ADDI { data, size, ea } => {
                write!(
                    f,
                    "ADDI{} #{} -> {}",
                    size.suffix(),
                    format_value(*size, *data),
                    ea
                )
            }
            Opcode::SUBI { data, size, ea } => {
                write!(
                    f,
                    "SUBI{} #{} -> {}",
                    size.suffix(),
                    format_value(*size, *data),
                    ea
                )
            }
            Opcode::ADDA { reg, size, ea } => {
                write!(f, "ADDA{} {} -> A{}", size.suffix(), ea, reg)
            }
            Opcode::ADDR {
                reg,
                size,
                ea,
                ea_to_reg,
            } => {
                if *ea_to_reg {
                    write!(f, "ADD{} {} -> D{}", size.suffix(), ea, reg)
                } else {
                    write!(f, "ADD{} D{} -> {}", size.suffix(), reg, ea)
                }
            }
            Opcode::BRA { condition, disp } => {
                write!(f, "{} {}", branch_name(*condition), disp)
            }
            Opcode::BSR { disp } => write!(f, "BSR {}", disp),
            Opcode::BCLR { source, ea } => match source {
                BitTestSource::Immediate(bit) => write!(f, "BCLR #{} with {}", bit, ea),
                BitTestSource::Register(reg) => write!(f, "BCLR D{} with {}", reg, ea),
            },
            Opcode::BSET { source, ea } => match source {
                BitTestSource::Immediate(bit) => write!(f, "BSET #{} with {}", bit, ea),
                BitTestSource::Register(reg) => write!(f, "BSET D{} with {}", reg, ea),
            },
            Opcode::BTST { source, ea } => match source {
                BitTestSource::Immediate(bit) => write!(f, "BTST #{} with {}", bit, ea),
                BitTestSource::Register(reg) => write!(f, "BTST D{} with {}", reg, ea),
            },
            Opcode::CLR { ea, .. } => {
                write!(f, "CLR {}", ea)
            }
            Opcode::NEG { ea, size } => write!(f, "NEG{} {}", size.suffix(), ea),
            Opcode::CMP { data, size, ea } => {
                write!(
                    f,
                    "CMPI{} #{} with {}",
                    size.suffix(),
                    format_value(*size, *data),
                    ea
                )
            }
            Opcode::CMPR { reg, size, ea } => {
                write!(f, "CMP{} {} with D{}", size.suffix(), ea, reg)
            }
            Opcode::CMPA { reg, size, ea } => {
                write!(f, "CMPA{} {} with A{}", size.suffix(), ea, reg)
            }
            Opcode::CMPM { ax, ay, size } => {
                write!(f, "CMPM{} (A{})+, (A{})+", size.suffix(), ay, ax)
            }
            Opcode::DBCC {
                condition,
                reg,
                disp,
            } => {
                write!(f, "{} D{}, {}", dbcc_name(*condition), reg, disp)
            }
            Opcode::SCC { condition, ea } => {
                write!(f, "{} {}", scc_name(*condition), ea)
            }
            Opcode::DIVS { reg, ea, size } => {
                write!(f, "DIVS{} {} -> D{}", size.suffix(), ea, reg)
            }
            Opcode::DIVU { reg, ea, size } => {
                write!(f, "DIVU{} {} -> D{}", size.suffix(), ea, reg)
            }
            Opcode::EORI { size, ea, data } => {
                write!(
                    f,
                    "EORI{} #{} -> {}",
                    size.suffix(),
                    format_value(*size, *data),
                    ea
                )
            }
            Opcode::EOR { reg, size, ea } => write!(f, "EOR{} D{} -> {}", size.suffix(), reg, ea),
            Opcode::EORItoSR { data } => write!(f, "EORI #0x{data:04X} -> SR"),
            Opcode::EXG { rx, ry, kind } => match kind {
                ExgKind::DataData => write!(f, "EXG D{}, D{}", rx, ry),
                ExgKind::AddrAddr => write!(f, "EXG A{}, A{}", rx, ry),
                ExgKind::DataAddr => write!(f, "EXG D{}, A{}", rx, ry),
            },
            Opcode::EXT { opmode, reg } => {
                write!(
                    f,
                    "EXT{} D{}",
                    if *opmode == 0b010 { ".W" } else { ".L" },
                    reg
                )
            }
            Opcode::JMP { ea, .. } => {
                write!(f, "JMP {}", ea)
            }
            Opcode::JSR { ea, .. } => {
                write!(f, "JSR {}", ea)
            }
            Opcode::LEA { ea, reg, .. } => write!(f, "LEA {} -> A{}", ea, reg),
            Opcode::LINK { reg, word } => write!(f, "LINK A{} #{}", reg, word),
            Opcode::ASL { ea } => write!(f, "ASL.W {}", ea),
            Opcode::ASLReg { reg, size, count } => {
                write!(
                    f,
                    "ASL{} {} -> D{}",
                    size.suffix(),
                    format_shift_count(*count),
                    reg
                )
            }
            Opcode::ASR { reg, size, count } => {
                write!(
                    f,
                    "ASR{} {} -> D{}",
                    size.suffix(),
                    format_shift_count(*count),
                    reg
                )
            }
            Opcode::ASRM { ea } => write!(f, "ASR.W {}", ea),
            Opcode::LSL { ea } => write!(f, "LSL.W {}", ea),
            Opcode::LSLReg { reg, size, count } => {
                write!(
                    f,
                    "LSL{} {} -> D{}",
                    size.suffix(),
                    format_shift_count(*count),
                    reg
                )
            }
            Opcode::LSR { reg, size, count } => {
                write!(
                    f,
                    "LSR{} {} -> D{}",
                    size.suffix(),
                    format_shift_count(*count),
                    reg
                )
            }
            Opcode::LSRM { ea } => write!(f, "LSR.W {}", ea),
            Opcode::MOVE { size, dst, src } => {
                write!(f, "MOVE{} {} -> {}", size.suffix(), src, dst)
            }
            Opcode::MOVEUSP { reg, an_to_usp } => {
                if *an_to_usp {
                    write!(f, "MOVE A{} -> USP", reg)
                } else {
                    write!(f, "MOVE USP -> A{}", reg)
                }
            }
            Opcode::MOVEFROMSR { ea } => write!(f, "MOVE.W SR -> {}", ea),
            Opcode::MOVETOSR { ea } => write!(f, "MOVE.W {} -> SR", ea),
            Opcode::MOVEM {
                size,
                ea,
                reg_mask,
                mem_to_regs,
            } => {
                let regs = format_movem_reg_list(*reg_mask);
                if *mem_to_regs {
                    write!(f, "MOVEM{} {} -> {}", size.suffix(), ea, regs)
                } else {
                    write!(f, "MOVEM{} {} -> {}", size.suffix(), regs, ea)
                }
            }
            Opcode::MOVEQ { reg, data } => write!(f, "MOVEQ #{} -> D{}", data, reg),
            Opcode::MULS { reg, ea } => write!(f, "MULS.W {} -> D{}", ea, reg),
            Opcode::MULU { reg, ea } => write!(f, "MULU.W {} -> D{}", ea, reg),
            Opcode::NOP => write!(f, "NOP"),
            Opcode::NOT { ea, size } => write!(f, "NOT{} {}", size.suffix(), ea),
            Opcode::OR {
                reg,
                size,
                ea,
                ea_to_reg,
            } => {
                if *ea_to_reg {
                    write!(f, "OR{} {} -> D{}", size.suffix(), ea, reg)
                } else {
                    write!(f, "OR{} D{} -> {}", size.suffix(), reg, ea)
                }
            }
            Opcode::ORI { size, ea, data } => {
                write!(
                    f,
                    "ORI{} #{} -> {}",
                    size.suffix(),
                    format_value(*size, *data),
                    ea
                )
            }
            Opcode::ORItoSR { data } => write!(f, "ORI #0x{data:04X} -> SR"),
            Opcode::ROLReg { reg, size, count } => {
                write!(
                    f,
                    "ROL{} {} -> D{}",
                    size.suffix(),
                    format_shift_count(*count),
                    reg
                )
            }
            Opcode::RORReg { reg, size, count } => {
                write!(
                    f,
                    "ROR{} {} -> D{}",
                    size.suffix(),
                    format_shift_count(*count),
                    reg
                )
            }
            Opcode::ROXLReg { reg, size, count } => {
                write!(
                    f,
                    "ROXL{} {} -> D{}",
                    size.suffix(),
                    format_shift_count(*count),
                    reg
                )
            }
            Opcode::ROXRReg { reg, size, count } => {
                write!(
                    f,
                    "ROXR{} {} -> D{}",
                    size.suffix(),
                    format_shift_count(*count),
                    reg
                )
            }
            Opcode::PEA { ea, .. } => write!(f, "PEA {}", ea),
            Opcode::RESET => write!(f, "RESET"),
            Opcode::RTE => write!(f, "RTE"),
            Opcode::RTS => write!(f, "RTS"),
            Opcode::STOP { imm } => write!(f, "STOP {}", format_sr(*imm)),
            Opcode::SUB { data, size, ea } => {
                write!(f, "SUBQ{} #{} -> {}", size.suffix(), data, ea)
            }
            Opcode::SUBR {
                reg,
                size,
                ea,
                ea_to_reg,
            } => {
                if *ea_to_reg {
                    write!(f, "SUB{} {} -> D{}", size.suffix(), ea, reg)
                } else {
                    write!(f, "SUB{} D{} -> {}", size.suffix(), reg, ea)
                }
            }
            Opcode::SUBA { reg, size, ea } => {
                write!(f, "SUBA{} {} -> A{}", size.suffix(), ea, reg)
            }
            Opcode::SWAP { reg } => {
                write!(f, "SWAP {}", reg)
            }
            Opcode::TRAP { vector } => write!(f, "TRAP #{}", vector),
            Opcode::TST { size, ea } => write!(f, "TST{} {}", size.suffix(), ea),
            Opcode::UNLK { reg } => write!(f, "UNLK A{}", reg),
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
    if let Some(i) = instructions::or::try_decode(ctx)? {return Ok(i);}  
    if let Some(i) = instructions::cmp::try_decode(ctx)? {return Ok(i);}  
    if let Some(i) = instructions::nop_stop::try_decode(ctx)? {return Ok(i);}    
    if let Some(i) = instructions::test::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::jump::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::rts::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::lea::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::link::try_decode(ctx)? {return Ok(i);}  
    if let Some(i) = instructions::pea::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::ext::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::shift::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::clr::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::swap::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::div_mul::try_decode(ctx)? {return Ok(i);}
    if let Some(i) = instructions::movem::try_decode(ctx)? {return Ok(i);}

    // MOVE is silly, so we parse it last
    if let Some(i) = instructions::mov::try_decode(ctx)? {return Ok(i);}  


    Ok(Instruction { raw: ctx.opword, opcode: Opcode::Unknown(ctx.opword) })

}

fn format_movem_reg_list(mask: u16) -> String {
    let mut regs = Vec::new();

    for idx in 0..16u8 {
        if (mask & (1u16 << idx)) == 0 {
            continue;
        }

        if idx < 8 {
            regs.push(format!("D{}", idx));
        } else {
            regs.push(format!("A{}", idx - 8));
        }
    }

    if regs.is_empty() {
        "<none>".to_string()
    } else {
        regs.join("/")
    }
}

#[inline(always)]
pub fn bits(value: u16, hi: u8, lo: u8) -> u16 {
    (value >> lo) & ((1u16 << (hi - lo + 1)) - 1)
}

pub fn format_value(size: EaSize, value: u32) -> String {
    format!(
        "0x{:0width$X}",
        value & size.mask(),
        width = size.hex_digits()
    )
}

pub fn format_ccr(sr: u16) -> String {
    format!(
        "X={} N={} Z={} V={} C={}",
        bit(sr, 4),
        bit(sr, 3),
        bit(sr, 2),
        bit(sr, 1),
        bit(sr, 0),
    )
}

pub fn format_sr(sr: u16) -> String {
    format!(
        "0x{sr:04X} [T={} S={} I={} {}]",
        bit(sr, 15),
        bit(sr, 13),
        (sr >> 8) & 0b111,
        format_ccr(sr),
    )
}

fn bit(value: u16, shift: u8) -> u8 {
    ((value >> shift) & 1) as u8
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

fn format_shift_count(count: ShiftCountSource) -> String {
    match count {
        ShiftCountSource::Immediate(value) => format!("#{value}"),
        ShiftCountSource::Register(reg) => format!("D{reg}"),
    }
}
