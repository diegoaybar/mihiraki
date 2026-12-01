use crate::error::Result;
use crate::image_info::ImageInfo;

pub struct Page {
    pub name: String,
    pub bytes: Vec<u8>,
    pub info: ImageInfo,
    pub note: Option<String>,
}

pub trait PageProcessor: Sync {
    fn process(&self, page: Page) -> Result<Page>;
}

pub struct Passthrough;

impl PageProcessor for Passthrough {
    fn process(&self, page: Page) -> Result<Page> {
        Ok(page)
    }
}
