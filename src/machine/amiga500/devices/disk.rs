use tracing::debug;

const CIAA_RDY_BIT: u8 = 5;
const CIAA_P2LMB_BIT: u8 = 7;
const CIAA_P1LMB_BIT: u8 = 6;
const CIAA_TK0_BIT: u8 = 4;
const CIAA_WPRO_BIT: u8 = 3;
const CIAA_DSKCHG_BIT: u8 = 2;

const CIAB_STEP_BIT: u8 = 0;
const CIAB_DIR_BIT: u8 = 1;
const CIAB_SIDE_BIT: u8 = 2;
const CIAB_SEL0_BIT: u8 = 3;
const CIAB_MOTOR_BIT: u8 = 7;

const MAX_TRACK: u8 = 84;

#[derive(Clone, Debug)]
pub struct DiskController {
    present: bool,
    disk_inserted: bool,
    selected_df0: bool,
    motor_on: bool,
    side: u8,
    track: u8,
    direction_inward: bool,
    write_protected: bool,
}

impl Default for DiskController {
    fn default() -> Self {
        Self {
            present: true,
            disk_inserted: false,
            selected_df0: false,
            motor_on: false,
            side: 0,
            track: 0,
            direction_inward: false,
            write_protected: true,
        }
    }
}

impl DiskController {
    pub fn remove_disk(&mut self) {
        self.disk_inserted = false;
    }

    pub fn read_pra(&self, pra: u8) -> u8 {
        let mut value = pra;

        // These lines are active low. For bring-up, always report a present but
        // empty DF0 regardless of the current select/motor state so Kickstart
        // can reliably conclude "drive exists, no disk inserted".
        value |= (1 << CIAA_P2LMB_BIT)
            | (1 << CIAA_P1LMB_BIT)
            | (1 << CIAA_RDY_BIT)
            | (1 << CIAA_TK0_BIT)
            | (1 << CIAA_WPRO_BIT)
            | (1 << CIAA_DSKCHG_BIT);

        if self.present {
            if self.track == 0 {
                value &= !(1 << CIAA_TK0_BIT);
            }
            if self.write_protected {
                value &= !(1 << CIAA_WPRO_BIT);
            }
            if !self.disk_inserted {
                value &= !(1 << CIAA_DSKCHG_BIT);
            }
        }

        debug!(
            "CIAA PRA floppy sense -> 0b{value:08b} selected_df0={} motor_on={} track={} disk_inserted={}",
            self.selected_df0, self.motor_on, self.track, self.disk_inserted
        );
        value
    }

    pub fn read_prb(&self, prb: u8) -> u8 {
        let mut value = prb;
        value = self.set_bit(value, CIAB_MOTOR_BIT, !self.motor_on);
        value = self.set_bit(value, CIAB_SEL0_BIT, !self.selected_df0);

        debug!(
            "CIAB PRB floppy readback -> 0b{value:08b} selected_df0={} motor_on={} side={} dir_inward={}",
            self.selected_df0, self.motor_on, self.side, self.direction_inward
        );
        value
    }

    pub fn write_prb(&mut self, current: u8, new: u8) -> u8 {
        self.motor_on = ((new >> CIAB_MOTOR_BIT) & 1) == 0;
        self.direction_inward = ((new >> CIAB_DIR_BIT) & 1) == 0;
        self.side = (new >> CIAB_SIDE_BIT) & 1;
        self.selected_df0 = ((new >> CIAB_SEL0_BIT) & 1) == 0;

        let step_was_high = ((current >> CIAB_STEP_BIT) & 1) != 0;
        let step_is_high = ((new >> CIAB_STEP_BIT) & 1) != 0;
        if self.present && self.selected_df0 && step_was_high && !step_is_high {
            if self.direction_inward {
                self.track = self.track.saturating_add(1).min(MAX_TRACK);
            } else {
                self.track = self.track.saturating_sub(1);
            }
        }

        debug!(
            "CIAB PRB write 0b{current:08b} -> 0b{new:08b} selected_df0={} motor_on={} side={} dir_inward={} track={}",
            self.selected_df0, self.motor_on, self.side, self.direction_inward, self.track
        );
        new
    }

    fn set_bit(&self, value: u8, bit: u8, set: bool) -> u8 {
        if set {
            value | (1 << bit)
        } else {
            value & !(1 << bit)
        }
    }
}
