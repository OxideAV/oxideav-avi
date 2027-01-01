//! A private, seekable AVI output for tests that read the file back.
use std::io::Cursor;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct Sink(Arc<Mutex<Cursor<Vec<u8>>>>);
impl std::io::Write for Sink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(b)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl std::io::Seek for Sink {
    fn seek(&mut self, p: std::io::SeekFrom) -> std::io::Result<u64> {
        self.0.lock().unwrap().seek(p)
    }
}

impl Sink {
    pub fn into_bytes(self) -> Vec<u8> {
        Arc::try_unwrap(self.0)
            .expect("drop the muxer first")
            .into_inner()
            .unwrap()
            .into_inner()
    }
}
