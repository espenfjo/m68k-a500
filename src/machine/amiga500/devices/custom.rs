use tracing::{debug, info};

use crate::{
    bus::{Bus as _, BusError},
    machine::amiga500::devices::{
        agnus::{AgnusState, amiga_rgb12_to_u32},
        denise::DeniseState,
        paula::SerialDevice,
        video::FrameBuffer,
    },
    memory::Ram,
};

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

#[derive(Debug, Default)]
pub struct CustomRegs {
    // ── DMA / beam ───────────────────────────────────────────────────────────
    pub dmacon: u16, // DFF096 W   → read back via DMACONR DFF002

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
    pub copjmp1: u16,
    pub copjmp2: u16,
    pub copins: u16,
    // ── AGA ───────────────────────────────────────────────────────────────────
    pub fmode: u16, // DFF1FC W   AGA fetch mode

    // ── audio channels ────────────────────────────────────────────────────────
    pub aud: [AudioChannel; 4], // DFF0A0–DFF0DA

    pub strequ: u16,
    pub strvbl: u16,
    pub strhor: u16,
    pub strlong: u16,
}
#[derive(Debug)]
pub struct Custom {
    pub regs: CustomRegs,
    pub serialdevice: SerialDevice,
    pub agnus: AgnusState,
    pub denise: DeniseState,
    frame_start_render_state: Option<RenderStateSnapshot>,
    frame_start_colors: RenderPalette,
    color_events: Vec<ColorEvent>,
    pending_dsklen: Option<u16>,
    disk_dma_active: bool,
    disk_dma_cycles_remaining: u64,
    blitter_busy: bool,
    blitter_zero: bool,
    blitter_cycles_remaining: u64,
    last_render_debug_signature: Option<(u16, u16, u16, u16, u16, u16, u16, u16, u16)>,
    last_effective_render_state: Option<EffectiveRenderState>,
    render_pixel_diag_signature: Option<(bool, u32, u32, u16, u16, u32, u32, usize, u32, u32)>,
    headless_diag_sig: Option<(u32, u16, u16, u16, usize, u32)>,
    trace_display_writes: bool,
    trace_pc: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ColorEvent {
    line: usize,
    hpos: usize,
    index: usize,
    value: u32,
}

type ColorRegisters = [u16; 32];
type RenderPalette = [u32; 256];

#[derive(Debug, Clone, Copy)]
struct RenderStateSnapshot {
    dmacon: u16,
    bplcon0: u16,
    bplcon1: u16,
    bplcon2: u16,
    bplcon3: u16,
    bplcon4: u16,
    diwstrt: u16,
    diwstop: u16,
    ddfstrt: u16,
    ddfstop: u16,
    fmode: u16,
    bpl1mod: u16,
    bpl2mod: u16,
    bplpth: [u16; 8],
    bplptl: [u16; 8],
    sprpth: [u16; 8],
    sprptl: [u16; 8],
    color_regs: ColorRegisters,
    palette: RenderPalette,
}

#[derive(Debug, Clone, Copy)]
struct RenderRegisterEvent {
    line: u16,
    hpos: u16,
    reg: u16,
    value: u16,
}

#[derive(Debug, Clone, Copy)]
pub struct EffectiveRenderState {
    pub dmacon: u16,
    pub bplcon0: u16,
    pub bplcon1: u16,
    pub diwstrt: u16,
    pub diwstop: u16,
    pub ddfstrt: u16,
    pub ddfstop: u16,
    pub color0: u16,
    pub color1: u16,
    pub color2: u16,
    pub color3: u16,
    pub bpl1pt: u32,
    pub bpl2pt: u32,
    pub bpl3pt: u32,
}

#[derive(Copy, Clone, Eq, PartialEq)]
enum WordAccess {
    BusRead,
    MergeWrite,
}

impl Custom {
    const DMAF_MASTER: u16 = 0x0200;
    const DMAF_BLITTER: u16 = 0x0040;
    const DMAF_COPPER: u16 = 0x0080;
    const DMAF_BITPLANE: u16 = 0x0100;
    const DMAF_SPRITE: u16 = 0x0020;
    const DMAF_DISK: u16 = 0x0010;

    pub const INTF_TBE: u16 = 1 << 0;
    pub const INTF_DSKBLK: u16 = 1 << 1;
    pub const INTF_SOFT: u16 = 1 << 2;
    pub const INTF_PORTS: u16 = 1 << 3;
    pub const INTF_COPER: u16 = 1 << 4;
    pub const INTF_VERTB: u16 = 1 << 5;
    pub const INTF_BLIT: u16 = 1 << 6;
    pub const INTF_AUD0: u16 = 1 << 7;
    pub const INTF_AUD1: u16 = 1 << 8;
    pub const INTF_AUD2: u16 = 1 << 9;
    pub const INTF_AUD3: u16 = 1 << 10;
    pub const INTF_RBF: u16 = 1 << 11;
    pub const INTF_DSKSYN: u16 = 1 << 12;
    pub const INTF_EXTER: u16 = 1 << 13;
    pub const INTF_INTEN: u16 = 1 << 14;

    pub fn new(serialdevice: SerialDevice) -> Self {
        let mut regs = CustomRegs::default();
        // With no mouse buttons pressed, POTINP button bits idle high.
        regs.potinp = 0x5500;

        Self {
            regs,
            serialdevice,
            agnus: AgnusState::default(),
            denise: DeniseState::default(),
            frame_start_render_state: None,
            frame_start_colors: [0; 256],
            color_events: Vec::new(),
            pending_dsklen: None,
            disk_dma_active: false,
            disk_dma_cycles_remaining: 0,
            blitter_busy: false,
            blitter_zero: false,
            blitter_cycles_remaining: 0,
            last_render_debug_signature: None,
            last_effective_render_state: None,
            render_pixel_diag_signature: None,
            headless_diag_sig: None,
            trace_display_writes: false,
            trace_pc: None,
        }
    }

    pub fn set_trace_display_writes(&mut self, enabled: bool) {
        self.trace_display_writes = enabled;
    }

    pub fn set_trace_pc(&mut self, pc: u32) {
        self.trace_pc = Some(pc);
    }
    pub fn advance_video(
        &mut self,
        delta: u64,
    ) -> crate::machine::amiga500::devices::agnus::VideoAdvance {
        self.agnus.advance_cycles(delta)
    }

    pub fn advance_dma(&mut self, delta: u64, chip_ram: &mut Ram) {
        self.advance_disk_dma(delta);
        self.advance_blitter(delta, chip_ram);
    }

    pub fn request_interrupt(&mut self, bits: u16) {
        self.regs.intreq |= bits & 0x7fff;
    }

    pub fn pending_interrupt_level(&self) -> u8 {
        if (self.regs.intena & Self::INTF_INTEN) == 0 {
            return 0;
        }

        let pending = self.regs.intreq & self.regs.intena & 0x3fff;
        if (pending & Self::INTF_EXTER) != 0 {
            6
        } else if (pending & (Self::INTF_DSKSYN | Self::INTF_RBF)) != 0 {
            5
        } else if (pending
            & (Self::INTF_AUD0 | Self::INTF_AUD1 | Self::INTF_AUD2 | Self::INTF_AUD3))
            != 0
        {
            4
        } else if (pending & (Self::INTF_BLIT | Self::INTF_VERTB | Self::INTF_COPER)) != 0 {
            3
        } else if (pending & Self::INTF_PORTS) != 0 {
            2
        } else if (pending & (Self::INTF_SOFT | Self::INTF_DSKBLK | Self::INTF_TBE)) != 0 {
            1
        } else {
            0
        }
    }

    fn read_dskdatr(&self) -> u16 {
        // No disk is inserted in the current bring-up model, so Paula never
        // presents inbound disk data to the CPU/DMA path.
        0
    }

    fn read_dskbytr(&self) -> u16 {
        // Empty-drive stub: no byte ready, no sync match, and no disk data,
        // but DMA/status flags still reflect the disk-control registers.
        let mut value = 0u16;
        if self.disk_dma_enabled() {
            value |= 1 << 14;
        }
        if (self.regs.dsklen & 0x4000) != 0 {
            value |= 1 << 13;
        }
        value
    }

    fn read_dmaconr(&self) -> u16 {
        let mut value = self.regs.dmacon;
        if self.blitter_busy {
            value |= 0x4000;
        }
        if self.blitter_zero {
            value |= 0x2000;
        }
        value
    }

    fn copper_dma_enabled(&self) -> bool {
        (self.regs.dmacon & (Self::DMAF_MASTER | Self::DMAF_COPPER))
            == (Self::DMAF_MASTER | Self::DMAF_COPPER)
    }

    fn capture_render_state(&self) -> RenderStateSnapshot {
        let mut palette = self.denise.palette;
        if palette[..32].iter().all(|&entry| entry == 0)
            && self.denise.color.iter().any(|&entry| entry != 0)
        {
            for (idx, &color) in self.denise.color.iter().enumerate() {
                palette[idx] = amiga_rgb12_to_u32(color);
            }
        }

        RenderStateSnapshot {
            dmacon: self.regs.dmacon,
            bplcon0: self.denise.bplcon0,
            bplcon1: self.denise.bplcon1,
            bplcon2: self.denise.bplcon2,
            bplcon3: self.denise.bplcon3,
            bplcon4: self.denise.bplcon4,
            diwstrt: self.agnus.diwstrt,
            diwstop: self.agnus.diwstop,
            ddfstrt: self.agnus.ddfstrt,
            ddfstop: self.agnus.ddfstop,
            fmode: self.regs.fmode,
            bpl1mod: self.agnus.bpl1mod,
            bpl2mod: self.agnus.bpl2mod,
            bplpth: self.agnus.bplpth,
            bplptl: self.agnus.bplptl,
            sprpth: std::array::from_fn(|idx| self.agnus.spr[idx].pth),
            sprptl: std::array::from_fn(|idx| self.agnus.spr[idx].ptl),
            color_regs: self.denise.color,
            palette,
        }
    }

    fn effective_render_state_from_snapshot(state: &RenderStateSnapshot) -> EffectiveRenderState {
        EffectiveRenderState {
            dmacon: state.dmacon,
            bplcon0: state.bplcon0,
            bplcon1: state.bplcon1,
            diwstrt: state.diwstrt,
            diwstop: state.diwstop,
            ddfstrt: state.ddfstrt,
            ddfstop: state.ddfstop,
            color0: state.color_regs[0],
            color1: state.color_regs[1],
            color2: state.color_regs[2],
            color3: state.color_regs[3],
            bpl1pt: ((state.bplpth[0] as u32) << 16) | state.bplptl[0] as u32,
            bpl2pt: ((state.bplpth[1] as u32) << 16) | state.bplptl[1] as u32,
            bpl3pt: ((state.bplpth[2] as u32) << 16) | state.bplptl[2] as u32,
        }
    }

    pub fn last_effective_render_state(&self) -> Option<EffectiveRenderState> {
        self.last_effective_render_state
    }

    pub fn refresh_effective_render_state_for_debug(&mut self, chip_ram: &Ram) {
        let (_, render_state) =
            self.execute_copper_setup_with_events(chip_ram, self.capture_render_state());
        self.last_effective_render_state =
            Some(Self::effective_render_state_from_snapshot(&render_state));
    }

    fn should_trace_display_reg(reg: u32) -> bool {
        reg == 0xF100 || ((0xF0E0..=0xF0FE).contains(&reg) && reg.is_multiple_of(2))
    }

    fn trace_display_write(&self, size: u8, addr: u32, old: u16, new: u16) {
        if !self.trace_display_writes || old == new {
            return;
        }
        let pc = self.trace_pc.unwrap_or(0);
        info!(
            "kick display write pc=0x{pc:08X} size={} addr=0x{addr:08X} old=0x{old:04X} new=0x{new:04X}",
            size
        );
    }

    fn bitplane_count(bplcon0: u16) -> usize {
        // OCS (Amiga 500): bitplane count is bits 14-12 only (BPU[2:0]).
        // Bit 4 is GAUD (genlock audio) on OCS — it is NOT the ECS BPU3
        // extension.  Treating it as a plane-count high bit turns stray
        // register writes (e.g. the copper list accidentally containing
        // 0x00FC while chip-RAM is being tested) into 8-plane renders.
        (((bplcon0 >> 12) & 0x7) as usize).min(6)
    }

    fn uses_extended_palette_from_regs(bplcon0: u16, bplcon4: u16, fmode: u16) -> bool {
        Self::bitplane_count(bplcon0) > 5 || bplcon4 != 0 || fmode != 0
    }

    fn palette_bank(bplcon3: u16) -> usize {
        ((bplcon3 >> 13) & 0x7) as usize
    }

    fn palette_index_for_color_reg(
        bplcon3: u16,
        color_reg: usize,
        use_extended_palette: bool,
    ) -> usize {
        if use_extended_palette {
            Self::palette_bank(bplcon3) * 32 + color_reg
        } else {
            color_reg
        }
    }

    fn merge_aga_palette_word(existing: u32, value: u16, low_nibbles: bool) -> u32 {
        let mut r = ((existing >> 16) & 0xff) as u8;
        let mut g = ((existing >> 8) & 0xff) as u8;
        let mut b = (existing & 0xff) as u8;
        let r_nibble = ((value >> 8) & 0x0f) as u8;
        let g_nibble = ((value >> 4) & 0x0f) as u8;
        let b_nibble = (value & 0x0f) as u8;

        if low_nibbles {
            r = (r & 0xf0) | r_nibble;
            g = (g & 0xf0) | g_nibble;
            b = (b & 0xf0) | b_nibble;
        } else {
            r = (r & 0x0f) | (r_nibble << 4);
            g = (g & 0x0f) | (g_nibble << 4);
            b = (b & 0x0f) | (b_nibble << 4);
        }

        ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
    }

    fn resolve_palette_write(
        bplcon0: u16,
        bplcon3: u16,
        bplcon4: u16,
        fmode: u16,
        color_reg: usize,
        previous_color: u32,
        value: u16,
    ) -> (usize, u32) {
        let color_value = value & 0x0fff;
        let use_extended_palette = Self::uses_extended_palette_from_regs(bplcon0, bplcon4, fmode);
        let palette_index =
            Self::palette_index_for_color_reg(bplcon3, color_reg, use_extended_palette);
        let color = if use_extended_palette {
            Self::merge_aga_palette_word(previous_color, color_value, (bplcon3 & 0x0200) != 0)
        } else {
            amiga_rgb12_to_u32(color_value)
        };

        (palette_index, color)
    }

    fn apply_render_state_event(state: &mut RenderStateSnapshot, reg: u16, value: u16) {
        match reg {
            0x008E => state.diwstrt = value,
            0x0090 => state.diwstop = value,
            0x0092 => state.ddfstrt = value,
            0x0094 => state.ddfstop = value,
            0x0096 => {
                let mask = value & 0x7FFF;
                if (value & 0x8000) != 0 {
                    state.dmacon |= mask;
                } else {
                    state.dmacon &= !mask;
                }
            }
            0x0100 => state.bplcon0 = value,
            0x0102 => state.bplcon1 = value,
            0x0104 => state.bplcon2 = value,
            0x0106 => state.bplcon3 = value,
            0x0108 => state.bpl1mod = value,
            0x010A => state.bpl2mod = value,
            0x010C => state.bplcon4 = value,
            0x00E0..=0x00FE if reg.is_multiple_of(2) => {
                let idx = ((reg - 0x00E0) / 4) as usize;
                if (reg - 0x00E0).is_multiple_of(4) {
                    state.bplpth[idx] = value;
                } else {
                    state.bplptl[idx] = value;
                }
            }
            0x0120..=0x013E if reg.is_multiple_of(2) => {
                let idx = ((reg - 0x0120) / 4) as usize;
                if (reg - 0x0120).is_multiple_of(4) {
                    state.sprpth[idx] = value;
                } else {
                    state.sprptl[idx] = value;
                }
            }
            0x0180..=0x01BE if reg.is_multiple_of(2) => {
                let color_reg = ((reg - 0x0180) / 2) as usize;
                let color_value = value & 0x0fff;
                state.color_regs[color_reg] = color_value;
                let use_extended_palette = Self::uses_extended_palette_from_regs(
                    state.bplcon0,
                    state.bplcon4,
                    state.fmode,
                );
                let palette_index = Self::palette_index_for_color_reg(
                    state.bplcon3,
                    color_reg,
                    use_extended_palette,
                );
                let (_, palette_color) = Self::resolve_palette_write(
                    state.bplcon0,
                    state.bplcon3,
                    state.bplcon4,
                    state.fmode,
                    color_reg,
                    state.palette[palette_index],
                    color_value,
                );
                state.palette[palette_index] = palette_color;
            }
            0x01FC => state.fmode = value,
            _ => {}
        }
    }

    fn blitter_dma_enabled(&self) -> bool {
        (self.regs.dmacon & (Self::DMAF_MASTER | Self::DMAF_BLITTER))
            == (Self::DMAF_MASTER | Self::DMAF_BLITTER)
    }

    fn disk_dma_enabled(&self) -> bool {
        self.disk_dma_active
            && (self.regs.dsklen & 0x8000) != 0
            && (self.regs.dmacon & (Self::DMAF_MASTER | Self::DMAF_DISK))
                == (Self::DMAF_MASTER | Self::DMAF_DISK)
    }

    fn write_dsklen(&mut self, value: u16) {
        self.regs.dsklen = value;

        if (value & 0x8000) == 0 {
            self.pending_dsklen = None;
            self.disk_dma_active = false;
            self.disk_dma_cycles_remaining = 0;
            return;
        }

        if self.pending_dsklen == Some(value) {
            self.disk_dma_active = true;
            let length_words = (value & 0x3fff) as u64;
            self.disk_dma_cycles_remaining = length_words.max(1) * 32;
        } else {
            self.pending_dsklen = Some(value);
            self.disk_dma_active = false;
            self.disk_dma_cycles_remaining = 0;
        }
    }

    fn advance_disk_dma(&mut self, delta_cycles: u64) {
        if !self.disk_dma_active || !self.disk_dma_enabled() {
            return;
        }

        if delta_cycles >= self.disk_dma_cycles_remaining {
            self.disk_dma_active = false;
            self.disk_dma_cycles_remaining = 0;
            self.pending_dsklen = None;
            self.request_interrupt(Self::INTF_DSKBLK);
        } else {
            self.disk_dma_cycles_remaining -= delta_cycles;
        }
    }

    fn start_blit(&mut self) {
        if !self.blitter_dma_enabled() {
            return;
        }

        let (width_words, height) = self.blitter_size();
        let work_units = (width_words * height).max(1) as u64;
        self.blitter_busy = true;
        self.blitter_zero = false;
        self.blitter_cycles_remaining = (work_units * 8).max(1);
    }

    fn advance_blitter(&mut self, delta_cycles: u64, chip_ram: &mut Ram) {
        if !self.blitter_busy {
            return;
        }

        if delta_cycles < self.blitter_cycles_remaining {
            self.blitter_cycles_remaining -= delta_cycles;
            return;
        }

        self.blitter_cycles_remaining = 0;
        self.blitter_zero = self.execute_blit(chip_ram);
        self.blitter_busy = false;
        self.request_interrupt(Self::INTF_BLIT);
    }

    fn chip_mask(chip_ram: &Ram) -> u32 {
        (chip_ram.size() as u32).saturating_sub(1) & !1
    }

    fn chip_addr(chip_ram: &Ram, high: u16, low: u16) -> u32 {
        (((high as u32) << 16) | low as u32) & Self::chip_mask(chip_ram)
    }

    fn set_chip_addr(high: &mut u16, low: &mut u16, addr: u32) {
        *high = (addr >> 16) as u16;
        *low = addr as u16;
    }

    fn read_chip_word(chip_ram: &Ram, addr: u32) -> u16 {
        chip_ram
            .read_word(addr & Self::chip_mask(chip_ram))
            .unwrap_or(0)
    }

    fn write_chip_word(chip_ram: &mut Ram, addr: u32, value: u16) {
        let _ = chip_ram.write_word(addr & Self::chip_mask(chip_ram), value);
    }

    fn blitter_size(&self) -> (usize, usize) {
        let width_words = (self.agnus.bltsize & 0x003f) as usize;
        let height = ((self.agnus.bltsize >> 6) & 0x03ff) as usize;
        (
            if width_words == 0 { 64 } else { width_words },
            if height == 0 { 1024 } else { height },
        )
    }

    fn blitter_bool(minterm: u8, a: u16, b: u16, c: u16) -> u16 {
        let mut out = 0u16;
        for bit in 0..16 {
            let mask = 1u16 << bit;
            let abit = ((a & mask) != 0) as u8;
            let bbit = ((b & mask) != 0) as u8;
            let cbit = ((c & mask) != 0) as u8;
            let idx = (abit << 2) | (bbit << 1) | cbit;
            if ((minterm >> idx) & 1) != 0 {
                out |= mask;
            }
        }
        out
    }

    fn blitter_bool_bit(minterm: u8, a: bool, b: bool, c: bool) -> bool {
        let idx = ((a as u8) << 2) | ((b as u8) << 1) | (c as u8);
        ((minterm >> idx) & 1) != 0
    }

    fn line_direction_properties(control_bits: u8) -> (bool, i32, i32) {
        let sud = (control_bits & 0b100) != 0;
        let sul = (control_bits & 0b010) != 0;
        let aul = (control_bits & 0b001) != 0;

        if sul {
            let x_step = if aul { -1 } else { 1 };
            let y_step = if sud { -1 } else { 1 };
            (true, x_step, y_step)
        } else {
            let x_step = if sud { -1 } else { 1 };
            let y_step = if aul { -1 } else { 1 };
            (false, x_step, y_step)
        }
    }

    fn advance_line_x(addr: &mut u32, bit_index: &mut i32, x_step: i32, mask: u32) {
        *bit_index += x_step;
        if *bit_index > 15 {
            *bit_index = 0;
            *addr = addr.wrapping_add(2) & mask;
        } else if *bit_index < 0 {
            *bit_index = 15;
            *addr = addr.wrapping_sub(2) & mask;
        }
    }

    fn advance_line_y(addr: &mut u32, y_step: i32, row_bytes: i32, mask: u32) {
        *addr = addr.wrapping_add_signed(y_step * row_bytes) & mask;
    }

    fn execute_line_blit(&mut self, chip_ram: &mut Ram) -> bool {
        let minterm = (self.agnus.bltcon0 & 0x00ff) as u8;
        let texture_start = ((self.agnus.bltcon1 >> 12) & 0x0f) as usize;
        let control_bits = ((self.agnus.bltcon1 >> 2) & 0x7) as u8;
        let (x_major, x_step, y_step) = Self::line_direction_properties(control_bits);
        let one_dot = (self.agnus.bltcon1 & 0x0002) != 0;
        let row_bytes_c = (self.agnus.bltcmod as i16) as i32;
        let steps = ((self.agnus.bltsize >> 6) & 0x03ff).max(1) as usize;
        let mut error = self.agnus.bltaptl as i16 as i32;
        let error_same_axis = self.agnus.bltbmod as i16 as i32;
        let error_diag = self.agnus.bltamod as i16 as i32;
        let mask = Self::chip_mask(chip_ram);
        let mut c_addr = Self::chip_addr(chip_ram, self.agnus.bltcpth, self.agnus.bltcptl);
        let mut bit_index = ((self.agnus.bltcon0 >> 12) & 0x0f) as i32;
        let mut step_minor_axis = (self.agnus.bltcon1 & 0x0040) != 0;
        let mut all_zero = true;

        for step in 0..steps {
            let texture_bit =
                ((self.agnus.bltbdat >> ((texture_start.wrapping_sub(step)) & 0x0f)) & 1) != 0;
            let draw_this_step = !one_dot || !x_major || step == 0 || step_minor_axis;
            if draw_this_step {
                let current = Self::read_chip_word(chip_ram, c_addr);
                let bit_mask = 1u16 << (15 - bit_index as u16);
                let current_bit = (current & bit_mask) != 0;
                let next_bit = Self::blitter_bool_bit(minterm, true, texture_bit, current_bit);
                let mut next_word = current;

                if next_bit {
                    next_word |= bit_mask;
                } else {
                    next_word &= !bit_mask;
                }

                all_zero &= next_word == 0;
                Self::write_chip_word(chip_ram, c_addr, next_word);
            }

            if step_minor_axis {
                error += error_diag;
            } else {
                error += error_same_axis;
            }

            if x_major {
                Self::advance_line_x(&mut c_addr, &mut bit_index, x_step, mask);
                if step_minor_axis {
                    Self::advance_line_y(&mut c_addr, y_step, row_bytes_c, mask);
                }
            } else {
                Self::advance_line_y(&mut c_addr, y_step, row_bytes_c, mask);
                if step_minor_axis {
                    Self::advance_line_x(&mut c_addr, &mut bit_index, x_step, mask);
                }
            }

            step_minor_axis = error > 0;
        }

        Self::set_chip_addr(&mut self.agnus.bltcpth, &mut self.agnus.bltcptl, c_addr);
        Self::set_chip_addr(&mut self.agnus.bltdpth, &mut self.agnus.bltdptl, c_addr);
        all_zero
    }

    fn shifted_source_ascending(prev: u16, current: u16, shift: u8) -> u16 {
        if shift == 0 {
            current
        } else {
            ((((prev as u32) << 16) | current as u32) >> shift as u32) as u16
        }
    }

    fn shifted_source_descending(current: u16, next: u16, shift: u8) -> u16 {
        if shift == 0 {
            current
        } else {
            (current << shift) | (next >> (16 - shift))
        }
    }

    pub fn execute_blit(&mut self, chip_ram: &mut Ram) -> bool {
        if !self.blitter_dma_enabled() {
            return false;
        }

        let desc = (self.agnus.bltcon1 & 0x0002) != 0;
        let line_mode = (self.agnus.bltcon1 & 0x0001) != 0;
        let fill_mode = (self.agnus.bltcon1 & 0x0018) != 0;
        if line_mode {
            return self.execute_line_blit(chip_ram);
        }
        if fill_mode {
            debug!(
                "blit unsupported: desc={} line_mode={} fill_mode={}",
                desc, line_mode, fill_mode
            );
            return false;
        }

        let use_a = (self.agnus.bltcon0 & 0x0800) != 0;
        let use_b = (self.agnus.bltcon0 & 0x0400) != 0;
        let use_c = (self.agnus.bltcon0 & 0x0200) != 0;
        let use_d = (self.agnus.bltcon0 & 0x0100) != 0;
        if !use_d {
            debug!(
                "blit unsupported: no D channel use_a={} use_b={} use_c={} use_d={}",
                use_a, use_b, use_c, use_d
            );
            return false;
        }

        let minterm = (self.agnus.bltcon0 & 0x00ff) as u8;
        let ashift = ((self.agnus.bltcon0 >> 12) & 0x0f) as u8;
        let bshift = ((self.agnus.bltcon1 >> 12) & 0x0f) as u8;
        let (width_words, height) = self.blitter_size();
        let row_bytes = (width_words * 2) as i32;

        let mut apt = Self::chip_addr(chip_ram, self.agnus.bltapth, self.agnus.bltaptl);
        let mut bpt = Self::chip_addr(chip_ram, self.agnus.bltbpth, self.agnus.bltbptl);
        let mut cpt = Self::chip_addr(chip_ram, self.agnus.bltcpth, self.agnus.bltcptl);
        let mut dpt = Self::chip_addr(chip_ram, self.agnus.bltdpth, self.agnus.bltdptl);

        let amod = (self.agnus.bltamod as i16) as i32;
        let bmod = (self.agnus.bltbmod as i16) as i32;
        let cmod = (self.agnus.bltcmod as i16) as i32;
        let dmod = (self.agnus.bltdmod as i16) as i32;

        let mut all_zero = true;
        for _y in 0..height {
            let mut prev_a = self.agnus.bltadat;
            let mut prev_b = self.agnus.bltbdat;

            for x in 0..width_words {
                let mut a_raw = if use_a {
                    Self::read_chip_word(chip_ram, apt)
                } else {
                    self.agnus.bltadat
                };
                if x == 0 {
                    a_raw &= self.agnus.bltafwm;
                }
                if x + 1 == width_words {
                    a_raw &= self.agnus.bltalwm;
                }

                let b_raw = if use_b {
                    Self::read_chip_word(chip_ram, bpt)
                } else {
                    self.agnus.bltbdat
                };
                let c_word = if use_c {
                    Self::read_chip_word(chip_ram, cpt)
                } else {
                    self.agnus.bltcdat
                };

                let a_word = if desc {
                    Self::shifted_source_descending(a_raw, prev_a, ashift)
                } else {
                    Self::shifted_source_ascending(prev_a, a_raw, ashift)
                };
                let b_word = if desc {
                    Self::shifted_source_descending(b_raw, prev_b, bshift)
                } else {
                    Self::shifted_source_ascending(prev_b, b_raw, bshift)
                };
                let d_word = Self::blitter_bool(minterm, a_word, b_word, c_word);
                all_zero &= d_word == 0;

                if use_d {
                    Self::write_chip_word(chip_ram, dpt, d_word);
                }

                prev_a = a_raw;
                prev_b = b_raw;

                if use_a {
                    apt = if desc {
                        apt.wrapping_sub(2)
                    } else {
                        apt.wrapping_add(2)
                    } & Self::chip_mask(chip_ram);
                }
                if use_b {
                    bpt = if desc {
                        bpt.wrapping_sub(2)
                    } else {
                        bpt.wrapping_add(2)
                    } & Self::chip_mask(chip_ram);
                }
                if use_c {
                    cpt = if desc {
                        cpt.wrapping_sub(2)
                    } else {
                        cpt.wrapping_add(2)
                    } & Self::chip_mask(chip_ram);
                }
                if use_d {
                    dpt = if desc {
                        dpt.wrapping_sub(2)
                    } else {
                        dpt.wrapping_add(2)
                    } & Self::chip_mask(chip_ram);
                }
            }

            if use_a {
                let row_advance = if desc { row_bytes + amod } else { amod };
                apt = apt.wrapping_add_signed(row_advance) & Self::chip_mask(chip_ram);
            }
            if use_b {
                let row_advance = if desc { row_bytes + bmod } else { bmod };
                bpt = bpt.wrapping_add_signed(row_advance) & Self::chip_mask(chip_ram);
            }
            if use_c {
                let row_advance = if desc { row_bytes + cmod } else { cmod };
                cpt = cpt.wrapping_add_signed(row_advance) & Self::chip_mask(chip_ram);
            }
            if use_d {
                let row_advance = if desc { row_bytes + dmod } else { dmod };
                dpt = dpt.wrapping_add_signed(row_advance) & Self::chip_mask(chip_ram);
            }
        }

        Self::set_chip_addr(&mut self.agnus.bltapth, &mut self.agnus.bltaptl, apt);
        Self::set_chip_addr(&mut self.agnus.bltbpth, &mut self.agnus.bltbptl, bpt);
        Self::set_chip_addr(&mut self.agnus.bltcpth, &mut self.agnus.bltcptl, cpt);
        Self::set_chip_addr(&mut self.agnus.bltdpth, &mut self.agnus.bltdptl, dpt);

        self.request_interrupt(Self::INTF_BLIT);
        all_zero
    }

    fn is_render_relevant_copper_register(reg: u16) -> bool {
        matches!(
            reg,
            0x0080
                | 0x0082
                | 0x0084
                | 0x0086
                | 0x008E
                | 0x0090
                | 0x0092
                | 0x0094
                | 0x0096
                | 0x0100
                | 0x0102
                | 0x0104
                | 0x0106
                | 0x0108
                | 0x010A
                | 0x010C
                | 0x01DC
                | 0x01E4
                | 0x01FC
        ) || (0x00E0..=0x00FE).contains(&reg) && reg.is_multiple_of(2)
            || (0x0120..=0x013E).contains(&reg) && reg.is_multiple_of(2)
            || (0x0140..=0x017E).contains(&reg) && reg.is_multiple_of(2)
            || (0x0180..=0x01BE).contains(&reg) && reg.is_multiple_of(2)
    }

    fn collect_copper_moves(&self, chip_ram: &Ram) -> Vec<RenderRegisterEvent> {
        if !self.copper_dma_enabled() {
            return Vec::new();
        }

        let mut moves = Vec::new();
        let mut pc = ((self.agnus.cop1lch as u32) << 16) | self.agnus.cop1lcl as u32;
        pc &= !1;
        let mut beam_v = 0u16;
        let mut beam_h = 0u16;

        for _ in 0..4096 {
            let Ok(first) = chip_ram.read_word(pc) else {
                break;
            };
            let Ok(second) = chip_ram.read_word(pc + 2) else {
                break;
            };

            if first & 1 == 0 {
                let reg = first & 0x01FE;
                match reg {
                    0x0088 => {
                        pc = ((self.agnus.cop1lch as u32) << 16) | self.agnus.cop1lcl as u32;
                        pc &= !1;
                    }
                    0x008A => {
                        pc = ((self.agnus.cop2lch as u32) << 16) | self.agnus.cop2lcl as u32;
                        pc &= !1;
                    }
                    _ => {
                        moves.push(RenderRegisterEvent {
                            line: beam_v,
                            hpos: beam_h,
                            reg,
                            value: second,
                        });
                        pc = pc.wrapping_add(4);
                    }
                }
                continue;
            }

            if first == 0xFFFF && second == 0xFFFE {
                break;
            }

            let wait_v = (first >> 8) & 0x00FF;
            let wait_h = first & 0x00FE;
            if (wait_v, wait_h) < (beam_v, beam_h) {
                break;
            }
            beam_v = wait_v;
            beam_h = wait_h;
            pc = pc.wrapping_add(4);
        }

        moves
    }

    #[cfg(test)]
    fn execute_copper_setup(&mut self, chip_ram: &Ram) {
        for event in self.collect_copper_moves(chip_ram) {
            let reg = event.reg;
            let value = event.value;

            if Self::is_render_relevant_copper_register(reg) {
                let _ = self.write_word(0x00DFF000 | reg as u32, value);
            }
        }
    }

    fn execute_copper_setup_with_events(
        &mut self,
        chip_ram: &Ram,
        base_state: RenderStateSnapshot,
    ) -> (Vec<ColorEvent>, RenderStateSnapshot) {
        let mut color_events = Vec::new();
        let mut render_state = base_state;
        // Track the BPLCON0 value with the highest bitplane count seen in the copper list.
        // The copper often resets BPLCON0 to 0 planes at VBlank (via COPJMP to a cleanup
        // list), which would erase the display-time bitplane configuration.  By keeping the
        // peak-planes value we ensure that the bitplane setup active during the visible frame
        // is used for rendering, not the post-display cleanup value.
        let mut peak_bplcon0: Option<u16> = None;
        // Track the DIWSTRT value with the highest VSTRT field.  VBlank-cleanup copper lists
        // often write a DIWSTRT with a very low VSTRT (e.g. 5) to "extend" the display window
        // upward into the VBlank region, which is the opposite of what we want: the display-time
        // DIWSTRT written by cop1 has the real vertical start (e.g. 44 for PAL).  Using the
        // VBlank DIWSTRT shifts all color-event frame_y values by ~39 lines, turning a white
        // screen into 39 dark lines followed by the correct content.
        let mut peak_diwstrt: Option<u16> = None;
        // Track the DIWSTOP value with the highest VSTOP field for the same reason: cop2
        // VBlank cleanup sometimes writes a small VSTOP (e.g. 0x40C1, VSTOP=64) that clips
        // the display to only a narrow strip, while the display-time cop1 writes the full-
        // screen value (e.g. 0xF4C1, VSTOP=244).
        let mut peak_diwstop: Option<u16> = None;

        for event in self.collect_copper_moves(chip_ram) {
            if !Self::is_render_relevant_copper_register(event.reg) {
                continue;
            }

            Self::apply_render_state_event(&mut render_state, event.reg, event.value);

            if event.reg == 0x0100 {
                let planes = Self::bitplane_count(event.value);
                let best_so_far = peak_bplcon0
                    .map(|v| Self::bitplane_count(v))
                    .unwrap_or(0);
                if planes >= best_so_far {
                    peak_bplcon0 = Some(event.value);
                }
            }

            if event.reg == 0x008E {
                let vstrt = (event.value >> 8) & 0x00FF;
                let current_vstrt = peak_diwstrt.map(|v| (v >> 8) & 0x00FF).unwrap_or(0);
                if vstrt >= current_vstrt {
                    peak_diwstrt = Some(event.value);
                }
            }

            if event.reg == 0x0090 {
                let vstop = (event.value >> 8) & 0x00FF;
                let current_vstop = peak_diwstop.map(|v| (v >> 8) & 0x00FF).unwrap_or(0);
                if vstop >= current_vstop {
                    peak_diwstop = Some(event.value);
                }
            }

            if (0x0180..=0x01BE).contains(&event.reg) && event.reg.is_multiple_of(2) {
                let color_reg = ((event.reg - 0x0180) / 2) as usize;
                let use_extended_palette = Self::uses_extended_palette_from_regs(
                    render_state.bplcon0,
                    render_state.bplcon4,
                    render_state.fmode,
                );
                let palette_index = Self::palette_index_for_color_reg(
                    render_state.bplcon3,
                    color_reg,
                    use_extended_palette,
                );
                color_events.push(ColorEvent {
                    line: event.line.min(255) as usize,
                    hpos: event.hpos as usize,
                    index: palette_index,
                    value: render_state.palette[palette_index],
                });
            }
        }

        // If the copper reset a bitplane pointer to zero (a common VBL-period initialization
        // pattern) but the CPU had already written a valid non-zero address to the hardware
        // register, prefer the CPU-written value.  The copper's zero write is typically a
        // clear/reset that will be followed by a real pointer write later — if that later write
        // hasn't happened yet we must not render garbage from address 0.
        for plane in 0..8 {
            let pt =
                ((render_state.bplpth[plane] as u32) << 16) | render_state.bplptl[plane] as u32;
            let base_pt =
                ((base_state.bplpth[plane] as u32) << 16) | base_state.bplptl[plane] as u32;
            if pt == 0 && base_pt != 0 {
                render_state.bplpth[plane] = base_state.bplpth[plane];
                render_state.bplptl[plane] = base_state.bplptl[plane];
            }
        }

        // If the copper's final BPLCON0 has fewer planes than the peak seen during the frame,
        // restore the peak value.  This prevents VBlank-cleanup writes (which often zero the
        // plane count) from hiding the bitplane configuration that was active while the display
        // window was open.
        //
        // Guard: only restore if bpl1pt is non-zero.  During RAM test / init phases the copper
        // list may contain stray words that look like BPLCON0 with a high plane count (e.g.
        // 0x00FC sets bit 4 which our OCS bitplane_count treats as 8 planes via the ECS BPU3
        // path), but bpl1pt stays 0 because no real bitplane has been set up yet.
        if let Some(peak) = peak_bplcon0 {
            let bpl1pt = ((render_state.bplpth[0] as u32) << 16) | render_state.bplptl[0] as u32;
            if Self::bitplane_count(peak) > Self::bitplane_count(render_state.bplcon0)
                && bpl1pt != 0
            {
                render_state.bplcon0 = peak;
            }
        }

        // If the VBlank cleanup copper wrote a DIWSTRT with a lower VSTRT than the peak seen
        // during the frame, restore the peak.  The VBlank list sometimes sets VSTRT to a very
        // low value (e.g. 5) to cover the top of the screen during VBlank, but using that value
        // for coordinate mapping shifts all display-time color events down by (44 - 5) = 39
        // frame lines, causing the first 39 rows to show the dark VBlank palette instead of the
        // correct display colors.
        //
        // Also compare against base_state.diwstrt (the CPU-written value captured at the start
        // of the frame).  Because copper DMA is not emulated in real-time, the copper
        // simulation is the only source of DIWSTRT changes in the render path.  If the KS1.3
        // cop1 list never explicitly writes DIWSTRT (the CPU set it up directly), peak_diwstrt
        // would only reflect cop2's low-VSTRT value.  The CPU-written base_state.diwstrt is
        // then the correct display-time anchor.
        {
            let candidates = [
                peak_diwstrt.unwrap_or(render_state.diwstrt),
                base_state.diwstrt,
                render_state.diwstrt,
            ];
            let best = candidates
                .iter()
                .max_by_key(|&&v| (v >> 8) & 0x00FF)
                .copied()
                .unwrap_or(render_state.diwstrt);
            render_state.diwstrt = best;
        }

        // Same fix for DIWSTOP: use the highest VSTOP seen across the copper list,
        // base_state (CPU-written), and the current render_state.  This prevents
        // VBlank cop2 cleanup from clipping the display to a narrow strip.
        {
            let candidates = [
                peak_diwstop.unwrap_or(render_state.diwstop),
                base_state.diwstop,
                render_state.diwstop,
            ];
            let best = candidates
                .iter()
                .max_by_key(|&&v| (v >> 8) & 0x00FF)
                .copied()
                .unwrap_or(render_state.diwstop);
            render_state.diwstop = best;
        }

        (color_events, render_state)
    }

    fn diw_vertical_range(&self, state: &RenderStateSnapshot) -> (usize, usize) {
        let start = ((state.diwstrt >> 8) & 0x00FF) as usize;
        let stop_low = ((state.diwstop >> 8) & 0x00FF) as usize;
        let stop = if stop_low <= start {
            stop_low + 256
        } else {
            stop_low
        };
        (start, stop)
    }

    fn diw_horizontal_range(&self, state: &RenderStateSnapshot) -> (usize, usize) {
        let start = (state.diwstrt & 0x00FF) as usize;
        let stop_low = (state.diwstop & 0x00FF) as usize;
        let stop = if stop_low <= start {
            stop_low + 256
        } else {
            stop_low
        };
        (start, stop)
    }

    fn beam_v_to_frame_y(&self, state: &RenderStateSnapshot, vpos: usize, height: usize) -> usize {
        let (start, stop) = self.diw_vertical_range(state);
        if stop <= start {
            return vpos.min(height);
        }
        // Strictly before the display window: return height so the caller's
        // `event.line < height` filter discards the event.  Using 0 here was
        // wrong: it injected border-area copper writes (e.g. COLOR00 written on
        // the line just before VSTRT) as frame_y=0 events, overriding the
        // CPU-established base palette for the entire display.
        if vpos < start {
            return height;
        }
        if vpos >= stop {
            return height;
        }
        (vpos - start).min(height)
    }

    fn beam_h_to_frame_x(&self, state: &RenderStateSnapshot, hpos: usize, width: usize) -> usize {
        let (start, stop) = self.diw_horizontal_range(state);
        if stop <= start {
            return ((hpos.min(226) * width) / 227).min(width);
        }
        if hpos <= start {
            return 0;
        }
        if hpos >= stop {
            return width;
        }
        (((hpos - start) * width) / (stop - start)).min(width)
    }

    fn visible_bitplane_rows(&self, state: &RenderStateSnapshot, height: usize) -> usize {
        let (start, stop) = self.diw_vertical_range(state);
        if stop <= start {
            return height;
        }
        (stop - start).min(height)
    }

    fn ddf_word_width(&self, state: &RenderStateSnapshot, hires: bool) -> Option<usize> {
        let start = (state.ddfstrt & 0x00FC) as usize;
        let stop = (state.ddfstop & 0x00FC) as usize;
        if (start == 0 && stop == 0) || stop <= start {
            return None;
        }

        if hires {
            Some(((stop - start) / 4).saturating_add(2).max(1))
        } else {
            Some(((stop - start) / 8).saturating_add(1).max(1))
        }
    }

    fn bitplane_horizontal_window(
        &self,
        state: &RenderStateSnapshot,
        width: usize,
        hires: bool,
    ) -> (usize, usize, usize) {
        let x_scale = if hires { 1 } else { 2 };
        let fallback_source_width = (width / x_scale).max(16);
        let width_words = self
            .ddf_word_width(state, hires)
            .unwrap_or_else(|| (fallback_source_width / 16).max(1));
        let source_width = width_words * 16;
        let output_width = (source_width * x_scale).min(width);

        // The framebuffer already represents the visible display window, so do
        // not apply DIW/DDF horizontal start as an extra output offset here.
        // DDF is only used to limit fetch width in this simplified renderer.
        (width_words, source_width, output_width)
    }

    fn build_palette_rows(
        &self,
        base_colors: RenderPalette,
        height: usize,
        mut events: Vec<ColorEvent>,
    ) -> (Vec<RenderPalette>, Vec<RenderPalette>, Vec<Vec<ColorEvent>>) {
        events.sort_by_key(|event| (event.line, event.hpos, event.index));
        let mut row_start_colors = vec![base_colors; height];
        let mut rows = vec![base_colors; height];
        let mut row_events = vec![Vec::new(); height];
        let mut current = base_colors;
        let mut next_event = 0usize;

        for (y, row) in rows.iter_mut().enumerate() {
            row_start_colors[y] = current;
            while next_event < events.len() && events[next_event].line == y {
                let event = events[next_event];
                row_events[y].push(event);
                current[event.index] = event.value;
                next_event += 1;
            }
            *row = current;
        }

        (row_start_colors, rows, row_events)
    }

    fn render_background(
        &self,
        pixels: &mut [u32],
        width: usize,
        height: usize,
        row_start_colors: &[RenderPalette],
        row_events: &[Vec<ColorEvent>],
    ) {
        for y in 0..height {
            let row_start = y * width;
            let row_pixels = &mut pixels[row_start..row_start + width];
            let mut cursor = 0usize;
            let mut current_bg = row_start_colors[y][0];

            for event in row_events[y].iter().filter(|event| event.index == 0) {
                let next_x = event.hpos.min(width);
                for pixel in &mut row_pixels[cursor..next_x.min(width)] {
                    *pixel = current_bg;
                }
                cursor = next_x.min(width);
                current_bg = event.value;
            }

            for pixel in &mut row_pixels[cursor..] {
                *pixel = current_bg;
            }
        }
    }

    fn render_bitplanes(
        &self,
        chip_ram: &Ram,
        pixels: &mut [u32],
        width: usize,
        height: usize,
        palette_rows: &[RenderPalette],
        state: &RenderStateSnapshot,
    ) {
        let plane_count = Self::bitplane_count(state.bplcon0);
        let bitplane_dma_enabled = (state.dmacon & Self::DMAF_BITPLANE) != 0;
        if plane_count == 0 || !bitplane_dma_enabled {
            return;
        }

        let hires = (state.bplcon0 & 0x8000) != 0;
        let (width_words, source_width, output_width) =
            self.bitplane_horizontal_window(state, width, hires);
        if output_width == 0 {
            return;
        }
        let bytes_per_row = (width_words * 2) as u32;
        let odd_scroll = (state.bplcon1 & 0x000F) as usize;
        let even_scroll = ((state.bplcon1 >> 4) & 0x000F) as usize;
        let mut line_colors = vec![0u8; source_width];
        let rows_to_render = self.visible_bitplane_rows(state, height);

        for y in 0..rows_to_render {
            line_colors.fill(0);

            for plane in 0..plane_count {
                let base = ((state.bplpth[plane] as u32) << 16) | state.bplptl[plane] as u32;
                let modulo = if plane.is_multiple_of(2) {
                    state.bpl1mod
                } else {
                    state.bpl2mod
                } as i16 as i32;
                let stride = bytes_per_row as i32 + modulo;
                let row_addr = if stride >= 0 {
                    base.wrapping_add((y as u32).wrapping_mul(stride as u32))
                } else {
                    base.wrapping_sub((y as u32).wrapping_mul((-stride) as u32))
                };

                for word_x in 0..width_words {
                    let addr = row_addr + (word_x * 2) as u32;
                    let word = chip_ram.read_word(addr).unwrap_or(0);
                    let scroll = if plane.is_multiple_of(2) {
                        odd_scroll
                    } else {
                        even_scroll
                    };

                    for bit in 0..16usize {
                        let x = word_x * 16 + bit + scroll;
                        if x >= source_width {
                            continue;
                        }
                        if (word >> (15 - bit)) & 1 != 0 {
                            line_colors[x] |= 1 << plane;
                        }
                    }
                }
            }

            let row_start = y * width;
            let row_pixels = &mut pixels[row_start..row_start + width];
            for (x, color_index) in line_colors.iter().enumerate() {
                let color = palette_rows[y][*color_index as usize];
                if hires {
                    let out_x = x;
                    if out_x < output_width && out_x < width {
                        row_pixels[out_x] = color;
                    }
                } else {
                    let out_x = x * 2;
                    if out_x < output_width && out_x < width {
                        row_pixels[out_x] = color;
                    }
                    if out_x + 1 < output_width && out_x + 1 < width {
                        row_pixels[out_x + 1] = color;
                    }
                }
            }
        }
    }

    fn render_sprites(
        &self,
        chip_ram: &Ram,
        pixels: &mut [u32],
        width: usize,
        height: usize,
        palette_rows: &[RenderPalette],
        state: &RenderStateSnapshot,
    ) {
        let sprite_dma_enabled = (state.dmacon & (Self::DMAF_MASTER | Self::DMAF_SPRITE))
            == (Self::DMAF_MASTER | Self::DMAF_SPRITE);
        if !sprite_dma_enabled {
            return;
        }

        for sprite_idx in 0..8usize {
            let ptr =
                (((state.sprpth[sprite_idx] as u32) << 16) | state.sprptl[sprite_idx] as u32) & !1;
            if ptr == 0 {
                continue;
            }

            let Ok(pos) = chip_ram.read_word(ptr) else {
                continue;
            };
            let Ok(ctl) = chip_ram.read_word(ptr + 2) else {
                continue;
            };

            let hstart = (((pos & 0x00ff) as usize) << 1) | (ctl as usize & 0x1);
            let vstart = (((pos >> 8) as usize) & 0xff) | ((((ctl >> 2) & 0x1) as usize) << 8);
            let vstop = (((ctl >> 8) as usize) & 0xff) | ((((ctl >> 1) & 0x1) as usize) << 8);
            if vstop <= vstart {
                continue;
            }

            let color_base = 16 + (sprite_idx / 2) * 4;
            for line in 0..(vstop - vstart) {
                let beam_y = vstart + line;
                let y = self.beam_v_to_frame_y(state, beam_y, height);
                if y >= height {
                    break;
                }

                let data_addr = ptr + 4 + (line as u32) * 4;
                let data = chip_ram.read_word(data_addr).unwrap_or(0);
                let datb = chip_ram.read_word(data_addr + 2).unwrap_or(0);

                for bit in 0..16usize {
                    let a = ((data >> (15 - bit)) & 1) as usize;
                    let b = ((datb >> (15 - bit)) & 1) as usize;
                    let color_offset = a | (b << 1);
                    if color_offset == 0 {
                        continue;
                    }

                    let x = hstart + bit;
                    if x >= width {
                        continue;
                    }

                    pixels[y * width + x] = palette_rows[y][color_base + color_offset];
                }
            }
        }
    }

    fn render_pixels(
        &mut self,
        chip_ram: &Ram,
        pixels: &mut [u32],
        width: usize,
        height: usize,
    ) -> RenderPalette {
        let base_state = self
            .frame_start_render_state
            .unwrap_or_else(|| self.capture_render_state());
        let (copper_color_events, render_state) =
            self.execute_copper_setup_with_events(chip_ram, base_state);
        let eff = Self::effective_render_state_from_snapshot(&render_state);
        self.last_effective_render_state = Some(eff);
        // Build the base palette for this frame by starting from the CPU-written values
        // (base_state.palette) and then applying COPPER color events that fired during
        // the "true" VBlank period (beam lines 0–25).
        //
        // Why: base_state.palette is captured from the live hardware registers at frame
        // end.  If a previous test (e.g. the DiagROM raster test) wrote COLOR00 via the
        // CPU, that stale value persists into the next test via base_state.palette.
        // The correct starting palette for the new test is established by the copper's
        // VBlank setup: for the RGB test the copper writes COLOR00=0x0000FF at beam
        // line=0, which should override any contamination from the raster test.
        //
        // Applying the copper VBlank events unconditionally ensures that each test's
        // copper can establish a clean base palette regardless of prior CPU writes.
        // In-display copper color events (line ≥ VSTRT) are still applied as per-scanline
        // changes on top of this base.
        //
        // Only COPPER events are applied here — CPU color writes retain strict per-scanline
        // semantics even when they happen in VBlank (beam_v ≤ 25).
        //
        // VBLANK_END_LINE (25): border events (lines ~26 to VSTRT-1) like KS1.3's
        // COLOR00=dark-gray at line 43 must not override CPU-written display-palette
        // values (KS1.3's CPU wrote COLOR00=white).
        const VBLANK_END_LINE: usize = 25;
        let mut base_colors = base_state.palette;
        for event in copper_color_events.iter().filter(|e| e.line <= VBLANK_END_LINE) {
            base_colors[event.index] = event.value;
        }
        // When both DIWSTRT and DIWSTOP are zero the display window has not been
        // configured yet (e.g. startup phase or between tests).  CPU color writes
        // (e.g. DiagROM writing VPOS to COLOR00 during startup rainbow) must still
        // be applied so the user sees them.  Copper events are still filtered to
        // VBlank-only (already applied to base_colors above).
        let display_active = render_state.diwstrt != 0 || render_state.diwstop != 0;
        // Separate CPU-written events (self.color_events, recorded in real-time) from
        // copper-simulated events so diagnostics can distinguish them.
        let cpu_events_count = self.color_events.len();
        let cpu_c0_count = self.color_events.iter().filter(|e| e.index == 0).count();
        let cpu_first = self.color_events.first().copied();
        let color_events = if display_active {
            let mut v = self.color_events.clone();
            v.extend(copper_color_events.clone());
            v
        } else {
            // Display window not configured: include CPU color events (startup
            // writes) but exclude copper events (already applied to base_colors).
            self.color_events.clone()
        };
        let bpl1pt = ((render_state.bplpth[0] as u32) << 16) | render_state.bplptl[0] as u32;
        let c0_event_count = color_events.iter().filter(|e| e.index == 0).count();
        let cop1_pc = ((self.agnus.cop1lch as u32) << 16) | self.agnus.cop1lcl as u32;
        let cop_dma = self.copper_dma_enabled();
        // Hash all base_colors (all palette entries) and all copper event line+value pairs so
        // that any change — including colors beyond index 2 or per-scanline copper mutations —
        // triggers a log line.
        let base_colors_hash: u32 = base_colors[..32]
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, &c)| {
                acc ^ c.wrapping_add((i as u32).wrapping_mul(0x9e3779b9))
            });
        let copper_events_hash: u32 = copper_color_events
            .iter()
            .fold(0u32, |acc, e| {
                acc ^ ((e.line as u32).wrapping_mul(0x517cc1b7))
                    ^ (e.value.wrapping_mul(0x27d4eb2f))
                    ^ ((e.index as u32) << 24)
            });
        // Hash the first row of each active bitplane — detects stale-interrupt chip-RAM
        // corruption of bitplane data even when the bitplane pointer is stable.
        let plane_count = Self::bitplane_count(render_state.bplcon0) as usize;
        let bpl_data_hash: u32 = (0..plane_count.min(6))
            .fold(0u32, |acc, p| {
                let pt = ((render_state.bplpth[p] as u32) << 16)
                    | render_state.bplptl[p] as u32;
                let row_hash = (0u32..8)
                    .fold(0u32, |a, i| {
                        a ^ (chip_ram.read_word(pt + i * 2).unwrap_or(0) as u32)
                            .wrapping_mul(0x9e3779b9u32.wrapping_add(i))
                    });
                acc ^ row_hash.wrapping_mul(0x517cc1b7u32.wrapping_add(p as u32))
            });
        // Hash the first control word of each sprite so position/enable changes show up.
        let spr_hash: u32 = (0..8usize).fold(0u32, |acc, s| {
            let pt = ((render_state.sprpth[s] as u32) << 16) | render_state.sprptl[s] as u32;
            let w0 = chip_ram.read_word(pt).unwrap_or(0) as u32;
            let w1 = chip_ram.read_word(pt + 2).unwrap_or(0) as u32;
            acc ^ w0.wrapping_mul(0x27d4eb2fu32.wrapping_add(s as u32))
                ^ w1.wrapping_mul(0x6c62272eu32.wrapping_add(s as u32))
        });
        let diag_sig = (
            cop_dma,
            cop1_pc,
            bpl1pt,
            render_state.diwstrt,
            render_state.bplcon0,
            base_colors_hash,
            copper_events_hash,
            cpu_events_count,
            bpl_data_hash,
            spr_hash,
        );
        if self.render_pixel_diag_signature != Some(diag_sig) {
            self.render_pixel_diag_signature = Some(diag_sig);
            let bpl1_w: Vec<u16> = (0..8)
                .map(|i| chip_ram.read_word(bpl1pt + i * 2).unwrap_or(0xDEAD))
                .collect();
            let hires = (render_state.bplcon0 & 0x8000) != 0;
            let word_width = self
                .ddf_word_width(&render_state, hires)
                .unwrap_or(1) as u32;
            let bytes_per_row = word_width * 2;
            let stride = bytes_per_row as i32 + render_state.bpl1mod as i16 as i32;
            let row_samples: Vec<u16> = (0..6)
                .map(|r| {
                    let row_addr = if stride >= 0 {
                        bpl1pt.wrapping_add(r * stride as u32)
                    } else {
                        bpl1pt.wrapping_sub(r * (-stride) as u32)
                    };
                    chip_ram.read_word(row_addr).unwrap_or(0xDEAD)
                })
                .collect();
            let c0_first_event = color_events.iter().find(|e| e.index == 0);
            let base_cols_str: String = base_colors[..8]
                .iter()
                .map(|c| format!("{:06X}", c))
                .collect::<Vec<_>>()
                .join(" ");
            let copper_ev_str: String = copper_color_events
                .iter()
                .map(|e| format!("(l={} i={} v={:06X})", e.line, e.index, e.value))
                .collect::<Vec<_>>()
                .join(" ");
            info!(
                "render diag: cop_dma={} cop1_pc=0x{:06X} \
                 diwstrt_hw=0x{:04X} diwstrt_used=0x{:04X} diwstop=0x{:04X} \
                 bplcon0=0x{:04X} planes={} bpl1mod={} \
                 base_hash=0x{:08X} copper_hash=0x{:08X} bpl_data_hash=0x{:08X} spr_hash=0x{:08X} \
                 base_colors=[{}] \
                 bpl1pt=0x{:06X} bytes_per_row={} stride={} \
                 bpl1_row0=[{:04X} {:04X} {:04X} {:04X} {:04X} {:04X} {:04X} {:04X}] \
                 row_starts=[{:04X} {:04X} {:04X} {:04X} {:04X} {:04X}] \
                 cpu_events={} cpu_c0={} cpu_first=(line={} idx={} val=0x{:06X}) \
                 c0_events={} c0_first=(line={} hpos={} val=0x{:06X}) \
                 color_events_total={} copper_events=[{}]",
                cop_dma,
                cop1_pc,
                base_state.diwstrt,
                render_state.diwstrt,
                render_state.diwstop,
                render_state.bplcon0,
                Self::bitplane_count(render_state.bplcon0),
                render_state.bpl1mod as i16,
                base_colors_hash,
                copper_events_hash,
                bpl_data_hash,
                spr_hash,
                base_cols_str,
                bpl1pt,
                bytes_per_row,
                stride,
                bpl1_w[0], bpl1_w[1], bpl1_w[2], bpl1_w[3],
                bpl1_w[4], bpl1_w[5], bpl1_w[6], bpl1_w[7],
                row_samples[0], row_samples[1], row_samples[2],
                row_samples[3], row_samples[4], row_samples[5],
                cpu_events_count,
                cpu_c0_count,
                cpu_first.map(|e| e.line).unwrap_or(999),
                cpu_first.map(|e| e.index).unwrap_or(999),
                cpu_first.map(|e| e.value).unwrap_or(0),
                c0_event_count,
                c0_first_event.map(|e| e.line).unwrap_or(999),
                c0_first_event.map(|e| e.hpos).unwrap_or(999),
                c0_first_event.map(|e| e.value).unwrap_or(0),
                color_events.len(),
                copper_ev_str,
            );
        }
        let color_events: Vec<_> = color_events
            .into_iter()
            .map(|event| ColorEvent {
                line: self.beam_v_to_frame_y(&render_state, event.line, height),
                hpos: self.beam_h_to_frame_x(&render_state, event.hpos, width),
                index: event.index,
                value: event.value,
            })
            .filter(|event| event.line < height)
            .collect();
        let (row_start_colors, palette_rows, row_events) =
            self.build_palette_rows(base_colors, height, color_events);

        self.render_background(pixels, width, height, &row_start_colors, &row_events);

        self.render_bitplanes(
            chip_ram,
            pixels,
            width,
            height,
            &palette_rows,
            &render_state,
        );
        self.render_sprites(
            chip_ram,
            pixels,
            width,
            height,
            &palette_rows,
            &render_state,
        );
        render_state.palette
    }

    pub fn render_frame(&mut self, chip_ram: &Ram, fb: &mut FrameBuffer) {
        let width = fb.width();
        let height = fb.height();
        let plane_count = Self::bitplane_count(self.denise.bplcon0);
        let bpl1pt = ((self.agnus.bplpth[0] as u32) << 16) | self.agnus.bplptl[0] as u32;
        let bpl1_sample = if plane_count > 0 {
            chip_ram.read_word(bpl1pt & !1).unwrap_or(0)
        } else {
            0
        };
        let signature = (
            self.regs.dmacon,
            self.denise.bplcon0,
            self.denise.bplcon1,
            self.agnus.diwstrt,
            self.agnus.diwstop,
            self.agnus.ddfstrt,
            self.agnus.ddfstop,
            self.denise.color[0],
            self.denise.color[1],
        );
        if self.last_render_debug_signature != Some(signature) {
            debug!(
                "render frame dmacon=0x{:04X} bplcon0=0x{:04X} bplcon1=0x{:04X} diw=0x{:04X}-0x{:04X} ddf=0x{:04X}-0x{:04X} plane_count={} bpl1pt=0x{:06X} bpl1[0]=0x{:04X} color0=0x{:03X} color1=0x{:03X}",
                self.regs.dmacon,
                self.denise.bplcon0,
                self.denise.bplcon1,
                self.agnus.diwstrt,
                self.agnus.diwstop,
                self.agnus.ddfstrt,
                self.agnus.ddfstop,
                plane_count,
                bpl1pt,
                bpl1_sample,
                self.denise.color[0],
                self.denise.color[1]
            );
            self.last_render_debug_signature = Some(signature);
        }
        let pixels = fb.pixels_mut();
        let copper_end_palette = self.render_pixels(chip_ram, pixels, width, height);
        self.frame_start_render_state = Some(self.capture_render_state());
        // Use the copper-simulated end-of-frame palette as the base for next frame.
        // The copper writes to render_state.palette (not self.denise.palette), so
        // self.denise.palette would retain CPU-written values and cause color bleed.
        self.frame_start_colors = copper_end_palette;
        self.color_events.clear();
    }
    /// Logs a compact render-state snapshot.  Call this on every VBlank even
    /// when no FrameBuffer is present so that headless runs still produce
    /// diagnostics.  Throttled internally: only fires when the signature
    /// (cop1_pc, dmacon, bplcon0, diwstrt, copper-event count) changes.
    pub fn log_headless_diag(&mut self, chip_ram: &Ram) {
        let cop1_pc = ((self.agnus.cop1lch as u32) << 16) | self.agnus.cop1lcl as u32;
        let copper_moves = self.collect_copper_moves(chip_ram);
        let color_event_count = copper_moves
            .iter()
            .filter(|e| (0x0180..=0x01BE).contains(&e.reg) && e.reg.is_multiple_of(2))
            .count();
        let bpl1pt = ((self.agnus.bplpth[0] as u32) << 16) | self.agnus.bplptl[0] as u32;
        let sig = (
            cop1_pc,
            self.regs.dmacon,
            self.denise.bplcon0,
            self.agnus.diwstrt,
            color_event_count,
            bpl1pt,
        );
        if self.headless_diag_sig != Some(sig) {
            self.headless_diag_sig = Some(sig);
            let first_color = copper_moves
                .iter()
                .filter(|e| (0x0180..=0x01BE).contains(&e.reg) && e.reg.is_multiple_of(2))
                .next();
            info!(
                "headless diag: cop1_pc=0x{:06X} dmacon=0x{:04X} bplcon0=0x{:04X} \
                 planes={} diwstrt=0x{:04X} diwstop=0x{:04X} \
                 bpl1pt=0x{:06X} copper_events={} \
                 first_color=(line={} reg=0x{:04X} val=0x{:04X})",
                cop1_pc,
                self.regs.dmacon,
                self.denise.bplcon0,
                Self::bitplane_count(self.denise.bplcon0),
                self.agnus.diwstrt,
                self.agnus.diwstop,
                bpl1pt,
                color_event_count,
                first_color.map(|e| e.line).unwrap_or(999),
                first_color.map(|e| e.reg).unwrap_or(0),
                first_color.map(|e| e.value).unwrap_or(0),
            );
        }
    }

    pub fn power_on(&mut self) {
        self.regs = CustomRegs::default();
        self.serialdevice.power_on_state();
        self.frame_start_render_state = None;
        self.frame_start_colors = [0; 256];
        self.color_events.clear();
        self.last_effective_render_state = None;
        self.headless_diag_sig = None;
    }

    pub fn warm_reset(&mut self) {
        self.regs = CustomRegs::default();
        self.serialdevice.warm_reset_state();
        self.frame_start_render_state = None;
        self.frame_start_colors = [0; 256];
        self.color_events.clear();
        self.last_effective_render_state = None;
        self.headless_diag_sig = None;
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
            // Minimal bring-up stub: Kickstart expects a keyboard power-up byte in
            // SERDATR very early. Once it acknowledges the serial interrupt (CLEAR),
            // drop back to an idle transmitter/no-data state.
            if (mask & 0x0800) != 0 {
                self.serialdevice.ack_rx();
            }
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
            self.denise.bplcon3 &= !mask;
        }
        self.denise.bplcon0 = value;
    }

    fn word_value(&self, reg: u32, access: WordAccess) -> Option<u16> {
        Some(match reg {
            0x0000..=0xEFFF => 0x00,
            0xF000 => self.agnus.bltadat,
            0xF002 => self.read_dmaconr(),
            0xF004 => self.agnus.read_vposr(),
            0xF006 => self.agnus.read_vhposr(),
            0xF008 => self.read_dskdatr(),
            0xF00A => self.regs.joy0dat,
            0xF00C => self.regs.joy1dat,
            0xF00E => self.regs.clxdat,
            0xF010 => self.regs.adkcon,
            0xF012 => self.regs.pot0dat,
            0xF014 => self.regs.pot1dat,
            0xF016 => self.regs.potinp,
            0xF018 => self.serialdevice.read_serdatr(),
            0xF020 => self.regs.dskpth,
            0xF022 => self.regs.dskptl,
            0xF024 => self.regs.dsklen,
            0xF026 => self.regs.dskdat,
            0xF028 => self.regs.refptr,

            0xF01A => self.read_dskbytr(),
            0xF01C => self.regs.intena,
            0xF01E => self.regs.intreq,

            0xF02A if access == WordAccess::MergeWrite => self.agnus.vposw,
            0xF02C if access == WordAccess::MergeWrite => self.agnus.vhposw,
            0xF02E if access == WordAccess::MergeWrite => self.agnus.copcon,
            0xF030 => self.serialdevice.read_serdatr(),
            0xF032 if access == WordAccess::MergeWrite => self.regs.serper,
            0xF034 if access == WordAccess::MergeWrite => self.regs.potgo,
            0xF036 => self.regs.joytest,
            0xF038 => self.regs.strequ,
            0xF03A => self.regs.strvbl,
            0xF03C => self.regs.strhor,
            0xF03E => self.regs.strlong,
            0xF040 if access == WordAccess::MergeWrite => self.agnus.bltcon0,
            0xF042 if access == WordAccess::MergeWrite => self.agnus.bltcon1,
            0xF044 if access == WordAccess::MergeWrite => self.agnus.bltafwm,
            0xF046 if access == WordAccess::MergeWrite => self.agnus.bltalwm,
            0xF048 if access == WordAccess::MergeWrite => self.agnus.bltcpth,
            0xF04A if access == WordAccess::MergeWrite => self.agnus.bltcptl,
            0xF04C if access == WordAccess::MergeWrite => self.agnus.bltbpth,
            0xF04E if access == WordAccess::MergeWrite => self.agnus.bltbptl,
            0xF050 if access == WordAccess::MergeWrite => self.agnus.bltapth,
            0xF052 if access == WordAccess::MergeWrite => self.agnus.bltaptl,
            0xF054 if access == WordAccess::MergeWrite => self.agnus.bltdpth,
            0xF056 if access == WordAccess::MergeWrite => self.agnus.bltdptl,
            0xF058 if access == WordAccess::MergeWrite => self.agnus.bltsize,
            0xF05A if access == WordAccess::MergeWrite => self.agnus.bltcon0l,
            0xF05C if access == WordAccess::MergeWrite => self.agnus.bltsizv,
            0xF05E if access == WordAccess::MergeWrite => self.agnus.bltsizh,
            0xF060 if access == WordAccess::MergeWrite => self.agnus.bltcmod,
            0xF062 if access == WordAccess::MergeWrite => self.agnus.bltbmod,
            0xF064 if access == WordAccess::MergeWrite => self.agnus.bltamod,
            0xF066 if access == WordAccess::MergeWrite => self.agnus.bltdmod,
            0xF068 => 0x00, // What is this reg?
            0xF06A => 0x00, // What is this reg?
            0xF06C => 0x00, // What is this reg?
            0xF06E => 0x00, // What is this reg?
            0xF070 if access == WordAccess::MergeWrite => self.agnus.bltcdat,
            0xF072 if access == WordAccess::MergeWrite => self.agnus.bltbdat,
            0xF074 if access == WordAccess::MergeWrite => self.agnus.bltadat,
            0xF076 => 0x00,
            0xF078 => self.agnus.sprhdat,
            0xF07A => self.agnus.bplhdat,
            0xF07C => self.agnus.deniseid,
            0xF07E if access == WordAccess::BusRead => 0,
            0xF07E => self.regs.dsksync,
            0xF080 if access == WordAccess::MergeWrite => self.agnus.cop1lch,
            0xF082 if access == WordAccess::MergeWrite => self.agnus.cop1lcl,
            0xF084 if access == WordAccess::MergeWrite => self.agnus.cop2lch,
            0xF086 if access == WordAccess::MergeWrite => self.agnus.cop2lcl,
            0xF088 => self.regs.copjmp1,
            0xF08A => self.regs.copjmp2,
            0xF08C => self.regs.copins,
            0xF08E if access == WordAccess::MergeWrite => self.agnus.diwstrt,
            0xF090 if access == WordAccess::MergeWrite => self.agnus.diwstop,
            0xF092 if access == WordAccess::MergeWrite => self.agnus.ddfstrt,
            0xF094 if access == WordAccess::MergeWrite => self.agnus.ddfstop,
            0xF096 if access == WordAccess::BusRead => 0,
            0xF096 if access == WordAccess::MergeWrite => self.regs.dmacon,
            0xF098 if access == WordAccess::MergeWrite => self.regs.clxcon,
            0xF09A if access == WordAccess::BusRead => 0,
            0xF09A if access == WordAccess::MergeWrite => self.regs.intena,
            0xF09C if access == WordAccess::MergeWrite => self.regs.intreq,
            0xF09E if access == WordAccess::BusRead => 0,
            0xF09E => self.regs.adkcon,
            0xF0A0 => self.regs.aud[0].lch,
            0xF0A2 => self.regs.aud[0].lcl,
            0xF0A4 => self.regs.aud[0].len,
            0xF0A6 => self.regs.aud[0].per,
            0xF0A8 => self.regs.aud[0].vol,
            0xF0AA => self.regs.aud[0].dat,
            0xF0AC => 0x00,
            0xF0AE => 0x00,
            0xF0B0 => self.regs.aud[1].lch,
            0xF0B2 => self.regs.aud[1].lcl,
            0xF0B4 => self.regs.aud[1].len,
            0xF0B6 => self.regs.aud[1].per,
            0xF0B8 => self.regs.aud[1].vol,
            0xF0BA => self.regs.aud[1].dat,
            0xF0BC => 0x00,
            0xF0BE => 0x00,
            0xF0C0 => self.regs.aud[2].lch,
            0xF0C2 => self.regs.aud[2].lcl,
            0xF0C4 => self.regs.aud[2].len,
            0xF0C6 => self.regs.aud[2].per,
            0xF0C8 => self.regs.aud[2].vol,
            0xF0CA => self.regs.aud[2].dat,
            0xF0CC => 0x00,
            0xF0CE => 0x00,
            0xF0D0 => self.regs.aud[3].lch,
            0xF0D2 => self.regs.aud[3].lcl,
            0xF0D4 => self.regs.aud[3].len,
            0xF0D6 => self.regs.aud[3].per,
            0xF0D8 => self.regs.aud[3].vol,
            0xF0DA => self.regs.aud[3].dat,
            0xF0DC => 0x00,
            0xF0DE => 0x00,
            0xF100 if access == WordAccess::MergeWrite => self.denise.bplcon0,
            0xF102 if access == WordAccess::MergeWrite => self.denise.bplcon1,
            0xF104 if access == WordAccess::MergeWrite => self.denise.bplcon2,
            0xF106 if access == WordAccess::MergeWrite => self.denise.bplcon3,
            0xF108 if access == WordAccess::MergeWrite => self.agnus.bpl1mod,
            0xF10A if access == WordAccess::MergeWrite => self.agnus.bpl2mod,
            0xF10C if access == WordAccess::MergeWrite => self.denise.bplcon4,
            0xF10E => self.regs.clxcon2,
            0xF1C0 => self.agnus.htotal,
            0xF1C2 => self.agnus.hsstop,
            0xF1C4 => self.agnus.hbstrt,
            0xF1C6 => self.agnus.hbstop,
            0xF1C8 => self.agnus.vtotal,
            0xF1CA => self.agnus.vsstop,
            0xF1CC => self.agnus.vbstrt,
            0xF1CE => self.agnus.vbstop,
            0xF1D0 => self.agnus.sprhstrt,
            0xF1D2 => self.agnus.sprhstop,
            0xF1D4 => self.agnus.bplhstrt,
            0xF1D6 => self.agnus.bplhstop,
            0xF1D8 => self.agnus.sprhstrt,
            0xF1DA => self.agnus.hhposr,
            0xF1DC => self.agnus.beamcon0,
            0xF1DE => self.agnus.hsstrt,
            0xF1E0 => self.agnus.vsstrt,
            0xF1E2 => self.agnus.hcenter,
            0xF1E4 => self.agnus.diwhigh,
            0xF1E6 => self.agnus.bplhmod,
            0xF1E8 => self.agnus.sprhpth,
            0xF1EA => self.agnus.sprhptl,
            0xF1EC => self.agnus.bplhpth,
            0xF1EE => self.agnus.bplhptl,
            0xF1F0 => 0x00,
            0xF1F2 => 0x00,
            0xF1F4 => 0x00,
            0xF1F6 => 0x00,
            0xF1F8 => 0x00,
            0xF1FA => 0x00,
            0xF1FC => self.regs.fmode,
            0xF1FE => 0x00,
            0xF200..=0xFFFF => 0x00,
            0xF0E0..=0xF0FE if reg.is_multiple_of(2) => {
                let idx = ((reg - 0xF0E0) / 4) as usize;
                if (reg - 0xF0E0).is_multiple_of(4) {
                    self.agnus.bplpth[idx]
                } else {
                    self.agnus.bplptl[idx]
                }
            }
            0xF110..=0xF11E if reg.is_multiple_of(2) => {
                let idx = ((reg - 0xF110) / 2) as usize;
                self.denise.bpldat[idx]
            }
            0xF120..=0xF13E if reg.is_multiple_of(2) => {
                let sprite = ((reg - 0xF120) / 4) as usize;
                if (reg - 0xF120).is_multiple_of(4) {
                    self.agnus.spr[sprite].pth
                } else {
                    self.agnus.spr[sprite].ptl
                }
            }
            0xF140..=0xF17E if reg.is_multiple_of(2) => {
                let sprite = ((reg - 0xF140) / 8) as usize;
                let subreg = (reg - 0xF140) % 8;
                match subreg {
                    0x0 => self.agnus.spr[sprite].pos,
                    0x2 => self.agnus.spr[sprite].ctl,
                    0x4 => self.agnus.spr[sprite].data,
                    0x6 => self.agnus.spr[sprite].datb,
                    _ => unreachable!(),
                }
            }
            0xF180..=0xF1BE if reg.is_multiple_of(2) => {
                let idx = ((reg - 0xF180) / 2) as usize;
                self.denise.color[idx]
            }
            _ => return None,
        })
    }

    pub fn read_word(&self, addr: u32) -> Result<u16, BusError> {
        let reg = addr & 0xFFFF;
        self.word_value(reg, WordAccess::BusRead)
            .or_else(|| self.word_value(reg, WordAccess::MergeWrite))
            .ok_or(BusError::UnmappedRead { addr, size: 2 })
    }

    pub fn read_byte(&self, addr: u32) -> Result<u8, BusError> {
        let word_addr = addr & !1;
        let word = self.read_word(word_addr)?;

        Ok(if addr & 1 == 0 {
            (word >> 8) as u8
        } else {
            word as u8
        })
    }

    pub fn write_byte(&mut self, addr: u32, value: u8) -> Result<(), BusError> {
        let word_addr = addr & !1;
        let reg = word_addr & 0xFFFF;

        if (0xF180..=0xF1BE).contains(&reg) && reg.is_multiple_of(2) && (addr & 1) != 0 {
            let duplicated = ((value as u16) << 8) | value as u16;
            return self.write_word(word_addr, duplicated);
        }

        let current =
            self.word_value(reg, WordAccess::MergeWrite)
                .ok_or(BusError::UnmappedWrite {
                    addr,
                    size: 1,
                    value: value as u32,
                })?;

        let merged = if addr & 1 == 0 {
            ((value as u16) << 8) | (current & 0x00FF)
        } else {
            (current & 0xFF00) | value as u16
        };

        if Self::should_trace_display_reg(reg) {
            self.trace_display_write(1, addr, current, merged);
        }

        self.write_word(word_addr, merged)
    }

    pub fn write_word(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        let reg = addr & 0xFFFF;
        if Self::should_trace_display_reg(reg) {
            if let Some(old) = self.word_value(reg, WordAccess::MergeWrite) {
                self.trace_display_write(2, addr, old, value);
            }
        }
        match reg {
            0xF020 => {
                info!("DSKPTH: 0x{value:04X}");
                self.regs.dskpth = value
            }
            0xF022 => {
                info!("DSKPTL: 0x{value:04X}");
                self.regs.dskptl = value
            }
            0xF02A => self.agnus.vposw = value,
            0xF02C => self.agnus.vhposw = value,
            0xF02E => self.agnus.copcon = value,
            0xF024 => self.write_dsklen(value),
            0xF026 => self.regs.dskdat = value,
            0xF030 => self.serialdevice.write_serdat(value),
            0xF032 => self.regs.serper = value,
            0xF034 => self.regs.potgo = value,
            0xF040 => self.agnus.bltcon0 = value,
            0xF042 => self.agnus.bltcon1 = value,
            0xF044 => self.agnus.bltafwm = value,
            0xF046 => self.agnus.bltalwm = value,
            0xF048 => self.agnus.bltcpth = value,
            0xF04A => self.agnus.bltcptl = value,
            0xF04C => self.agnus.bltbpth = value,
            0xF04E => self.agnus.bltbptl = value,
            0xF050 => self.agnus.bltapth = value,
            0xF052 => self.agnus.bltaptl = value,
            0xF054 => self.agnus.bltdpth = value,
            0xF056 => self.agnus.bltdptl = value,
            0xF058 => {
                self.agnus.bltsize = value;
                self.start_blit();
            }
            0xF05A => self.agnus.bltcon0l = value,
            0xF05C => self.agnus.bltsizv = value,
            0xF05E => self.agnus.bltsizh = value,
            0xF060 => self.agnus.bltcmod = value,
            0xF062 => self.agnus.bltbmod = value,
            0xF064 => self.agnus.bltamod = value,
            0xF066 => self.agnus.bltdmod = value,
            0xF070 => self.agnus.bltcdat = value,
            0xF072 => self.agnus.bltbdat = value,
            0xF074 => self.agnus.bltadat = value,
            0xF080 => {
                debug!("COP1LCH <= 0x{value:04X}");
                self.agnus.cop1lch = value
            }

            0xF082 => {
                debug!("COP1LCL <= 0x{value:04X}");
                self.agnus.cop1lcl = value
            }
            0xF084 => {
                debug!("COP2LCH <= 0x{value:04X}");
                self.agnus.cop2lch = value
            }
            0xF086 => {
                debug!("COP2LCL <= 0x{value:04X}");
                self.agnus.cop2lcl = value
            }
            0xF08E => {
                debug!("DIWSTRT <= 0x{value:04X}");
                self.agnus.diwstrt = value
            }
            0xF090 => {
                debug!("DIWSTOP <= 0x{value:04X}");
                self.agnus.diwstop = value
            }
            0xF092 => {
                debug!("DDFSTRT <= 0x{value:04X}");
                self.agnus.ddfstrt = value
            }
            0xF094 => {
                debug!("DDFSTOP <= 0x{value:04X}");
                self.agnus.ddfstop = value
            }
            0xF096 => {
                debug!("DMACON <= 0x{value:04X}");
                self.write_dmacon(value)
            }
            0xF09A => self.write_intena(value),
            0xF09C => self.write_intreq(value),
            0xF09E => self.regs.adkcon = value,
            0xF0A6 => self.regs.aud[0].per = value,
            0xF0A8 => self.regs.aud[0].vol = value,
            0xF0AA => self.regs.aud[0].dat = value,
            0xF0B6 => self.regs.aud[1].per = value,
            0xF0B8 => self.regs.aud[1].vol = value,
            0xF0BA => self.regs.aud[1].dat = value,
            0xF0C6 => self.regs.aud[2].per = value,
            0xF0C8 => self.regs.aud[2].vol = value,
            0xF0CA => self.regs.aud[2].dat = value,
            0xF0D6 => self.regs.aud[2].per = value,
            0xF0D8 => self.regs.aud[2].vol = value,
            0xF0DA => self.regs.aud[2].dat = value,
            0xF100 => {
                debug!("BPLCON0 <= 0x{value:04X}");
                self.write_bplcon0(value)
            }
            0xF102 => {
                debug!("BPLCON1 <= 0x{value:04X}");
                self.denise.bplcon1 = value
            }
            0xF104 => {
                debug!("BPLCON2 <= 0x{value:04X}");
                self.denise.bplcon2 = value
            }
            0xF106 => self.denise.bplcon3 = value,
            0xF108 => {
                debug!("BPL1MOD <= 0x{value:04X}");
                self.agnus.bpl1mod = value
            }
            0xF10A => {
                debug!("BPL2MOD <= 0x{value:04X}");
                self.agnus.bpl2mod = value
            }
            0xF0E0..=0xF0FE if reg.is_multiple_of(2) => {
                let idx = ((reg - 0xF0E0) / 4) as usize;
                if (reg - 0xF0E0).is_multiple_of(4) {
                    debug!("BPL{}PTH <= 0x{value:04X}", idx + 1);
                    self.agnus.bplpth[idx] = value;
                } else {
                    debug!("BPL{}PTL <= 0x{value:04X}", idx + 1);
                    self.agnus.bplptl[idx] = value;
                }
            }
            0xF120..=0xF13E if reg.is_multiple_of(2) => {
                let sprite = ((reg - 0xF120) / 4) as usize;
                if (reg - 0xF120).is_multiple_of(4) {
                    self.agnus.spr[sprite].pth = value;
                } else {
                    self.agnus.spr[sprite].ptl = value;
                }
            }
            0xF110..=0xF11E if reg.is_multiple_of(2) => {
                let idx = ((reg - 0xF110) / 2) as usize;
                self.denise.bpldat[idx] = value;
            }
            0xF140..=0xF17E if reg.is_multiple_of(2) => {
                let sprite = ((reg - 0xF140) / 8) as usize;
                let subreg = (reg - 0xF140) % 8;
                match subreg {
                    0x0 => self.agnus.spr[sprite].pos = value,
                    0x2 => self.agnus.spr[sprite].ctl = value,
                    0x4 => self.agnus.spr[sprite].data = value,
                    0x6 => self.agnus.spr[sprite].datb = value,
                    _ => unreachable!(),
                }
            }
            0xF180..=0xF1BE if reg.is_multiple_of(2) => {
                let color_reg = ((reg - 0xF180) / 2) as usize;
                let color_value = value & 0x0FFF;
                if color_reg <= 1 {
                    debug!("COLOR{:02} <= 0x{color_value:03X}", color_reg);
                }
                let use_extended_palette = Self::uses_extended_palette_from_regs(
                    self.denise.bplcon0,
                    self.denise.bplcon4,
                    self.regs.fmode,
                );
                let palette_index = Self::palette_index_for_color_reg(
                    self.denise.bplcon3,
                    color_reg,
                    use_extended_palette,
                );
                let (_, palette_color) = Self::resolve_palette_write(
                    self.denise.bplcon0,
                    self.denise.bplcon3,
                    self.denise.bplcon4,
                    self.regs.fmode,
                    color_reg,
                    self.denise.palette[palette_index],
                    color_value,
                );
                self.color_events.push(ColorEvent {
                    line: self.agnus.beam_v.min(255) as usize,
                    hpos: self.agnus.beam_h as usize,
                    index: palette_index,
                    value: palette_color,
                });
                self.denise.color[color_reg] = color_value;
                self.denise.palette[palette_index] = palette_color;
            }
            0xF1DC => self.agnus.beamcon0 = value,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copper_setup_applies_initial_move_list() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);

        custom.regs.dmacon = 0x0200 | 0x0080;
        custom.agnus.cop1lch = 0x0000;
        custom.agnus.cop1lcl = 0x0100;

        chip_ram.write_word(0x0100, 0x00E0).unwrap();
        chip_ram.write_word(0x0102, 0x1234).unwrap();
        chip_ram.write_word(0x0104, 0x00E2).unwrap();
        chip_ram.write_word(0x0106, 0x5678).unwrap();
        chip_ram.write_word(0x0108, 0xFFFF).unwrap();
        chip_ram.write_word(0x010A, 0xFFFE).unwrap();

        custom.execute_copper_setup(&chip_ram);

        assert_eq!(custom.agnus.bplpth[0], 0x1234);
        assert_eq!(custom.agnus.bplptl[0], 0x5678);
    }

    #[test]
    fn copper_setup_follows_copjmp2() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);

        custom.regs.dmacon = 0x0200 | 0x0080;
        custom.agnus.cop1lch = 0x0000;
        custom.agnus.cop1lcl = 0x0100;
        custom.agnus.cop2lch = 0x0000;
        custom.agnus.cop2lcl = 0x0200;

        chip_ram.write_word(0x0100, 0x0C01).unwrap();
        chip_ram.write_word(0x0102, 0xFFFE).unwrap();
        chip_ram.write_word(0x0104, 0x008A).unwrap();
        chip_ram.write_word(0x0106, 0x0000).unwrap();

        chip_ram.write_word(0x0200, 0x0180).unwrap();
        chip_ram.write_word(0x0202, 0x0F00).unwrap();
        chip_ram.write_word(0x0204, 0xFFFF).unwrap();
        chip_ram.write_word(0x0206, 0xFFFE).unwrap();

        custom.execute_copper_setup(&chip_ram);

        assert_eq!(custom.denise.color[0], 0x0F00);
    }

    #[test]
    fn copper_setup_respects_wait_ordering() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);

        custom.regs.dmacon = 0x0200 | 0x0080;
        custom.agnus.cop1lch = 0x0000;
        custom.agnus.cop1lcl = 0x0100;

        chip_ram.write_word(0x0100, 0x0180).unwrap();
        chip_ram.write_word(0x0102, 0x0111).unwrap();
        chip_ram.write_word(0x0104, 0x0A01).unwrap();
        chip_ram.write_word(0x0106, 0xFFFE).unwrap();
        chip_ram.write_word(0x0108, 0x0180).unwrap();
        chip_ram.write_word(0x010A, 0x0222).unwrap();
        chip_ram.write_word(0x010C, 0x0501).unwrap();
        chip_ram.write_word(0x010E, 0xFFFE).unwrap();
        chip_ram.write_word(0x0110, 0x0180).unwrap();
        chip_ram.write_word(0x0112, 0x0333).unwrap();
        chip_ram.write_word(0x0114, 0xFFFF).unwrap();
        chip_ram.write_word(0x0116, 0xFFFE).unwrap();

        custom.execute_copper_setup(&chip_ram);

        assert_eq!(custom.denise.color[0], 0x0222);
    }

    #[test]
    fn blitter_executes_simple_a_to_d_copy() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x80000);

        custom.regs.dmacon = 0x0200 | 0x0040;
        custom.agnus.bltcon0 = 0x09F0;
        custom.agnus.bltcon1 = 0x0000;
        custom.agnus.bltafwm = 0xFFFF;
        custom.agnus.bltalwm = 0xFFFF;
        custom.agnus.bltapth = 0x0000;
        custom.agnus.bltaptl = 0x0100;
        custom.agnus.bltdpth = 0x0000;
        custom.agnus.bltdptl = 0x0200;
        custom.agnus.bltsize = 0x0041;

        chip_ram.write_word(0x0100, 0xA55A).unwrap();

        custom.execute_blit(&mut chip_ram);

        assert_eq!(chip_ram.read_word(0x0200).unwrap(), 0xA55A);
        assert_ne!(custom.regs.intreq & Custom::INTF_BLIT, 0);
    }

    #[test]
    fn blitter_executes_descending_a_to_d_copy() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x80000);

        custom.regs.dmacon = 0x0200 | 0x0040;
        custom.agnus.bltcon0 = 0x09F0;
        custom.agnus.bltcon1 = 0x0002;
        custom.agnus.bltafwm = 0xFFFF;
        custom.agnus.bltalwm = 0xFFFF;
        custom.agnus.bltapth = 0x0000;
        custom.agnus.bltaptl = 0x0102;
        custom.agnus.bltdpth = 0x0000;
        custom.agnus.bltdptl = 0x0202;
        custom.agnus.bltsize = 0x0042;

        chip_ram.write_word(0x0100, 0x1122).unwrap();
        chip_ram.write_word(0x0102, 0x3344).unwrap();

        custom.execute_blit(&mut chip_ram);

        assert_eq!(chip_ram.read_word(0x0200).unwrap(), 0x1122);
        assert_eq!(chip_ram.read_word(0x0202).unwrap(), 0x3344);
        assert_ne!(custom.regs.intreq & Custom::INTF_BLIT, 0);
    }

    #[test]
    fn blitter_uses_bltbdat_as_initial_shift_register_state() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x80000);

        custom.regs.dmacon = Custom::DMAF_MASTER | Custom::DMAF_BLITTER;
        custom.agnus.bltcon0 = 0x05CC; // B -> D
        custom.agnus.bltcon1 = 0x4000; // B shift = 4
        custom.agnus.bltbdat = 0x000F;
        custom.agnus.bltbpth = 0x0000;
        custom.agnus.bltbptl = 0x0100;
        custom.agnus.bltdpth = 0x0000;
        custom.agnus.bltdptl = 0x0200;
        custom.agnus.bltsize = 0x0041;

        chip_ram.write_word(0x0100, 0x0000).unwrap();

        custom.execute_blit(&mut chip_ram);

        assert_eq!(chip_ram.read_word(0x0200).unwrap(), 0xF000);
    }

    #[test]
    fn blitter_executes_horizontal_line_mode_blit() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x80000);

        custom.regs.dmacon = Custom::DMAF_MASTER | Custom::DMAF_BLITTER;
        custom.agnus.bltcon0 = 0x0BCA;
        custom.agnus.bltcon1 = 0x0019;
        custom.agnus.bltbdat = 0xFFFF;
        custom.agnus.bltaptl = 0xFFFD;
        custom.agnus.bltbmod = 0x0000;
        custom.agnus.bltamod = 0xFFFA;
        custom.agnus.bltcpth = 0x0000;
        custom.agnus.bltcptl = 0x0100;
        custom.agnus.bltdpth = 0x0000;
        custom.agnus.bltdptl = 0x0100;
        custom.agnus.bltcmod = 0x0002;
        custom.agnus.bltdmod = 0x0002;
        custom.agnus.bltsize = (4 << 6) | 2;

        custom.execute_blit(&mut chip_ram);

        assert_eq!(chip_ram.read_word(0x0100).unwrap(), 0xF000);
    }

    #[test]
    fn blitter_executes_vertical_line_mode_blit() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x80000);

        custom.regs.dmacon = Custom::DMAF_MASTER | Custom::DMAF_BLITTER;
        custom.agnus.bltcon0 = 0x0BCA;
        custom.agnus.bltcon1 = 0x0011;
        custom.agnus.bltbdat = 0xFFFF;
        custom.agnus.bltaptl = 0xFFFD;
        custom.agnus.bltbmod = 0x0000;
        custom.agnus.bltamod = 0xFFFA;
        custom.agnus.bltcpth = 0x0000;
        custom.agnus.bltcptl = 0x0100;
        custom.agnus.bltdpth = 0x0000;
        custom.agnus.bltdptl = 0x0100;
        custom.agnus.bltcmod = 0x0002;
        custom.agnus.bltdmod = 0x0002;
        custom.agnus.bltsize = (4 << 6) | 2;

        custom.execute_blit(&mut chip_ram);

        assert_eq!(chip_ram.read_word(0x0100).unwrap(), 0x8000);
        assert_eq!(chip_ram.read_word(0x0102).unwrap(), 0x8000);
        assert_eq!(chip_ram.read_word(0x0104).unwrap(), 0x8000);
        assert_eq!(chip_ram.read_word(0x0106).unwrap(), 0x8000);
    }

    #[test]
    fn blitter_executes_diagonal_line_mode_blit() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x80000);

        custom.regs.dmacon = Custom::DMAF_MASTER | Custom::DMAF_BLITTER;
        custom.agnus.bltcon0 = 0x0BCA;
        custom.agnus.bltcon1 = 0x0049;
        custom.agnus.bltbdat = 0xFFFF;
        custom.agnus.bltaptl = 0x0003;
        custom.agnus.bltbmod = 0x0006;
        custom.agnus.bltamod = 0x0000;
        custom.agnus.bltcpth = 0x0000;
        custom.agnus.bltcptl = 0x0100;
        custom.agnus.bltdpth = 0x0000;
        custom.agnus.bltdptl = 0x0100;
        custom.agnus.bltcmod = 0x0002;
        custom.agnus.bltdmod = 0x0002;
        custom.agnus.bltsize = (4 << 6) | 2;

        custom.execute_blit(&mut chip_ram);

        assert_eq!(chip_ram.read_word(0x0100).unwrap(), 0x8000);
        assert_eq!(chip_ram.read_word(0x0102).unwrap(), 0x4000);
        assert_eq!(chip_ram.read_word(0x0104).unwrap(), 0x2000);
        assert_eq!(chip_ram.read_word(0x0106).unwrap(), 0x1000);
    }

    #[test]
    fn blitter_line_mode_onedot_draws_one_pixel_per_row_for_shallow_lines() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x80000);

        custom.regs.dmacon = Custom::DMAF_MASTER | Custom::DMAF_BLITTER;
        custom.agnus.bltcon0 = 0x0BCA;
        custom.agnus.bltcon1 = 0x001B; // line mode, onedot, code 6 (x-major right/up)
        custom.agnus.bltbdat = 0xFFFF;
        custom.agnus.bltaptl = 0xFFFD;
        custom.agnus.bltbmod = 0x0000;
        custom.agnus.bltamod = 0xFFFA;
        custom.agnus.bltcpth = 0x0000;
        custom.agnus.bltcptl = 0x0100;
        custom.agnus.bltdpth = 0x0000;
        custom.agnus.bltdptl = 0x0100;
        custom.agnus.bltcmod = 0x0002;
        custom.agnus.bltdmod = 0x0002;
        custom.agnus.bltsize = (4 << 6) | 2;

        custom.execute_blit(&mut chip_ram);

        assert_eq!(chip_ram.read_word(0x0100).unwrap(), 0x8000);
    }

    #[test]
    fn copper_setup_ignores_interrupt_register_writes() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);

        custom.regs.dmacon = 0x0200 | 0x0080;
        custom.agnus.cop1lch = 0x0000;
        custom.agnus.cop1lcl = 0x0100;
        custom.regs.intena = 0x4020;
        custom.regs.intreq = 0x0020;

        chip_ram.write_word(0x0100, 0x009A).unwrap();
        chip_ram.write_word(0x0102, 0xC000).unwrap();
        chip_ram.write_word(0x0104, 0x009C).unwrap();
        chip_ram.write_word(0x0106, 0x0020).unwrap();
        chip_ram.write_word(0x0108, 0x0180).unwrap();
        chip_ram.write_word(0x010A, 0x0F00).unwrap();
        chip_ram.write_word(0x010C, 0xFFFF).unwrap();
        chip_ram.write_word(0x010E, 0xFFFE).unwrap();

        custom.execute_copper_setup(&chip_ram);

        assert_eq!(custom.regs.intena, 0x4020);
        assert_eq!(custom.regs.intreq, 0x0020);
        assert_eq!(custom.denise.color[0], 0x0F00);
    }

    #[test]
    fn sprite_pointer_writes_are_latched() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));

        custom.write_word(0x00DFF120, 0x0012).unwrap();
        custom.write_word(0x00DFF122, 0x3456).unwrap();

        assert_eq!(custom.agnus.spr[0].pth, 0x0012);
        assert_eq!(custom.agnus.spr[0].ptl, 0x3456);
    }

    #[test]
    fn sprite_overlay_renders_from_dma_pointer() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 32 * 8];

        custom.regs.dmacon = Custom::DMAF_MASTER | Custom::DMAF_SPRITE;
        custom.denise.color[0] = 0x000;
        custom.denise.color[17] = 0xFFF;
        custom.agnus.diwstrt = 0x0001;
        custom.agnus.diwstop = 0xFF01;
        custom.agnus.spr[0].ptl = 0x0020;

        chip_ram.write_word(0x0020, 0x0102).unwrap();
        chip_ram.write_word(0x0022, 0x0200).unwrap();
        chip_ram.write_word(0x0024, 0x8000).unwrap();
        chip_ram.write_word(0x0026, 0x0000).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 32, 8);

        assert_eq!(pixels[1 * 32 + 4], amiga_rgb12_to_u32(0xFFF));
    }

    #[test]
    fn lowres_bitplane_pixels_are_doubled_horizontally() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 32];

        custom.regs.dmacon = Custom::DMAF_BITPLANE;
        custom.denise.bplcon0 = 0x1000; // 1 bitplane, lowres
        custom.denise.color[0] = 0x000;
        custom.denise.color[1] = 0xFFF;
        custom.agnus.diwstrt = 0x0001;
        custom.agnus.diwstop = 0xFF01;
        custom.agnus.bplptl[0] = 0x0020;

        chip_ram.write_word(0x0020, 0x8000).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 32, 1);

        assert_eq!(pixels[0], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[1], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[2], amiga_rgb12_to_u32(0x000));
    }

    #[test]
    fn hires_bitplane_scroll_uses_bplcon1_odd_plane_nibble() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 32];

        custom.regs.dmacon = Custom::DMAF_BITPLANE;
        custom.denise.bplcon0 = 0x9000; // 1 bitplane, hires
        custom.denise.bplcon1 = 0x0001; // odd plane scroll by 1 pixel
        custom.denise.color[0] = 0x000;
        custom.denise.color[1] = 0xFFF;
        custom.agnus.diwstrt = 0x0001;
        custom.agnus.diwstop = 0xFF01;
        custom.agnus.bplptl[0] = 0x0020;

        chip_ram.write_word(0x0020, 0x8000).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 32, 1);

        assert_eq!(pixels[0], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[1], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[2], amiga_rgb12_to_u32(0x000));
    }

    #[test]
    fn negative_bitplane_modulo_is_treated_as_signed_stride() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 32 * 2];

        custom.regs.dmacon = Custom::DMAF_BITPLANE;
        custom.denise.bplcon0 = 0x1000; // 1 bitplane, lowres
        custom.denise.color[0] = 0x000;
        custom.denise.color[1] = 0xFFF;
        custom.agnus.diwstrt = 0x0001;
        custom.agnus.diwstop = 0xFF01;
        custom.agnus.bplptl[0] = 0x0020;
        custom.agnus.bpl1mod = 0xFFFE; // -2, so next row reuses the same word

        chip_ram.write_word(0x0020, 0x8000).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 32, 2);

        assert_eq!(pixels[0], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[1], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[32], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[33], amiga_rgb12_to_u32(0xFFF));
    }

    #[test]
    fn ddf_window_limits_bitplane_fetch_width() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 128];

        custom.regs.dmacon = Custom::DMAF_BITPLANE;
        custom.denise.bplcon0 = 0x1000; // 1 bitplane, lowres
        custom.denise.color[0] = 0x000;
        custom.denise.color[1] = 0xFFF;
        custom.agnus.bplptl[0] = 0x0020;
        custom.agnus.diwstrt = 0x0038;
        custom.agnus.diwstop = 0x0078;
        custom.agnus.ddfstrt = 0x0038;
        custom.agnus.ddfstop = 0x0040; // 2 fetched words in lowres

        chip_ram.write_word(0x0020, 0xFFFF).unwrap();
        chip_ram.write_word(0x0022, 0x0000).unwrap();
        chip_ram.write_word(0x0024, 0xFFFF).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 128, 1);

        assert_eq!(pixels[0], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[31], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[32], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[80], amiga_rgb12_to_u32(0x000));
    }

    #[test]
    fn ddf_window_does_not_shift_bitplane_output() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 128];

        custom.regs.dmacon = Custom::DMAF_BITPLANE;
        custom.denise.bplcon0 = 0x1000; // 1 bitplane, lowres
        custom.denise.color[0] = 0x000;
        custom.denise.color[1] = 0xFFF;
        custom.agnus.bplptl[0] = 0x0020;
        custom.agnus.diwstrt = 0x0010;
        custom.agnus.diwstop = 0x0050;
        custom.agnus.ddfstrt = 0x0020;
        custom.agnus.ddfstop = 0x0028; // 2 fetched words in lowres

        chip_ram.write_word(0x0020, 0xFFFF).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 128, 1);

        assert_eq!(pixels[0], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[31], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[32], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[96], amiga_rgb12_to_u32(0x000));
    }

    #[test]
    fn render_pixels_replays_copper_without_mutating_live_registers() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 4];

        custom.regs.dmacon = Custom::DMAF_MASTER | Custom::DMAF_COPPER;
        custom.agnus.cop1lcl = 0x0100;
        custom.agnus.diwstrt = 0x2C81;

        chip_ram.write_word(0x0100, 0x0100).unwrap();
        chip_ram.write_word(0x0102, 0x1200).unwrap();
        chip_ram.write_word(0x0104, 0x00E2).unwrap();
        chip_ram.write_word(0x0106, 0x3456).unwrap();
        chip_ram.write_word(0x0108, 0xFFFF).unwrap();
        chip_ram.write_word(0x010A, 0xFFFE).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 4, 1);

        assert_eq!(custom.denise.bplcon0, 0x0000);
        assert_eq!(custom.agnus.bplptl[0], 0x0000);

        let state = custom.last_effective_render_state().unwrap();
        assert_eq!(state.bplcon0, 0x1200);
        assert_eq!(state.bpl1pt, 0x003456);
    }

    #[test]
    fn copper_sprite_pointer_is_used_during_render() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 32 * 8];

        custom.regs.dmacon = Custom::DMAF_MASTER | Custom::DMAF_COPPER | Custom::DMAF_SPRITE;
        custom.agnus.diwstrt = 0x0001;
        custom.agnus.diwstop = 0xFF01;
        custom.agnus.cop1lcl = 0x0100;

        chip_ram.write_word(0x0100, 0x0120).unwrap();
        chip_ram.write_word(0x0102, 0x0000).unwrap();
        chip_ram.write_word(0x0104, 0x0122).unwrap();
        chip_ram.write_word(0x0106, 0x0020).unwrap();
        chip_ram.write_word(0x0108, 0x01A2).unwrap();
        chip_ram.write_word(0x010A, 0x0FFF).unwrap();
        chip_ram.write_word(0x010C, 0xFFFF).unwrap();
        chip_ram.write_word(0x010E, 0xFFFE).unwrap();

        chip_ram.write_word(0x0020, 0x0102).unwrap();
        chip_ram.write_word(0x0022, 0x0200).unwrap();
        chip_ram.write_word(0x0024, 0x8000).unwrap();
        chip_ram.write_word(0x0026, 0x0000).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 32, 8);

        assert_eq!(custom.agnus.spr[0].ptl, 0x0000);
        assert_eq!(pixels[1 * 32 + 4], amiga_rgb12_to_u32(0x0FFF));
    }

    #[test]
    fn render_uses_frame_start_register_state_instead_of_live_end_state() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 32];

        custom.denise.color[0] = 0x000;
        custom.denise.color[1] = 0xFFF;
        custom.regs.dmacon = Custom::DMAF_BITPLANE;
        custom.denise.bplcon0 = 0x1000;
        custom.agnus.diwstrt = 0x0001;
        custom.agnus.diwstop = 0xFF01;
        custom.agnus.bplptl[0] = 0x0020;
        custom.frame_start_render_state = Some(custom.capture_render_state());

        chip_ram.write_word(0x0020, 0x8000).unwrap();

        custom.regs.dmacon = 0;
        custom.denise.bplcon0 = 0;
        custom.agnus.bplptl[0] = 0;

        custom.render_pixels(&chip_ram, &mut pixels, 32, 1);

        assert_eq!(pixels[0], amiga_rgb12_to_u32(0xFFF));
        assert_eq!(pixels[1], amiga_rgb12_to_u32(0xFFF));
    }

    #[test]
    fn cpu_color_write_is_visible_from_its_scanline_onward() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 4 * 4];

        // Capture frame start state before the CPU write so that base_state.palette[0] = 0x000.
        custom.agnus.diwstrt = 0x0001;
        custom.agnus.diwstop = 0xFF01;
        custom.frame_start_render_state = Some(custom.capture_render_state());
        custom.agnus.beam_v = 2;
        custom.write_word(0x00DFF180, 0x0F00).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 4, 4);

        assert_eq!(pixels[0], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[4], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[8], amiga_rgb12_to_u32(0x0F00));
        assert_eq!(pixels[12], amiga_rgb12_to_u32(0x0F00));
    }

    #[test]
    fn cpu_color_write_mid_scanline_only_changes_later_pixels() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 8];

        // Capture frame start state before the CPU write so that base_state.palette[0] = 0x000.
        custom.agnus.diwstrt = 0x0001;
        custom.agnus.diwstop = 0xFF01;
        custom.frame_start_render_state = Some(custom.capture_render_state());
        custom.agnus.beam_v = 0;
        custom.agnus.beam_h = 113;
        custom.write_word(0x00DFF180, 0x0F00).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 8, 1);

        assert_eq!(pixels[0], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[1], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[2], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[3], amiga_rgb12_to_u32(0x0F00));
        assert_eq!(pixels[4], amiga_rgb12_to_u32(0x0F00));
        assert_eq!(pixels[7], amiga_rgb12_to_u32(0x0F00));
    }

    #[test]
    fn color_register_writes_are_masked_to_12_bits() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));

        custom.write_word(0x00DFF180, 0xFABC).unwrap();

        assert_eq!(custom.denise.color[0], 0x0ABC);
    }

    #[test]
    fn aga_banked_palette_writes_update_logical_palette_entries() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));

        custom.denise.bplcon0 = 0x0210;
        custom.denise.bplcon4 = 0x0011;
        custom.regs.fmode = 0x0003;

        custom.write_word(0x00DFF106, 0x2000).unwrap();
        custom.write_word(0x00DFF18A, 0x0ABC).unwrap();
        custom.write_word(0x00DFF106, 0x2200).unwrap();
        custom.write_word(0x00DFF18A, 0x0123).unwrap();

        assert_eq!(custom.denise.palette[37], 0xA1B2C3);
    }

    #[test]
    fn ocs_bplcon0_bit4_gaud_does_not_add_extra_planes() {
        // On OCS hardware (Amiga 500), BPLCON0 bit 4 is GAUD (genlock audio),
        // not the ECS BPU3 high-bit extension.  A value like 0x00FC which has
        // bit 4 set but BPU[2:0]==0 must produce 0 bitplanes, not 8.
        assert_eq!(Custom::bitplane_count(0x00FC), 0);
        // Two planes: BPU[2:0]=010 sits in bits 14-12.
        // 0x2200 = 0010 0010 0000 0000 → bits 14-12 = 010 = 2.
        assert_eq!(Custom::bitplane_count(0x2200), 2);
        // HIRES + 1 plane (KS1.3 boot screen): BPU=001, bit15=1.
        assert_eq!(Custom::bitplane_count(0x9302), 1);
    }

    #[test]
    fn copper_wait_color_changes_apply_per_scanline() {
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 4 * 4];

        custom.frame_start_colors[0] = 0x000;
        custom.regs.dmacon = 0x0200 | 0x0080;
        custom.agnus.diwstrt = 0x0001;
        custom.agnus.diwstop = 0xFF01;
        custom.agnus.cop1lch = 0x0000;
        custom.agnus.cop1lcl = 0x0100;

        chip_ram.write_word(0x0100, 0x0180).unwrap();
        chip_ram.write_word(0x0102, 0x0000).unwrap();
        chip_ram.write_word(0x0104, 0x0201).unwrap();
        chip_ram.write_word(0x0106, 0xFFFE).unwrap();
        chip_ram.write_word(0x0108, 0x0180).unwrap();
        chip_ram.write_word(0x010A, 0x0F00).unwrap();
        chip_ram.write_word(0x010C, 0xFFFF).unwrap();
        chip_ram.write_word(0x010E, 0xFFFE).unwrap();

        custom.render_pixels(&chip_ram, &mut pixels, 4, 4);

        assert_eq!(pixels[0], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[4], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[8], amiga_rgb12_to_u32(0x0F00));
        assert_eq!(pixels[12], amiga_rgb12_to_u32(0x0F00));
    }

    #[test]
    fn two_bitplane_lores_renders_rgb_columns_correctly() {
        // Verifies the DiagROM GFXTestRGB rendering logic:
        // BPL1=1,BPL2=0 → palette index 1 → COLOR01 (red)
        // BPL1=0,BPL2=1 → palette index 2 → COLOR02 (green)
        // BPL1=1,BPL2=1 → palette index 3 → COLOR03 (blue)
        let mut custom = Custom::new(SerialDevice::new(false, false, None));
        let mut chip_ram = Ram::new(0x1000);
        let mut pixels = vec![0u32; 32 * 4];

        custom.regs.dmacon = Custom::DMAF_BITPLANE;
        custom.denise.bplcon0 = 0x2200; // 2 bitplanes, lores
        custom.denise.color[0] = 0x000; // background black
        custom.denise.color[1] = 0xF00; // red
        custom.denise.color[2] = 0x0F0; // green
        custom.denise.color[3] = 0x00F; // blue
        custom.agnus.diwstrt = 0x0001;
        custom.agnus.diwstop = 0xFF01;
        custom.agnus.bplptl[0] = 0x0200; // BPL1 at chip RAM 0x0200
        custom.agnus.bplptl[1] = 0x0300; // BPL2 at chip RAM 0x0300
        custom.agnus.bpl1mod = 0xFFFE; // -2: stride = 2 + (-2) = 0, same row for all scanlines
        custom.agnus.bpl2mod = 0xFFFE;

        // Source pixel layout in one 16-bit word (bit 15 = leftmost pixel):
        //   pixels  0- 3: BPL1=0 BPL2=0 → background (COLOR00)   bits 15-12 of each word
        //   pixels  4- 7: BPL1=1 BPL2=0 → red        (COLOR01)   BPL1=0x0F00, BPL2=0x0000
        //   pixels  8-11: BPL1=0 BPL2=1 → green      (COLOR02)   BPL1=0x0000, BPL2=0x00F0
        //   pixels 12-15: BPL1=1 BPL2=1 → blue       (COLOR03)   BPL1=0x000F, BPL2=0x000F
        chip_ram.write_word(0x0200, 0x0F0F).unwrap(); // BPL1: px 4-7 and 12-15 set
        chip_ram.write_word(0x0300, 0x00FF).unwrap(); // BPL2: px 8-15 set

        custom.render_pixels(&chip_ram, &mut pixels, 32, 4);

        // Lores mode doubles each source pixel: source px N → output pixels N*2 and N*2+1.
        // Row 0:
        assert_eq!(pixels[0], amiga_rgb12_to_u32(0x000)); // background (px 0-3)
        assert_eq!(pixels[7], amiga_rgb12_to_u32(0x000));
        assert_eq!(pixels[8], amiga_rgb12_to_u32(0xF00)); // red (px 4-7, BPL1 only)
        assert_eq!(pixels[15], amiga_rgb12_to_u32(0xF00));
        assert_eq!(pixels[16], amiga_rgb12_to_u32(0x0F0)); // green (px 8-11, BPL2 only)
        assert_eq!(pixels[23], amiga_rgb12_to_u32(0x0F0));
        assert_eq!(pixels[24], amiga_rgb12_to_u32(0x00F)); // blue (px 12-15, both planes)
        assert_eq!(pixels[31], amiga_rgb12_to_u32(0x00F));
        // Rows 1-3 repeat the same pattern (stride = 0)
        assert_eq!(pixels[32 + 8], amiga_rgb12_to_u32(0xF00));
        assert_eq!(pixels[32 + 16], amiga_rgb12_to_u32(0x0F0));
        assert_eq!(pixels[32 + 24], amiga_rgb12_to_u32(0x00F));
        assert_eq!(pixels[96 + 8], amiga_rgb12_to_u32(0xF00));
        assert_eq!(pixels[96 + 16], amiga_rgb12_to_u32(0x0F0));
        assert_eq!(pixels[96 + 24], amiga_rgb12_to_u32(0x00F));
    }
}
