use tracing::{debug, info};

use crate::{Cpu68000, CpuError, StepResult, bus::Bus};

#[derive(Debug, Clone, Copy)]
pub enum Exception {
    Interrupt(u8),
    AddressError,
    AccessFault,
    BusError,
    IllegalInstruction,
    PrivilegeViolation,
    LineAEmulator,
    LineFEmulator,
    Trap(u8),
}

impl Exception {
    pub fn vector_number(self) -> u8 {
        match self {
            Exception::Interrupt(level) => 24 + level,
            Exception::BusError => 2,
            Exception::AccessFault => 2,
            Exception::AddressError => 3,
            Exception::IllegalInstruction => 4,
            Exception::PrivilegeViolation => 8,
            Exception::LineAEmulator => 10,
            Exception::LineFEmulator => 11,
            Exception::Trap(vector) => 32 + vector,
        }
    }
}

impl Cpu68000 {
    #[inline(always)]
    fn group0_status_word(
        &self,
        fault_addr: u32,
        is_read: bool,
        is_instruction: bool,
        fc: u8,
    ) -> u16 {
        let addr_low = ((fault_addr & 0x1F) as u16) << 11;
        let rw = (is_read as u16) << 4;
        let instruction_flag = ((!is_instruction) as u16) << 3;
        addr_low | rw | instruction_flag | ((fc as u16) & 0x7)
    }

    fn raise_exception_inner<B: Bus>(
        &mut self,
        bus: &mut B,
        exc: Exception,
        stacked_pc: u32,
        log_pc: u32,
    ) -> Result<StepResult, CpuError> {
        let pc_instr = bus.read_word(log_pc).unwrap_or(0);
        debug!("Exception raised pc=0x{log_pc:04X} (pc)=0x{pc_instr:04X} exc={exc:?}");

        let old_sr = self.sr;
        self.set_s(true);
        self.set_t(false);

        self.a[7] = self.a[7].wrapping_sub(4);
        bus.write_long(self.a[7], stacked_pc)?;
        self.a[7] = self.a[7].wrapping_sub(2);
        bus.write_word(self.a[7], old_sr)?;
        self.pc = bus.read_long((exc.vector_number() as u32) * 4)?;
        let new_pc = bus.read_word(self.pc).unwrap_or(0);
        debug!(
            "Exception {:?} handled. new pc=0x{:04X} (pc)=0x{new_pc:04X}",
            exc, self.pc
        );
        Ok(StepResult::Continue)
    }

    pub fn raise_group0_exception<B: Bus>(
        &mut self,
        bus: &mut B,
        exc: Exception,
        stacked_pc: u32,
        fault_addr: u32,
        ir: u16,
        is_read: bool,
        is_instruction: bool,
        fc: u8,
    ) -> Result<StepResult, CpuError> {
        let pc_instr = bus.read_word(stacked_pc).unwrap_or(0);
        info!(
            "Exception raised pc=0x{stacked_pc:08X} (pc)=0x{pc_instr:04X} exc={exc:?} addr={fault_addr:08X}"
        );

        let old_sr = self.sr;
        self.set_s(true);
        self.set_t(false);

        let status = self.group0_status_word(fault_addr, is_read, is_instruction, fc);

        self.a[7] = self.a[7].wrapping_sub(2);
        bus.write_word(self.a[7], stacked_pc as u16)?;
        self.a[7] = self.a[7].wrapping_sub(2);
        bus.write_word(self.a[7], (stacked_pc >> 16) as u16)?;
        self.a[7] = self.a[7].wrapping_sub(2);
        bus.write_word(self.a[7], old_sr)?;
        self.a[7] = self.a[7].wrapping_sub(2);
        bus.write_word(self.a[7], ir)?;
        self.a[7] = self.a[7].wrapping_sub(2);
        bus.write_word(self.a[7], fault_addr as u16)?;
        self.a[7] = self.a[7].wrapping_sub(2);
        bus.write_word(self.a[7], (fault_addr >> 16) as u16)?;
        self.a[7] = self.a[7].wrapping_sub(2);
        bus.write_word(self.a[7], status)?;

        self.pc = bus.read_long((exc.vector_number() as u32) * 4)?;
        let new_pc = bus.read_word(self.pc).unwrap_or(0);
        debug!(
            "Exception {:?} handled. new pc=0x{:04X} (pc)=0x{new_pc:04X}",
            exc, self.pc
        );
        Ok(StepResult::Continue)
    }

    pub fn raise_exception<B: Bus>(
        &mut self,
        bus: &mut B,
        exc: Exception,
        fault_pc: u32,
    ) -> Result<StepResult, CpuError> {
        self.raise_exception_inner(bus, exc, fault_pc, fault_pc)
    }

    pub fn raise_trap<B: Bus>(
        &mut self,
        bus: &mut B,
        vector: u8,
        trap_pc: u32,
        return_pc: u32,
    ) -> Result<StepResult, CpuError> {
        self.raise_exception_inner(bus, Exception::Trap(vector), return_pc, trap_pc)
    }

    pub fn raise_interrupt<B: Bus>(
        &mut self,
        bus: &mut B,
        level: u8,
        stacked_pc: u32,
    ) -> Result<StepResult, CpuError> {
        //let pc_instr = bus.read_word(stacked_pc).unwrap_or(0);
        //info!("Interrupt level {level} pc=0x{stacked_pc:04X} (pc)=0x{pc_instr:04X}");

        let old_sr = self.sr;
        self.set_s(true);
        self.set_t(false);
        self.set_imask(level);

        self.a[7] = self.a[7].wrapping_sub(4);
        bus.write_long(self.a[7], stacked_pc)?;
        self.a[7] = self.a[7].wrapping_sub(2);
        bus.write_word(self.a[7], old_sr)?;
        self.pc = bus.read_long((Exception::Interrupt(level).vector_number() as u32) * 4)?;
        self.cycles += 44;
        //let _new_pc = bus.read_word(self.pc).unwrap_or(0);
        //info!("Interrupt level {level} handled. new pc=0x{:04X} (pc)=0x{new_pc:04X}", self.pc);
        Ok(StepResult::Continue)
    }
}
