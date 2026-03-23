use std::io::{self, Write};

pub struct Uart;

impl Default for Uart {
    fn default() -> Self {
        Self::new()
    }
}

impl Uart {
    pub fn new() -> Self {
        Self {}
    }
    pub(crate) fn read(&self, addr: u32) -> u8 {
        match addr {
            0xF002 => 0xFF,
            _ => 0x00,
        }
    }

    pub(crate) fn write(&mut self, addr: u32, value: u8) {
        #[allow(clippy::single_match)]
        match addr {
            0x00F000 => {
                print!("{}", value as char);
                let _ = io::stdout().flush();
            }
            _ => {}
        }
    }
}
