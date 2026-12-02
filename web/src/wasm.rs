#![allow(unsafe_code)]

use std::cell::RefCell;
use std::io::{self, Read, Seek, SeekFrom};

use crate::{Book, Processed};

#[link(wasm_import_module = "mihiraki")]
extern "C" {
    fn read_input(offset: u64, destination: *mut u8, length: u32) -> u32;
    fn page_read(name: *const u8, name_length: u32, bytes: *const u8, bytes_length: u32);
    fn page_processed(bytes: *const u8, bytes_length: u32, note: *const u8, note_length: u32);
    fn finished(epub: *const u8, epub_length: u32, summary: *const u8, summary_length: u32);
    fn failed(message: *const u8, message_length: u32);
}

thread_local! {
    static BOOK: RefCell<Option<Book>> = const { RefCell::new(None) };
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

fn take(pointer: *mut u8, length: usize) -> Vec<u8> {
    unsafe { Vec::from_raw_parts(pointer, length, length) }
}

fn take_text(pointer: *mut u8, length: usize) -> String {
    String::from_utf8_lossy(&take(pointer, length)).into_owned()
}

fn report_failure(message: &str) -> u32 {
    unsafe { failed(message.as_ptr(), message.len() as u32) };
    1
}

fn with_book(action: impl FnOnce(&mut Book) -> mihiraki_core::Result<()>) -> u32 {
    BOOK.with_borrow_mut(|book| match book.as_mut() {
        None => report_failure("no book is open"),
        Some(book) => match action(book) {
            Ok(()) => 0,
            Err(error) => report_failure(&error.to_string()),
        },
    })
}

#[no_mangle]
pub extern "C" fn mihiraki_book_open(
    name: *mut u8,
    name_length: usize,
    input_length: u64,
    options: *mut u8,
    options_length: usize,
) -> u32 {
    let name = take_text(name, name_length);
    let options = take_text(options, options_length);
    let input = Box::new(BrowserFile {
        length: input_length,
        position: 0,
    });
    match Book::open(&name, input, &options) {
        Ok(book) => {
            let pages = book.page_count() as u32;
            BOOK.set(Some(book));
            pages
        }
        Err(error) => {
            report_failure(&error.to_string());
            0
        }
    }
}

#[no_mangle]
pub extern "C" fn mihiraki_book_read(index: usize) -> u32 {
    with_book(|book| {
        let (name, bytes) = book.read_page(index)?;
        unsafe {
            page_read(
                name.as_ptr(),
                name.len() as u32,
                bytes.as_ptr(),
                bytes.len() as u32,
            )
        };
        Ok(())
    })
}

#[no_mangle]
pub extern "C" fn mihiraki_book_add(
    index: usize,
    input_bytes: u64,
    bytes: *mut u8,
    bytes_length: usize,
    note: *mut u8,
    note_length: usize,
    kept: u32,
) -> u32 {
    let bytes = take(bytes, bytes_length);
    let note = take_text(note, note_length);
    let processed = (kept != 0).then(|| Processed {
        bytes,
        note: (!note.is_empty()).then_some(note),
    });
    with_book(|book| book.add_page(index, input_bytes, processed))
}

#[no_mangle]
pub extern "C" fn mihiraki_book_finish() -> u32 {
    let Some(book) = BOOK.take() else {
        return report_failure("no book is open");
    };
    match book.finish() {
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
        Err(error) => report_failure(&error.to_string()),
    }
}

#[no_mangle]
pub extern "C" fn mihiraki_page_process(
    name: *mut u8,
    name_length: usize,
    bytes: *mut u8,
    bytes_length: usize,
    options: *mut u8,
    options_length: usize,
) -> u32 {
    let name = take_text(name, name_length);
    let bytes = take(bytes, bytes_length);
    let options = take_text(options, options_length);
    match crate::process(name, bytes, &options) {
        Ok(Some(processed)) => {
            let note = processed.note.unwrap_or_default();
            unsafe {
                page_processed(
                    processed.bytes.as_ptr(),
                    processed.bytes.len() as u32,
                    note.as_ptr(),
                    note.len() as u32,
                )
            };
            0
        }
        Ok(None) => 2,
        Err(error) => report_failure(&error.to_string()),
    }
}
