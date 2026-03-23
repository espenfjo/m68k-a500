#[derive(Debug, Clone)]
pub struct DeniseState {
    // ── colour palette ────────────────────────────────────────────────────────
    pub color: [u16; 32], // DFF180–DFF1BE  W
    pub palette: [u32; 256],
    /// BPL1DAT–BPL8DAT  (index 0 = BPL1)
    pub bpldat: [u16; 8], // DFF110–DFF11E  W
    pub bplcon0: u16,     // DFF100 W
    pub bplcon1: u16,     // DFF102 W
    pub bplcon2: u16,     // DFF104 W
    pub bplcon3: u16,     // DFF106 W
    pub bplcon4: u16,     // DFF10C W   AGA
}

impl Default for DeniseState {
    fn default() -> Self {
        Self {
            color: [0; 32],
            palette: [0; 256],
            bpldat: [0; 8],
            bplcon0: 0,
            bplcon1: 0,
            bplcon2: 0,
            bplcon3: 0,
            bplcon4: 0,
        }
    }
}
