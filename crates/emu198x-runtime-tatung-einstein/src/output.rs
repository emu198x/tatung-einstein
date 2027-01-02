//! Where the devices in the printer and RS-232 sockets send what they receive.

use std::io::Write;
use std::sync::{Mutex, PoisonError};

/// The host's end of a printer or a serial cable: every byte the machine sends
/// it goes here, in order and unchanged.
pub struct PortOutput {
    /// Never locked. It is a mutex so that a runtime holding one can still be
    /// shared between threads.
    sink: Box<Mutex<dyn Write + Send>>,
    error: Option<String>,
}

impl PortOutput {
    /// Send what arrives to `sink`.
    pub fn new(sink: impl Write + Send + 'static) -> Self {
        Self {
            sink: Box::new(Mutex::new(sink)),
            error: None,
        }
    }

    /// Why the last write failed. Nothing more is written after that.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Write `bytes` out. Returns whether the device can go on.
    pub(crate) fn write(&mut self, bytes: &[u8]) -> bool {
        let sink = self.sink.get_mut().unwrap_or_else(PoisonError::into_inner);
        if self.error.is_none()
            && !bytes.is_empty()
            && let Err(error) = sink.write_all(bytes).and_then(|()| sink.flush())
        {
            self.error = Some(error.to_string());
        }
        self.error.is_none()
    }
}
