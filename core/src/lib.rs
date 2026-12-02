pub mod book;
pub mod check;
pub mod comicinfo;
mod crc32;
pub mod epub;
pub mod error;
pub mod image_info;
pub mod inflate;
pub mod metadata;
pub mod names;
mod natsort;
mod pdf;
pub mod plan;
pub mod process;
pub mod settings;
mod sha1;
pub mod source;
mod zip;

pub use book::{
    book_name, convert, detect, detect_in, detect_named, human_size, open_in_apple_books,
    process_page, unique_output_path, write_epub, BookBuilder, BookRequest, BookSpec,
    ConvertRequest, Detected, Summary,
};
pub use epub::Writer;
pub use error::{Error, Result};
pub use metadata::{Creator, Metadata, Role};
pub use settings::{Compression, Direction, ImageMode, PageFormat, Settings, SpreadMode};
