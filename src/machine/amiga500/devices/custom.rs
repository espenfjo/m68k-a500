use crate::{bus::BusError, machine::amiga500::devices::paula::SerialDevice};

/// OCS/ECS custom chip register block, mapped at 0xDFF000–0xDFF1FE.
/// Offsets below are byte offsets from 0xDFF000.
///
/// Access key used in comments:
///   R  = read-only   W  = write-only   ER = early-read dummy
///   S  = strobe (access has side-effect, no stored state)
///   *  = present in that chip set (OCS / ECS / AGA)

// ── repeated groups ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct AudioChannel {
    pub lch: u16, // AUDnLCH  W  location ptr high
    pub lcl: u16, // AUDnLCL  W  location ptr low
    pub len: u16, // AUDnLEN  W  length
    pub per: u16, // AUDnPER  W  period
    pub vol: u16, // AUDnVOL  W  volume
    pub dat: u16, // AUDnDAT  W  data
}

#[derive(Debug, Clone, Default)]
pub struct Sprite {
    pub pth: u16,  // SPRnPTH   W  pointer high
    pub ptl: u16,  // SPRnPTL   W  pointer low
    pub pos: u16,  // SPRnPOS   W  vert/horiz start
    pub ctl: u16,  // SPRnCTL   W  position & control
    pub data: u16, // SPRnDATA  W  image data A
    pub datb: u16, // SPRnDATB  W  image data B
}

#[derive(Debug, Default)]
pub struct CustomRegs {
    // ── DMA / beam ───────────────────────────────────────────────────────────
    pub dmacon: u16, // DFF096 W   → read back via DMACONR DFF002
    pub vposr: u16,  // DFF004 R   vert most-sig bits + frame flop
    pub vhposr: u16, // DFF006 R   vert+horiz beam pos
    pub vposw: u16,  // DFF02A W
    pub vhposw: u16, // DFF02C W

    // ── interrupts ───────────────────────────────────────────────────────────
    pub intena: u16, // DFF09A W   → read back via INTENAR DFF01C
    pub intreq: u16, // DFF09C W   → read back via INTREQR DFF01E

    // ── audio/disk control ───────────────────────────────────────────────────
    pub adkcon: u16, // DFF09E W   → read back via ADKCONR DFF010

    // ── joystick / mouse ─────────────────────────────────────────────────────
    pub joy0dat: u16, // DFF00A R
    pub joy1dat: u16, // DFF00C R
    pub clxdat: u16,  // DFF00E R   collision (read-and-clear)
    pub clxcon: u16,  // DFF098 W
    pub clxcon2: u16, // DFF10E W   AGA

    // ── pot / serial ─────────────────────────────────────────────────────────
    pub pot0dat: u16, // DFF012 R
    pub pot1dat: u16, // DFF014 R
    pub potinp: u16,  // DFF016 R
    pub potgo: u16,   // DFF034 W
    pub joytest: u16, // DFF036 W
    // pub serdatr: u16, // DFF018 R Handled by the Serial device
    // pub serdat: u16,  // DFF030 W Handled by the Serial device
    pub serper: u16, // DFF032 W

    // ── disk ─────────────────────────────────────────────────────────────────
    pub dskbytr: u16, // DFF01A R
    pub dskpth: u16,  // DFF020 W
    pub dskptl: u16,  // DFF022 W
    pub dsklen: u16,  // DFF024 W
    pub dskdat: u16,  // DFF026 W
    pub dsksync: u16, // DFF07E W
    pub refptr: u16,  // DFF028 W   refresh pointer

    // ── copper ───────────────────────────────────────────────────────────────
    pub copcon: u16,  // DFF02E W
    pub cop1lch: u16, // DFF080 W
    pub cop1lcl: u16, // DFF082 W
    pub cop2lch: u16, // DFF084 W
    pub cop2lcl: u16, // DFF086 W

    // ── blitter ──────────────────────────────────────────────────────────────
    pub bltcon0: u16,  // DFF040 W
    pub bltcon1: u16,  // DFF042 W
    pub bltafwm: u16,  // DFF044 W   first-word mask source A
    pub bltalwm: u16,  // DFF046 W   last-word mask source A
    pub bltcpth: u16,  // DFF048 W
    pub bltcptl: u16,  // DFF04A W
    pub bltbpth: u16,  // DFF04C W
    pub bltbptl: u16,  // DFF04E W
    pub bltapth: u16,  // DFF050 W
    pub bltaptl: u16,  // DFF052 W
    pub bltdpth: u16,  // DFF054 W
    pub bltdptl: u16,  // DFF056 W
    pub bltsize: u16,  // DFF058 W   start + size (OCS)
    pub bltcon0l: u16, // DFF05A W   lower 8 bits of BLTCON0 (ECS/AGA)
    pub bltsizv: u16,  // DFF05C W   V size 15-bit (ECS/AGA)
    pub bltsizh: u16,  // DFF05E W   H size + start (ECS/AGA)
    pub bltcmod: u16,  // DFF060 W
    pub bltbmod: u16,  // DFF062 W
    pub bltamod: u16,  // DFF064 W
    pub bltdmod: u16,  // DFF066 W
    pub bltcdat: u16,  // DFF070 W
    pub bltbdat: u16,  // DFF072 W
    pub bltadat: u16,  // DFF074 W

    // ── display window / fetch ────────────────────────────────────────────────
    pub diwstrt: u16, // DFF08E W
    pub diwstop: u16, // DFF090 W
    pub ddfstrt: u16, // DFF092 W
    pub ddfstop: u16, // DFF094 W

    // ── bitplanes ─────────────────────────────────────────────────────────────
    /// BPL1PTH–BPL8PTH  (index 0 = BPL1, …, 7 = BPL8)
    pub bplpth: [u16; 8], // DFF0E0/E4/E8/EC/F0/F4/F8/FC  W
    /// BPL1PTL–BPL8PTL
    pub bplptl: [u16; 8], // DFF0E2/E6/EA/EE/F2/F6/FA/FE  W
    pub bplcon0: u16, // DFF100 W
    pub bplcon1: u16, // DFF102 W
    pub bplcon2: u16, // DFF104 W
    pub bplcon3: u16, // DFF106 W
    pub bpl1mod: u16, // DFF108 W   odd-plane modulo
    pub bpl2mod: u16, // DFF10A W   even-plane modulo
    pub bplcon4: u16, // DFF10C W   AGA
    /// BPL1DAT–BPL8DAT  (index 0 = BPL1)
    pub bpldat: [u16; 8], // DFF110–DFF11E  W

    // ── sprites ───────────────────────────────────────────────────────────────
    pub spr: [Sprite; 8], // DFF120–DFF17E

    // ── colour palette ────────────────────────────────────────────────────────
    pub color: [u16; 32], // DFF180–DFF1BE  W

    // ── ECS beam-control ──────────────────────────────────────────────────────
    pub beamcon0: u16, // DFF1DC W   OCS compatible (SHRES/UHRES/PAL)
    pub htotal: u16,   // DFF1C0 W   ECS
    pub hsstop: u16,   // DFF1C2 W   ECS
    pub hbstrt: u16,   // DFF1C4 W   ECS
    pub hbstop: u16,   // DFF1C6 W   ECS
    pub vtotal: u16,   // DFF1C8 W   ECS
    pub vsstop: u16,   // DFF1CA W   ECS
    pub vbstrt: u16,   // DFF1CC W   ECS
    pub vbstop: u16,   // DFF1CE W   ECS
    pub hsstrt: u16,   // DFF1DE W   ECS
    pub vsstrt: u16,   // DFF1E0 W   ECS
    pub hcenter: u16,  // DFF1E2 W   ECS
    pub diwhigh: u16,  // DFF1E4 W   ECS

    // ── ECS/AGA UHRES ─────────────────────────────────────────────────────────
    pub sprhdat: u16,  // DFF078 W   ECS/AGA
    pub bplhdat: u16,  // DFF07A W   ECS/AGA
    pub deniseid: u16, // DFF07C R   ECS/AGA
    pub sprhstrt: u16, // DFF1D0 W   ECS/AGA
    pub sprhstop: u16, // DFF1D2 W   ECS/AGA
    pub bplhstrt: u16, // DFF1D4 W   ECS/AGA
    pub bplhstop: u16, // DFF1D6 W   ECS/AGA
    pub hhposw: u16,   // DFF1D8 W   ECS/AGA
    pub hhposr: u16,   // DFF1DA R   ECS/AGA
    pub bplhmod: u16,  // DFF1E6 W   ECS/AGA
    pub sprhpth: u16,  // DFF1E8 W   ECS/AGA
    pub sprhptl: u16,  // DFF1EA W   ECS/AGA
    pub bplhpth: u16,  // DFF1EC W   ECS/AGA
    pub bplhptl: u16,  // DFF1EE W   ECS/AGA

    // ── AGA ───────────────────────────────────────────────────────────────────
    pub fmode: u16, // DFF1FC W   AGA fetch mode

    // ── audio channels ────────────────────────────────────────────────────────
    pub aud: [AudioChannel; 4], // DFF0A0–DFF0DA
}
#[derive(Debug)]
pub struct Custom {
    pub regs: CustomRegs,
    pub serialdevice: SerialDevice,
}
impl Custom {
    pub fn new(serialdevice: SerialDevice) -> Self {
        Self {
            regs: CustomRegs::default(),
            serialdevice,
        }
    }

    pub fn power_on(&mut self) {
        self.regs = CustomRegs::default();
        self.serialdevice.power_on_state();
    }

    pub fn warm_reset(&mut self) {
        self.regs = CustomRegs::default();
        self.serialdevice.warm_reset_state();
    }

    fn write_intena(&mut self, value: u16) {
        let mask = value & 0x7fff;
        if (value & 0x8000) != 0 {
            self.regs.intena |= mask;
        } else {
            self.regs.intena &= !mask;
        }
    }
    fn write_intreq(&mut self, value: u16) {
        let mask = value & 0x7fff;
        if (value & 0x8000) != 0 {
            self.regs.intreq |= mask;
        } else {
            self.regs.intreq &= !mask;
        }

        // Minimal bring-up stub: Kickstart expects a keyboard power-up byte in
        // SERDATR very early. Once it acknowledges the serial interrupt, drop
        // back to an idle transmitter/no-data state.
        if (mask & 0x0800) != 0 {
            self.serialdevice.ack_rx();
        }
    }

    fn write_dmacon(&mut self, value: u16) {
        let mask = value & 0x7fff;
        if (value & 0x8000) != 0 {
            self.regs.dmacon |= mask;
        } else {
            self.regs.dmacon &= !mask;
        }
    }
    fn write_bplcon0(&mut self, value: u16) {
        if value == 0 {
            // Clear lower 5 bits of bplcon3
            let mask = 0b1_1111;
            self.regs.bplcon3 = (self.regs.bplcon3 & !mask) | 0 & mask;
        }
        self.regs.bplcon0 = value;
    }

    pub fn read_word(&self, addr: u32) -> Result<u16, BusError> {
        let val = match addr & 0xFFFF {
            0xF004 => self.regs.vposr,
            0xF006 => self.regs.vhposr,
            0xF01C => self.regs.intena,
            0xF01E => self.regs.intreq,
            0xF002 => self.regs.dmacon,
            0xF018 => self.serialdevice.read_serdatr(),
            _ => {
                return Err(BusError::UnmappedRead { addr, size: 2 });
            }
        };
        Ok(val)
    }
    pub fn write_word(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        match addr & 0xFFFF {
            0xF024 => self.regs.dsklen = value,
            0xF030 => self.serialdevice.write_serdat(value),
            0xF032 => self.regs.serper = value,
            0xF040 => self.regs.bltcon0 = value,
            0xF042 => self.regs.bltcon1 = value,
            0xF058 => self.regs.bltsize = value,
            0xF080 => self.regs.cop1lch = value,

            0xF082 => self.regs.cop1lcl = value,
            0xF084 => self.regs.cop2lch = value,
            0xF086 => self.regs.cop2lcl = value,
            0xF096 => self.write_dmacon(value),

            0xF09A => self.write_intena(value),
            0xF09C => self.write_intreq(value),
            0xF100 => self.write_bplcon0(value),
            0xF102 => self.regs.bplcon1 = value,
            0xF104 => self.regs.bplcon2 = value,
            0xF106 => self.regs.bplcon3 = value,
            0xF110 => self.regs.bpldat[0] = value,
            0xF112 => self.regs.bpldat[1] = value,
            0xF114 => self.regs.bpldat[2] = value,
            0xF116 => self.regs.bpldat[3] = value,
            0xF118 => self.regs.bpldat[4] = value,
            0xF11A => self.regs.bpldat[5] = value,
            0xF11C => self.regs.bpldat[6] = value,
            0xF11E => self.regs.bpldat[7] = value,
            0xF140 => self.regs.spr[0].pos = value,
            0xF142 => self.regs.spr[0].ctl = value,
            0xF148 => self.regs.spr[1].pos = value,
            0xF14A => self.regs.spr[1].ctl = value,
            0xF150 => self.regs.spr[2].pos = value,
            0xF152 => self.regs.spr[2].ctl = value,

            0xF158 => self.regs.spr[3].pos = value,
            0xF15A => self.regs.spr[3].ctl = value,
            0xF160 => self.regs.spr[4].pos = value,
            0xF162 => self.regs.spr[4].ctl = value,

            0xF168 => self.regs.spr[5].pos = value,
            0xF16A => self.regs.spr[5].ctl = value,
            0xF170 => self.regs.spr[6].pos = value,
            0xF172 => self.regs.spr[6].ctl = value,
            0xF178 => self.regs.spr[7].pos = value,
            0xF17A => self.regs.spr[7].ctl = value,

            0xF180 => self.regs.color[0] = value,
            0xF182 => self.regs.color[1] = value,
            0xF184 => self.regs.color[2] = value,
            0xF186 => self.regs.color[3] = value,
            0xF188 => self.regs.color[4] = value,
            0xF18A => self.regs.color[5] = value,
            0xF18C => self.regs.color[6] = value,
            0xF18E => self.regs.color[7] = value,
            0xF190 => self.regs.color[8] = value,
            0xF192 => self.regs.color[9] = value,
            0xF194 => self.regs.color[10] = value,
            0xF196 => self.regs.color[11] = value,
            0xF198 => self.regs.color[12] = value,
            0xF19A => self.regs.color[13] = value,
            0xF19C => self.regs.color[14] = value,
            0xF19E => self.regs.color[15] = value,

            _ => {
                return Err(BusError::UnmappedWrite {
                    addr,
                    size: 2,
                    value: value as u32,
                });
            }
        }
        Ok(())
    }

    pub fn write_long(&mut self, addr: u32, value: u32) -> Result<(), BusError> {
        let lo = (value & 0xFFFF) as u16;
        let hi = (value >> 16) as u16;
        self.write_word(addr, hi)?;
        self.write_word(addr + 2, lo)
    }

    pub fn read_long(&self, addr: u32) -> Result<u32, BusError> {
        let hi = self.read_word(addr)?;
        let lo = self.read_word(addr + 2)?;
        Ok(((hi as u32) << 16) | (lo as u32))
    }
}
