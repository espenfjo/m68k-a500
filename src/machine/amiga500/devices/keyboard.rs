use std::{collections::VecDeque, sync::mpsc};

use minifb::Key;

#[derive(Default, Debug)]
pub struct Keyboard {
    stdin: Option<mpsc::Receiver<u8>>,
    current_byte: Option<u8>,
    queued_bytes: VecDeque<u8>,
    serial_keyboard: bool,
    awaiting_handshake: bool,
}

impl Keyboard {
    const LEFT_SHIFT: u8 = 0x60;

    pub fn new(serial_keyboard: bool, rx: Option<mpsc::Receiver<u8>>) -> Self {
        Self {
            stdin: rx,
            current_byte: None,
            queued_bytes: VecDeque::new(),
            serial_keyboard,
            awaiting_handshake: false,
        }
    }

    pub fn reset_state(&mut self) {
        self.current_byte = None;
        self.queued_bytes.clear();
        self.awaiting_handshake = false;
    }

    fn queue_byte(&mut self, value: u8) {
        if self.current_byte.is_none() {
            self.current_byte = Some(value);
        } else {
            self.queued_bytes.push_back(value);
        }
    }

    fn queue_make(&mut self, keycode: u8) {
        self.queue_byte(Self::encode_wire_byte(keycode));
    }

    fn queue_key_transition(&mut self, keycode: u8, pressed: bool) {
        let raw = if pressed { keycode } else { keycode | 0x80 };
        self.queue_byte(Self::encode_wire_byte(raw));
    }

    fn queue_shifted_make(&mut self, keycode: u8) {
        self.queue_key_transition(Self::LEFT_SHIFT, true);
        self.queue_make(keycode);
        self.queue_key_transition(Self::LEFT_SHIFT, false);
    }

    #[inline(always)]
    fn encode_wire_byte(raw_keycode: u8) -> u8 {
        (!raw_keycode).rotate_left(1)
    }

    fn map_ascii_to_raw_keycode(byte: u8) -> Option<(u8, bool)> {
        let mapped = match byte {
            b'1' => (0x01, false),
            b'2' => (0x02, false),
            b'3' => (0x03, false),
            b'4' => (0x04, false),
            b'5' => (0x05, false),
            b'6' => (0x06, false),
            b'7' => (0x07, false),
            b'8' => (0x08, false),
            b'9' => (0x09, false),
            b'0' => (0x0A, false),
            b'-' => (0x0B, false),
            b'=' => (0x0C, false),
            b'q' => (0x10, false),
            b'w' => (0x11, false),
            b'e' => (0x12, false),
            b'r' => (0x13, false),
            b't' => (0x14, false),
            b'y' => (0x15, false),
            b'u' => (0x16, false),
            b'i' => (0x17, false),
            b'o' => (0x18, false),
            b'p' => (0x19, false),
            b'[' => (0x1A, false),
            b']' => (0x1B, false),
            b'a' => (0x20, false),
            b's' => (0x21, false),
            b'd' => (0x22, false),
            b'f' => (0x23, false),
            b'g' => (0x24, false),
            b'h' => (0x25, false),
            b'j' => (0x26, false),
            b'k' => (0x27, false),
            b'l' => (0x28, false),
            b';' => (0x29, false),
            b'`' => (0x2A, false),
            b'z' => (0x31, false),
            b'x' => (0x32, false),
            b'c' => (0x33, false),
            b'v' => (0x34, false),
            b'b' => (0x35, false),
            b'n' => (0x36, false),
            b'm' => (0x37, false),
            b',' => (0x38, false),
            b'.' => (0x39, false),
            b'/' => (0x3A, false),
            b' ' => (0x40, false),
            0x08 | 0x7F => (0x41, false),
            b'\t' => (0x42, false),
            b'\r' | b'\n' => (0x43, false),
            0x1B => (0x45, false),

            b'A' => (0x20, true),
            b'B' => (0x35, true),
            b'C' => (0x33, true),
            b'D' => (0x22, true),
            b'E' => (0x12, true),
            b'F' => (0x23, true),
            b'G' => (0x24, true),
            b'H' => (0x25, true),
            b'I' => (0x17, true),
            b'J' => (0x26, true),
            b'K' => (0x27, true),
            b'L' => (0x28, true),
            b'M' => (0x37, true),
            b'N' => (0x36, true),
            b'O' => (0x18, true),
            b'P' => (0x19, true),
            b'Q' => (0x10, true),
            b'R' => (0x13, true),
            b'S' => (0x21, true),
            b'T' => (0x14, true),
            b'U' => (0x16, true),
            b'V' => (0x34, true),
            b'W' => (0x11, true),
            b'X' => (0x32, true),
            b'Y' => (0x15, true),
            b'Z' => (0x31, true),

            _ => return None,
        };

        Some(mapped)
    }

    fn map_window_key_to_raw_keycode(key: Key) -> Option<u8> {
        let mapped = match key {
            Key::Key1 => 0x01,
            Key::Key2 => 0x02,
            Key::Key3 => 0x03,
            Key::Key4 => 0x04,
            Key::Key5 => 0x05,
            Key::Key6 => 0x06,
            Key::Key7 => 0x07,
            Key::Key8 => 0x08,
            Key::Key9 => 0x09,
            Key::Key0 => 0x0A,
            Key::Minus => 0x0B,
            Key::Equal => 0x0C,
            Key::Q => 0x10,
            Key::W => 0x11,
            Key::E => 0x12,
            Key::R => 0x13,
            Key::T => 0x14,
            Key::Y => 0x15,
            Key::U => 0x16,
            Key::I => 0x17,
            Key::O => 0x18,
            Key::P => 0x19,
            Key::LeftBracket => 0x1A,
            Key::RightBracket => 0x1B,
            Key::A => 0x20,
            Key::S => 0x21,
            Key::D => 0x22,
            Key::F => 0x23,
            Key::G => 0x24,
            Key::H => 0x25,
            Key::J => 0x26,
            Key::K => 0x27,
            Key::L => 0x28,
            Key::Semicolon => 0x29,
            Key::Backquote => 0x2A,
            Key::Backslash => 0x2B,
            Key::Z => 0x31,
            Key::X => 0x32,
            Key::C => 0x33,
            Key::V => 0x34,
            Key::B => 0x35,
            Key::N => 0x36,
            Key::M => 0x37,
            Key::Comma => 0x38,
            Key::Period => 0x39,
            Key::Slash => 0x3A,
            Key::Space => 0x40,
            Key::Backspace => 0x41,
            Key::Tab => 0x42,
            Key::Enter => 0x43,
            Key::Escape => 0x45,
            Key::Delete => 0x46,
            Key::Up => 0x4C,
            Key::Down => 0x4D,
            Key::Right => 0x4E,
            Key::Left => 0x4F,
            Key::F1 => 0x50,
            Key::F2 => 0x51,
            Key::F3 => 0x52,
            Key::F4 => 0x53,
            Key::F5 => 0x54,
            Key::F6 => 0x55,
            Key::F7 => 0x56,
            Key::F8 => 0x57,
            Key::F9 => 0x58,
            Key::F10 => 0x59,
            Key::LeftShift => 0x60,
            Key::RightShift => 0x61,
            Key::CapsLock => 0x62,
            Key::LeftCtrl => 0x63,
            Key::LeftAlt => 0x64,
            Key::RightAlt => 0x65,
            _ => return None,
        };

        Some(mapped)
    }

    fn is_modifier_key(keycode: u8) -> bool {
        matches!(keycode, 0x60..=0x65)
    }

    pub fn queue_host_byte(&mut self, byte: u8) {
        let Some((keycode, shifted)) = Self::map_ascii_to_raw_keycode(byte) else {
            return;
        };
        if shifted {
            self.queue_shifted_make(keycode);
        } else {
            self.queue_make(keycode);
        }
    }

    pub fn queue_window_key(&mut self, key: Key, pressed: bool) {
        let Some(keycode) = Self::map_window_key_to_raw_keycode(key) else {
            return;
        };

        if Self::is_modifier_key(keycode) {
            self.queue_key_transition(keycode, pressed);
        } else if pressed {
            self.queue_make(keycode);
        }
    }

    pub fn pending_byte(&self) -> Option<u8> {
        if self.awaiting_handshake {
            None
        } else {
            self.current_byte
        }
    }

    pub fn mark_delivered(&mut self) {
        self.awaiting_handshake = true;
        self.current_byte = self.queued_bytes.pop_front();
    }

    pub fn on_ciaa_cra_write(&mut self, old: u8, new: u8) {
        let old_handshake = (old & 0x40) != 0;
        let new_handshake = (new & 0x40) != 0;
        if old_handshake && !new_handshake {
            self.awaiting_handshake = false;
        }
    }

    pub fn poll_host_device(&mut self) {
        if self.serial_keyboard {
            return;
        }

        let mut pending = Vec::new();
        let Some(rx) = &self.stdin else { return };
        while let Ok(byte) = rx.try_recv() {
            pending.push(byte);
        }

        for byte in pending {
            self.queue_host_byte(byte);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Keyboard;
    use minifb::Key;

    #[test]
    fn queue_host_byte_encodes_make_break_in_amiga_keyboard_wire_format() {
        let mut keyboard = Keyboard::new(false, None);

        keyboard.queue_host_byte(b'q');

        assert_eq!(keyboard.pending_byte(), Some(0xDF));
        keyboard.mark_delivered();
        assert_eq!(keyboard.pending_byte(), None);
    }

    #[test]
    fn queue_window_key_encodes_press_and_release_in_wire_format() {
        let mut keyboard = Keyboard::new(false, None);

        keyboard.queue_window_key(Key::Q, true);
        keyboard.queue_window_key(Key::Q, false);

        assert_eq!(keyboard.pending_byte(), Some(0xDF));
        keyboard.mark_delivered();
        assert_eq!(keyboard.pending_byte(), None);
    }

    #[test]
    fn modifier_keys_keep_press_and_release_transitions() {
        let mut keyboard = Keyboard::new(false, None);

        keyboard.queue_window_key(Key::LeftShift, true);
        keyboard.queue_window_key(Key::LeftShift, false);

        assert_eq!(
            keyboard.pending_byte(),
            Some(Keyboard::encode_wire_byte(Keyboard::LEFT_SHIFT))
        );
        keyboard.mark_delivered();
        assert_eq!(keyboard.pending_byte(), None);
        keyboard.on_ciaa_cra_write(0x40, 0x00);
        assert_eq!(
            keyboard.pending_byte(),
            Some(Keyboard::encode_wire_byte(Keyboard::LEFT_SHIFT | 0x80))
        );
    }
}
