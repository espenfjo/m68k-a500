#[derive(Debug, Default, Clone)]
pub struct Sprite {
    pub pth: u16,  // SPRnPTH   W  pointer high
    pub ptl: u16,  // SPRnPTL   W  pointer low
    pub pos: u16,  // SPRnPOS   W  vert/horiz start
    pub ctl: u16,  // SPRnCTL   W  position & control
    pub data: u16, // SPRnDATA  W  image data A
    pub datb: u16, // SPRnDATB  W  image data B
}

#[derive(Debug, Default, Clone)]
pub struct AgnusState {
    pub vposw: u16,  // DFF02A W
    pub vhposw: u16, // DFF02C W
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
    // ── copper ───────────────────────────────────────────────────────────────
    pub copcon: u16,  // DFF02E W
    pub cop1lch: u16, // DFF080 W
    pub cop1lcl: u16, // DFF082 W
    pub cop2lch: u16, // DFF084 W
    pub cop2lcl: u16, // DFF086 W

    // ── sprites ───────────────────────────────────────────────────────────────
    pub spr: [Sprite; 8], // DFF120–DFF17E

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

    // ── display window / fetch ────────────────────────────────────────────────
    pub diwstrt: u16, // DFF08E W
    pub diwstop: u16, // DFF090 W
    pub ddfstrt: u16, // DFF092 W
    pub ddfstop: u16, // DFF094 W

    pub bpl1mod: u16, // DFF108 W   odd-plane modulo
    pub bpl2mod: u16, // DFF10A W   even-plane modulo
    /// BPL1PTH–BPL8PTH  (index 0 = BPL1, …, 7 = BPL8)
    pub bplpth: [u16; 8], // DFF0E0/E4/E8/EC/F0/F4/F8/FC  W
    /// BPL1PTL–BPL8PTL
    pub bplptl: [u16; 8], // DFF0E2/E6/EA/EE/F2/F6/FA/FE  W

    pub beam_v: u16,
    pub beam_h: u16,
    pub frame_odd: bool,
    pub cycle_accum: u64,
}

#[derive(Debug, Default, Copy, Clone)]
pub struct VideoAdvance {
    pub lines_elapsed: u32,
    pub frames_elapsed: u32,
}

const PAL_TOTAL_LINES: u16 = 312;
const PAL_COLOR_CLOCKS_PER_LINE: u16 = 227;
// The 68000 CPU clock is roughly twice the PAL color clock, so advance the
// raster at half the CPU-cycle rate for a saner VBlank cadence.
const CPU_CYCLES_PER_COLOR_CLOCK: u64 = 2;

impl AgnusState {
    pub fn advance_cycles(&mut self, delta: u64) -> VideoAdvance {
        self.cycle_accum += delta;
        let mut advance = VideoAdvance::default();

        while self.cycle_accum >= CPU_CYCLES_PER_COLOR_CLOCK {
            self.cycle_accum -= CPU_CYCLES_PER_COLOR_CLOCK;
            self.beam_h += 1;

            if self.beam_h >= PAL_COLOR_CLOCKS_PER_LINE {
                self.beam_h = 0;
                self.beam_v += 1;
                advance.lines_elapsed += 1;

                if self.beam_v >= PAL_TOTAL_LINES {
                    self.beam_v = 0;
                    self.frame_odd = !self.frame_odd;
                    advance.frames_elapsed += 1;
                }
            }
        }

        advance
    }

    pub fn read_vposr(&self) -> u16 {
        let lof: u16 = if self.frame_odd { 0x8000 } else { 0 };
        let v8 = (self.beam_v >> 8) & 1;
        lof | v8
    }

    pub fn read_vhposr(&self) -> u16 {
        ((self.beam_v & 0x00ff) << 8) | (self.beam_h & 0x00ff)
    }
}

pub fn amiga_rgb12_to_u32(color: u16) -> u32 {
    let r = ((color >> 8) & 0x0f) as u8 * 17;
    let g = ((color >> 4) & 0x0f) as u8 * 17;
    let b = (color & 0x0f) as u8 * 17;
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}
