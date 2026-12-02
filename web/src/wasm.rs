#![allow(unsafe_code)]

use std::io::{self, Read, Seek, SeekFrom};

#[link(wasm_import_module = "mihiraki")]
extern "C" {
    fn read_input(offset: u64, destination: *mut u8, length: u32) -> u32;
    fn progress(done: u32, total: u32);
    fn finished(epub: *const u8, epub_length: u32, summary: *const u8, summary_length: u32);
    fn failed(message: *const u8, message_length: u32);
}

struct BrowserFile {
    length: u64,
    position: u64,
}

impl Read for BrowserFile {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let remaining = self.length.saturating_sub(self.position);
        let wanted = (buffer.len() as u64)
            .min(remaining)
            .min(u64::from(u32::MAX)) as u32;
        if wanted == 0 {
            return Ok(0);
        }
        let read = unsafe { read_input(self.position, buffer.as_mut_ptr(), wanted) };
        self.position += u64::from(read);
        Ok(read as usize)
    }
}

impl Seek for BrowserFile {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        let target = match position {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::End(offset) => self.length.checked_add_signed(offset),
            SeekFrom::Current(offset) => self.position.checked_add_signed(offset),
        };
        let target = target
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek out of range"))?;
        self.position = target;
        Ok(target)
    }
}

#[no_mangle]
pub extern "C" fn mihiraki_alloc(length: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(length);
    let pointer = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    pointer
}

#[no_mangle]
pub extern "C" fn mihiraki_free(pointer: *mut u8, length: usize) {
    if !pointer.is_null() {
        drop(unsafe { Vec::from_raw_parts(pointer, 0, length) });
    }
}

fn text_at(pointer: *const u8, length: usize) -> String {
    if pointer.is_null() || length == 0 {
        return String::new();
    }
    let bytes = unsafe { std::slice::from_raw_parts(pointer, length) };
    String::from_utf8_lossy(bytes).into_owned()
}

#[no_mangle]
pub extern "C" fn mihiraki_convert(
    name: *const u8,
    name_length: usize,
    input_length: u64,
    options: *const u8,
    options_length: usize,
) -> u32 {
    let name = text_at(name, name_length);
    let options = text_at(options, options_length);
    let input = Box::new(BrowserFile {
        length: input_length,
        position: 0,
    });
    let mut report_progress =
        |done: usize, total: usize| unsafe { progress(done as u32, total as u32) };
    match crate::convert(&name, input, &options, &mut report_progress) {
        Ok(converted) => {
            unsafe {
                finished(
                    converted.epub.as_ptr(),
                    converted.epub.len() as u32,
                    converted.summary_json.as_ptr(),
                    converted.summary_json.len() as u32,
                )
            };
            0
        }
        Err(error) => {
            let message = error.to_string();
            unsafe { failed(message.as_ptr(), message.len() as u32) };
            1
        }
    }
}
