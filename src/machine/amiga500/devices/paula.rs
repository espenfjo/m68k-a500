use std::{
    collections::VecDeque,
    io::{self, Write as _},
    sync::mpsc::{self, Receiver},
};

pub const SERDATR_RBF: u16 = 1 << 14;
pub const SERDATR_TBE: u16 = 1 << 13;
pub const SERDATR_TSRE: u16 = 1 << 12;
pub const SERDATR_RXD: u16 = 1 << 11;

pub const SERDATR_IDLE: u16 = SERDATR_TBE | SERDATR_TSRE | SERDATR_RXD;

#[derive(Debug, Clone, Copy)]
struct RxByte {
    value: u8,
    acks_remaining: u8,
}

#[derive(Debug)]
pub struct SerialDevice {
    current_rx: Option<RxByte>,
    rx_queue: VecDeque<RxByte>,
    tx_log: Vec<u8>,
    last_serdat: u16,
    mirror_to_stdout: bool,
    stdin: Option<mpsc::Receiver<u8>>,
    serial_keyboard: bool,
}

impl SerialDevice {
    pub fn new(mirror_to_stdout: bool, serial_keyboard: bool, rx: Option<Receiver<u8>>) -> Self {
        let mut device = Self {
            current_rx: None,
            rx_queue: VecDeque::new(),
            tx_log: Vec::new(),
            last_serdat: 0,
            mirror_to_stdout,
            stdin: rx,
            serial_keyboard,
        };
        device.power_on_state();
        device
    }

    pub fn power_on_state(&mut self) {
        self.current_rx = None;
        self.rx_queue = VecDeque::new();
    }

    pub fn warm_reset_state(&mut self) {
        self.current_rx = None;
        self.rx_queue = VecDeque::new();
    }

    pub fn read_serdatr(&self) -> u16 {
        if let Some(rx) = self.current_rx {
            SERDATR_IDLE | SERDATR_RBF | (rx.value as u16)
        } else {
            SERDATR_IDLE
        }
    }
    pub fn write_serdat(&mut self, value: u16) {
        self.last_serdat = value;
        self.tx_log.push((value & 0xFF) as u8);
        if self.mirror_to_stdout {
            print!("{}", (value & 0x00FF) as u8 as char);
            let _ = io::stdout().flush();
        }
    }

    fn queue_rx_with_ack_depth(&mut self, value: u8, acks_remaining: u8) {
        let rx = RxByte {
            value,
            acks_remaining,
        };

        if self.current_rx.is_none() {
            self.current_rx = Some(rx);
        } else {
            self.rx_queue.push_back(rx);
        }
    }

    pub fn queue_rx_byte(&mut self, value: u8) {
        self.queue_rx_with_ack_depth(value, 2);
    }

    pub fn queue_rx_bytes(&mut self, value: &[u8]) {
        for byte in value {
            self.queue_rx_byte(*byte);
        }
    }

    pub fn ack_rx(&mut self) {
        let Some(mut current) = self.current_rx else {
            return;
        };

        if current.acks_remaining > 1 {
            current.acks_remaining -= 1;
            self.current_rx = Some(current);
            return;
        }

        self.current_rx = self.rx_queue.pop_front();
    }

    pub fn poll_host_device(&mut self) {
        if self.serial_keyboard {
            let mut pending = Vec::new();
            let Some(rx) = &self.stdin else { return };
            while let Ok(byte) = rx.try_recv() {
                pending.push(byte);
            }

            for byte in pending {
                self.queue_rx_byte(byte);
            }
        }
    }
}
