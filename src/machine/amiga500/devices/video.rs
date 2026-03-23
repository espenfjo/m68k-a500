use std::time::{Duration, Instant};

use minifb::{Key, KeyRepeat, Window, WindowOptions};
use thiserror::Error;

pub struct FrameBuffer {
    width: usize,
    height: usize,
    pixels: Vec<u32>,
    fb: Window,
    pending_key_events: Vec<(Key, bool)>,
    last_event_poll: Instant,
}
#[derive(Debug, Error)]
pub enum FrameBufferError {
    #[error(transparent)]
    Minifb(#[from] minifb::Error),
}
impl FrameBuffer {
    pub fn new() -> Result<Self, FrameBufferError> {
        let width = 640;
        let height = 256;
        let fb = minifb::Window::new("Amiga 500", width, height, WindowOptions::default())?;
        Ok(Self {
            width,
            height,
            pixels: vec![0; width * height],
            fb,
            pending_key_events: Vec::new(),
            last_event_poll: Instant::now(),
        })
    }
    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }
    pub fn pixels_mut(&mut self) -> &mut [u32] {
        &mut self.pixels
    }

    pub fn is_open(&self) -> bool {
        self.fb.is_open()
    }

    pub fn drain_key_events(&mut self) -> Vec<(Key, bool)> {
        std::mem::take(&mut self.pending_key_events)
    }

    fn collect_key_events(&mut self) {
        for key in self.fb.get_keys_pressed(KeyRepeat::No) {
            self.pending_key_events.push((key, true));
        }
        for key in self.fb.get_keys_released() {
            self.pending_key_events.push((key, false));
        }
    }

    pub fn poll_input(&mut self) {
        const INPUT_POLL_INTERVAL: Duration = Duration::from_millis(8);

        if self.last_event_poll.elapsed() < INPUT_POLL_INTERVAL {
            return;
        }

        self.fb.update();
        self.collect_key_events();
        self.last_event_poll = Instant::now();
    }

    pub fn present(&mut self) -> Result<(), FrameBufferError> {
        self.fb
            .update_with_buffer(&self.pixels, self.width, self.height)?;
        self.collect_key_events();
        self.last_event_poll = Instant::now();
        Ok(())
    }
}
