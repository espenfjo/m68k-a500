use std::cell::Cell;

use thiserror::Error;

pub struct Cia {
    pra: u8,
    prb: u8,
    ddra: u8,
    ddrb: u8,
    ta: CiaTimer,
    tb: CiaTimer,
    tod: u32,
    alarm: u32,
    alarm_armed: bool,
    tod_unused: u8,
    sdr_rx: Cell<u8>,
    sdr_rx_full: Cell<bool>,
    sdr_tx: u8,
    icr_flags: Cell<u8>,
    icr_mask: u8,
    irq_pending: Cell<bool>,
    cra: u8,
    crb: u8,
    eclock_accum: u64,
    tod_ticks_with_eclock: bool,
}

#[derive(Debug, Copy, Error, Clone)]
pub enum CiaError {
    #[error("CIA register 0x{0:01X} is reserved and not in use")]
    Reserved(u8),
    #[error("Register is invalid 0x{0:04X}")]
    InvalidRegister(u8),
    #[error("CIA address is invalid 0x{0:04X}")]
    InvalidAddress(u32),
}

#[derive(Default)]
struct CiaTimer {
    latch: u16,
    counter: u16,
    running: bool,
    one_shot: bool,
}

impl Default for Cia {
    fn default() -> Self {
        Self {
            pra: 0,
            prb: 0,
            ddra: 0,
            ddrb: 0,
            ta: CiaTimer::default(),
            tb: CiaTimer::default(),
            tod: 0,
            alarm: 0,
            alarm_armed: false,
            tod_unused: 0,
            sdr_rx: Cell::new(0),
            sdr_rx_full: Cell::new(false),
            sdr_tx: 0,
            icr_flags: Cell::new(0),
            icr_mask: 0,
            irq_pending: Cell::new(false),
            cra: 0,
            crb: 0,
            eclock_accum: 0,
            tod_ticks_with_eclock: true,
        }
    }
}

impl Cia {
    pub fn set_tod_eclock_enabled(&mut self, enabled: bool) {
        self.tod_ticks_with_eclock = enabled;
    }

    fn set_icr_flag(&mut self, flag: u8) {
        self.icr_flags.set(self.icr_flags.get() | flag);
        if (self.icr_mask & flag) != 0 {
            self.irq_pending.set(true);
        }
    }

    pub fn interrupt_pending(&self) -> bool {
        self.irq_pending.get()
    }

    pub fn inject_serial_byte(&mut self, value: u8) -> bool {
        if self.sdr_rx_full.get() {
            return false;
        }

        self.sdr_rx.set(value);
        self.sdr_rx_full.set(true);
        self.set_icr_flag(1 << 3);
        true
    }

    pub fn acknowledge_interrupt(&mut self) {
        self.irq_pending.set(false);
    }

    pub fn advance_cycles(&mut self, delta: u64) {
        self.eclock_accum += delta;
        while self.eclock_accum >= 10 {
            if self.tod_ticks_with_eclock {
                self.tick_tod();
            }
            self.eclock_accum -= 10;
            self.tick_eclock();
        }
    }

    pub fn tick_tod(&mut self) {
        self.tod = (self.tod.wrapping_add(1)) & 0x00FF_FFFF;
        if self.alarm_armed && self.tod == self.alarm {
            self.set_icr_flag(1 << 2);
        }
    }
    pub fn tick_eclock(&mut self) {
        if self.ta.running {
            let (value, overflow) = self.ta.counter.overflowing_sub(1);
            self.ta.counter = value;

            if overflow {
                self.set_icr_flag(1 << 0);
                self.ta.counter = self.ta.latch;
                if self.ta.one_shot {
                    self.ta.running = false;
                    self.cra &= !0x01;
                }
            }
        }
        if self.tb.running {
            let (value, overflow) = self.tb.counter.overflowing_sub(1);
            self.tb.counter = value;
            if overflow {
                self.set_icr_flag(1 << 1);
                self.tb.counter = self.tb.latch;
                if self.tb.one_shot {
                    self.tb.running = false;
                    self.crb &= !0x01;
                }
            }
        }
    }
    fn write_cra(&mut self, value: u8) {
        self.cra = value & !0x10;
        self.ta.running = (value & 0x01) != 0;
        self.ta.one_shot = (value & 0x08) != 0;

        if (value & 0x10) != 0 {
            self.ta.counter = self.ta.latch;
        }
    }
    fn write_crb(&mut self, value: u8) {
        self.crb = value & !0x10;
        self.tb.running = (value & 0x01) != 0;
        self.tb.one_shot = (value & 0x08) != 0;

        if (value & 0x10) != 0 {
            self.tb.counter = self.tb.latch;
        }
    }

    pub fn decode_register(addr: u32) -> u8 {
        (addr >> 8 & 0xf) as u8
    }

    fn read_tod_byte(&self, reg: u8) -> u8 {
        match reg {
            0x8 => self.tod as u8,
            0x9 => (self.tod >> 8) as u8,
            0xA => (self.tod >> 16) as u8,
            _ => unreachable!(),
        }
    }

    fn write_tod_selected_byte(&mut self, reg: u8, value: u8) {
        let writing_alarm = (self.crb & 0x80) != 0;
        let target = if writing_alarm {
            &mut self.alarm
        } else {
            &mut self.tod
        };

        match reg {
            0x8 => *target = (*target & 0x00FF_FF00) | value as u32,
            0x9 => *target = (*target & 0x00FF_00FF) | ((value as u32) << 8),
            0xA => *target = (*target & 0x0000_FFFF) | ((value as u32) << 16),
            _ => unreachable!(),
        }
        *target &= 0x00FF_FFFF;
        if writing_alarm {
            self.alarm_armed = true;
        }
    }

    fn write_timer_high(timer: &mut CiaTimer, control: &mut u8, value: u8) {
        timer.latch = (timer.latch & 0x00FF) | (value as u16) << 8;

        if (*control & 0x08) != 0 {
            // In one-shot mode, writing the high byte transfers the latch to
            // the counter and initiates counting regardless of START.
            timer.counter = timer.latch;
            timer.running = true;
            *control |= 0x01;
        } else if !timer.running {
            timer.counter = timer.latch;
        }
    }

    pub fn read_reg(&self, reg: u8) -> Result<u8, CiaError> {
        let b = match reg {
            0x0 => self.pra,
            0x1 => self.prb,
            0x2 => self.ddra,
            0x3 => self.ddrb,
            0x4 => self.ta.counter as u8,
            0x5 => (self.ta.counter >> 8) as u8,
            0x6 => self.tb.counter as u8,
            0x7 => (self.tb.counter >> 8) as u8,
            0x8..=0xA => self.read_tod_byte(reg),
            // On the Amiga memory map this register is treated as unused.
            // Keep it readable/writable as an inert latched byte so software
            // probing it does not fault.
            0xB => self.tod_unused,
            0xC => {
                if self.sdr_rx_full.get() {
                    let value = self.sdr_rx.get();
                    self.sdr_rx_full.set(false);
                    self.sdr_rx.set(0);
                    value
                } else {
                    0
                }
            }
            0xD => {
                let value = self.icr_flags.get() | if self.irq_pending.get() { 0x80 } else { 0 };
                self.icr_flags.set(0);
                self.irq_pending.set(false);
                value
            }
            0xE => self.cra,
            0xF => self.crb,
            _ => return Err(CiaError::InvalidRegister(reg)),
        };
        Ok(b)
    }

    pub fn write_reg(&mut self, reg: u8, value: u8) -> Result<(), CiaError> {
        match reg {
            0x0 => self.pra = value,
            0x1 => self.prb = value,
            0x2 => self.ddra = value,
            0x3 => self.ddrb = value,
            0x4 => self.ta.latch = (self.ta.latch & 0xFF00) | (value as u16),
            0x5 => Self::write_timer_high(&mut self.ta, &mut self.cra, value),
            0x6 => self.tb.latch = (self.tb.latch & 0xFF00) | (value as u16),
            0x7 => Self::write_timer_high(&mut self.tb, &mut self.crb, value),
            0x8..=0xA => self.write_tod_selected_byte(reg, value),
            0xB => self.tod_unused = value,
            0xC => self.sdr_tx = value,
            0xD => {
                let mask = value & 0x1F;
                if (value & 0x80) != 0 {
                    self.icr_mask |= mask;
                } else {
                    self.icr_mask &= !mask;
                }
                if (self.icr_flags.get() & self.icr_mask) != 0 {
                    self.irq_pending.set(true);
                }
            }
            0xE => self.write_cra(value),
            0xF => self.write_crb(value),
            _ => return Err(CiaError::InvalidRegister(reg)),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Cia;

    #[test]
    fn tod_register_b_is_readable_and_writable() {
        let mut cia = Cia::default();

        cia.write_reg(0x8, 0x11).unwrap();
        cia.write_reg(0x9, 0x22).unwrap();
        cia.write_reg(0xA, 0x33).unwrap();
        cia.write_reg(0xB, 0x44).unwrap();

        assert_eq!(cia.read_reg(0x8).unwrap(), 0x11);
        assert_eq!(cia.read_reg(0x9).unwrap(), 0x22);
        assert_eq!(cia.read_reg(0xA).unwrap(), 0x33);
        assert_eq!(cia.read_reg(0xB).unwrap(), 0x44);
    }

    #[test]
    fn crb_bit_7_selects_alarm_writes_for_tod_registers() {
        let mut cia = Cia::default();

        cia.write_reg(0x8, 0x11).unwrap();
        cia.write_reg(0x9, 0x22).unwrap();
        cia.write_reg(0xA, 0x33).unwrap();

        cia.write_reg(0xF, 0x80).unwrap();
        cia.write_reg(0x8, 0xAA).unwrap();
        cia.write_reg(0x9, 0xBB).unwrap();
        cia.write_reg(0xA, 0xCC).unwrap();

        assert_eq!(cia.read_reg(0x8).unwrap(), 0x11);
        assert_eq!(cia.read_reg(0x9).unwrap(), 0x22);
        assert_eq!(cia.read_reg(0xA).unwrap(), 0x33);
    }

    #[test]
    fn tod_match_sets_alarm_interrupt_flag() {
        let mut cia = Cia::default();

        cia.write_reg(0xD, 0x84).unwrap();
        cia.write_reg(0xF, 0x80).unwrap();
        cia.write_reg(0x8, 0x03).unwrap();
        cia.write_reg(0x9, 0x00).unwrap();
        cia.write_reg(0xA, 0x00).unwrap();
        cia.write_reg(0xF, 0x00).unwrap();

        cia.tick_tod();
        cia.tick_tod();
        assert!(!cia.interrupt_pending());

        cia.tick_tod();
        assert!(cia.interrupt_pending());
        assert_eq!(cia.read_reg(0xD).unwrap() & 0x04, 0x04);
    }

    #[test]
    fn sdr_write_does_not_clobber_pending_received_byte() {
        let mut cia = Cia::default();

        assert!(cia.inject_serial_byte(0xDF));
        cia.write_reg(0xC, 0x00).unwrap();

        assert_eq!(cia.read_reg(0xC).unwrap(), 0xDF);
    }

    #[test]
    fn sdr_read_clears_received_byte_until_next_injection() {
        let mut cia = Cia::default();

        assert!(cia.inject_serial_byte(0xDF));
        assert_eq!(cia.read_reg(0xC).unwrap(), 0xDF);
        assert_eq!(cia.read_reg(0xC).unwrap(), 0x00);
    }

    #[test]
    fn stopped_timer_loads_counter_when_high_byte_is_written() {
        let mut cia = Cia::default();

        cia.write_reg(0x4, 0xC6).unwrap();
        cia.write_reg(0x5, 0x02).unwrap();

        assert_eq!(cia.read_reg(0x4).unwrap(), 0xC6);
        assert_eq!(cia.read_reg(0x5).unwrap(), 0x02);
    }

    #[test]
    fn load_bit_reloads_counter_but_does_not_stay_set_in_control_register() {
        let mut cia = Cia::default();

        cia.write_reg(0x4, 0x34).unwrap();
        cia.write_reg(0x5, 0x12).unwrap();
        cia.write_reg(0xE, 0x18).unwrap();

        assert_eq!(cia.read_reg(0x4).unwrap(), 0x34);
        assert_eq!(cia.read_reg(0x5).unwrap(), 0x12);
        assert_eq!(cia.read_reg(0xE).unwrap(), 0x08);
    }

    #[test]
    fn timer_a_v2_start_sequence_sets_icr_flag() {
        let mut cia = Cia::default();

        cia.write_reg(0x4, 198).unwrap();
        cia.write_reg(0x5, 2).unwrap();
        cia.write_reg(0xE, 0x18).unwrap();
        cia.write_reg(0xE, 0x09).unwrap();

        cia.advance_cycles(7_200);

        assert_ne!(cia.read_reg(0xD).unwrap() & 0x01, 0);
    }

    #[test]
    fn timer_b_v2_start_sequence_sets_icr_flag() {
        let mut cia = Cia::default();

        cia.write_reg(0x6, 198).unwrap();
        cia.write_reg(0x7, 2).unwrap();
        cia.write_reg(0xF, 0x18).unwrap();
        cia.write_reg(0xF, 0x09).unwrap();

        cia.advance_cycles(7_200);

        assert_ne!(cia.read_reg(0xD).unwrap() & 0x02, 0);
    }

    #[test]
    fn one_shot_timer_a_high_write_starts_counting_without_start_bit() {
        let mut cia = Cia::default();

        cia.write_reg(0xE, 0x08).unwrap();
        cia.write_reg(0x4, 0x05).unwrap();
        cia.write_reg(0x5, 0x00).unwrap();

        assert_eq!(cia.read_reg(0xE).unwrap() & 0x09, 0x09);

        cia.advance_cycles(100);

        assert_ne!(cia.read_reg(0xD).unwrap() & 0x01, 0);
        assert_eq!(cia.read_reg(0xE).unwrap() & 0x01, 0x00);
    }

    #[test]
    fn one_shot_timer_b_high_write_starts_counting_without_start_bit() {
        let mut cia = Cia::default();

        cia.write_reg(0xF, 0x08).unwrap();
        cia.write_reg(0x6, 0x05).unwrap();
        cia.write_reg(0x7, 0x00).unwrap();

        assert_eq!(cia.read_reg(0xF).unwrap() & 0x09, 0x09);

        cia.advance_cycles(100);

        assert_ne!(cia.read_reg(0xD).unwrap() & 0x02, 0);
        assert_eq!(cia.read_reg(0xF).unwrap() & 0x01, 0x00);
    }
}
