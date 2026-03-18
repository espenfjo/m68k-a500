use tracing::info;

use crate::{Cpu68000, CpuError, StepResult, bus::Bus};

#[derive(Debug, Clone, Copy)]
pub enum Exception {
    IllegalInstruction,
    PrivilegeViolation,
    LineAEmulator,
    LineFEmulator,
    Trap(u8),
}

impl Exception {
    pub fn vector_number(self) -> u8 {
        match self {
            Exception::IllegalInstruction => 4,
            Exception::PrivilegeViolation => 8,
            Exception::LineAEmulator => 10,
            Exception::LineFEmulator => 11,
            Exception::Trap(vector) => 32 + vector,
        }
    }
}

impl Cpu68000 {
    fn raise_exception_inner<B: Bus>(
        &mut self,
        bus: &mut B,
        exc: Exception,
        stacked_pc: u32,
        log_pc: u32,
    ) -> Result<StepResult, CpuError> {
        let pc_instr = bus.read_word(log_pc).unwrap_or(0);
        info!("Exception raised pc=0x{log_pc:04X} (pc)=0x{pc_instr:04X} exc={exc:?}");

        let old_sr = self.sr;
        self.set_s(true);
        self.set_t(false);

        self.a[7] = self.a[7].wrapping_sub(4);
        bus.write_long(self.a[7], stacked_pc)?;
        self.a[7] = self.a[7].wrapping_sub(2);
        bus.write_word(self.a[7], old_sr)?;
        self.pc = bus.read_long((exc.vector_number() as u32) * 4)?;
        let new_pc = bus.read_word(self.pc).unwrap_or(0);
        info!(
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
}
