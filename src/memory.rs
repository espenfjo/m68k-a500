use tracing::info;

use crate::bus::{Bus, BusError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchRange {
    pub start: u32,
    pub end: u32,
}

impl WatchRange {
    #[inline(always)]
    pub fn contains_span(&self, addr: u32, size: u32) -> bool {
        let last = match addr.checked_add(size.saturating_sub(1)) {
            Some(v) => v,
            None => return false,
        };
        addr <= self.end && last >= self.start
    }
}

#[derive(Debug, Clone)]
pub struct Ram {
    data: Vec<u8>,
    watch_read_ranges: Vec<WatchRange>,
    watch_write_ranges: Vec<WatchRange>,
}

impl Ram {
    pub fn new(size: usize) -> Self {
        Self {
            data: vec![0; size],
            watch_read_ranges: Vec::new(),
            watch_write_ranges: Vec::new(),
        }
    }
    pub fn size(&self) -> usize {
        self.data.len()
    }

    pub fn set_watch_read_ranges(&mut self, ranges: Vec<WatchRange>) {
        self.watch_read_ranges = ranges;
    }

    pub fn set_watch_write_ranges(&mut self, ranges: Vec<WatchRange>) {
        self.watch_write_ranges = ranges;
    }

    pub fn load(&mut self, start: u32, bytes: &[u8]) -> Result<(), BusError> {
        let start = start as usize;
        let end = start.saturating_add(bytes.len());
        if end > self.data.len() {
            return Err(BusError::LoadError {
                addr: start as u32,
                size: bytes.len() as u32,
            });
        }
        self.data[start..end].copy_from_slice(bytes);
        Ok(())
    }

    #[inline(always)]
    fn check_addr(&self, addr: u32) -> Option<usize> {
        let idx = addr as usize;
        if idx >= self.data.len() {
            None
        } else {
            Some(idx)
        }
    }

    #[inline(always)]
    fn check_span(&self, addr: u32, size: usize) -> Option<usize> {
        let idx = addr as usize;
        let end = idx.checked_add(size)?;
        if end > self.data.len() {
            None
        } else {
            Some(idx)
        }
    }

    #[inline(always)]
    fn log_watched_write(&self, addr: u32, size: u32, value: u32) {
        if self
            .watch_write_ranges
            .iter()
            .any(|range| range.contains_span(addr, size))
        {
            info!(
                "watch write ram addr=0x{addr:08X} size={} value=0x{:0width$X}",
                size,
                value,
                width = (size as usize) * 2
            );
        }
    }

    #[inline(always)]
    fn log_watched_read(&self, addr: u32, size: u32, value: u32) {
        if self
            .watch_read_ranges
            .iter()
            .any(|range| range.contains_span(addr, size))
        {
            info!(
                "watch read ram addr=0x{addr:08X} size={} value=0x{:0width$X}",
                size,
                value,
                width = (size as usize) * 2
            );
        }
    }
}

// TODO:
// - make MachineBus forward read_word/read_long directly too
// - use one checked span, then unchecked indexing inside Ram::read_word/read_long
// - add a decode/fetch cache for ROM code

impl Bus for Ram {
    #[inline(always)]
    fn read_byte(&self, addr: u32) -> Result<u8, BusError> {
        let Some(idx) = self.check_span(addr, 1) else {
            return Err(BusError::UnmappedRead { addr, size: 1 });
        };

        let value = self.data[idx];
        self.log_watched_read(addr, 1, value as u32);
        Ok(value)
    }

    #[inline(always)]
    fn read_word(&self, addr: u32) -> Result<u16, BusError> {
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorRead { addr, size: 2 });
        }
        let Some(idx) = self.check_span(addr, 2) else {
            return Err(BusError::UnmappedRead { addr, size: 2 });
        };
        let value = u16::from_be_bytes([self.data[idx], self.data[idx + 1]]);
        self.log_watched_read(addr, 2, value as u32);
        Ok(value)
    }

    #[inline(always)]
    fn read_long(&self, addr: u32) -> Result<u32, BusError> {
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorRead { addr, size: 4 });
        }
        let Some(idx) = self.check_span(addr, 4) else {
            return Err(BusError::UnmappedRead { addr, size: 4 });
        };

        let value = u32::from_be_bytes([
            self.data[idx],
            self.data[idx + 1],
            self.data[idx + 2],
            self.data[idx + 3],
        ]);
        self.log_watched_read(addr, 4, value);
        Ok(value)
    }

    #[inline(always)]
    fn write_word(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorWrite {
                addr,
                size: 2,
                value: value as u32,
            });
        }
        let Some(idx) = self.check_span(addr, 2) else {
            return Err(BusError::UnmappedWrite {
                addr,
                size: 2,
                value: value as u32,
            });
        };
        let [b0, b1] = value.to_be_bytes();
        self.data[idx] = b0;
        self.data[idx + 1] = b1;
        self.log_watched_write(addr, 2, value as u32);
        Ok(())
    }

    #[inline(always)]
    fn write_long(&mut self, addr: u32, value: u32) -> Result<(), BusError> {
        if (addr & 1) != 0 {
            return Err(BusError::AddressErrorWrite {
                addr,
                size: 4,
                value,
            });
        }
        let Some(idx) = self.check_span(addr, 4) else {
            return Err(BusError::UnmappedWrite {
                addr,
                size: 4,
                value,
            });
        };
        let [b0, b1, b2, b3] = value.to_be_bytes();
        self.data[idx] = b0;
        self.data[idx + 1] = b1;
        self.data[idx + 2] = b2;
        self.data[idx + 3] = b3;
        self.log_watched_write(addr, 4, value);
        Ok(())
    }

    #[inline(always)]
    fn write_byte(&mut self, addr: u32, value: u8) -> Result<(), BusError> {
        let Some(idx) = self.check_addr(addr) else {
            return Err(BusError::UnmappedWrite {
                addr,
                size: 1,
                value: value as u32,
            });
        };
        self.data[idx] = value;
        self.log_watched_write(addr, 1, value as u32);
        Ok(())
    }

    fn poll_host_io(&mut self) {
        ()
    }

    fn advance_cycles(&mut self, _delta_cycles: u64) {
        ()
    }
}

#[cfg(test)]
mod tests {
    use super::WatchRange;

    #[test]
    fn watch_range_matches_overlapping_spans() {
        let range = WatchRange {
            start: 0x1000,
            end: 0x1003,
        };

        assert!(range.contains_span(0x1000, 1));
        assert!(range.contains_span(0x0FFE, 4));
        assert!(range.contains_span(0x1002, 2));
        assert!(!range.contains_span(0x0FFC, 2));
        assert!(!range.contains_span(0x1004, 1));
    }
}
