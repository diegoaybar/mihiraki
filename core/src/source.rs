use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{Error, Result};
use crate::natsort;
use crate::pdf::{self, Encoding, Pdf, PdfImage};
use crate::zip::{self, ZipEntry, ZipReader};

pub const ZIP_EXTENSIONS: [&str; 2] = ["cbz", "zip"];
pub const TAR_EXTENSIONS: [&str; 4] = ["cbr", "rar", "cb7", "7z"];
const IMAGE_EXTENSIONS: [&str; 12] = [
    "jpg", "jpeg", "jfif", "png", "gif", "webp", "avif", "jxl", "heic", "bmp", "tif", "tiff",
];

fn extension_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub fn is_archive(path: &Path) -> bool {
    let extension = extension_of(&path.to_string_lossy());
    ZIP_EXTENSIONS.contains(&extension.as_str())
        || TAR_EXTENSIONS.contains(&extension.as_str())
        || extension == "pdf"
}

fn is_hidden(relative: &str) -> bool {
    relative
        .split('/')
        .any(|part| part.starts_with('.') || part == "__MACOSX")
}

fn is_image_name(relative: &str) -> bool {
    !is_hidden(relative) && IMAGE_EXTENSIONS.contains(&extension_of(relative).as_str())
}

fn is_comic_info(relative: &str) -> bool {
    !is_hidden(relative)
        && relative
            .rsplit('/')
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case("ComicInfo.xml"))
}

struct TempDir(PathBuf);

impl TempDir {
    fn create() -> Result<Self> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("mihiraki-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path)?;
        Ok(TempDir(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

enum Storage {
    Zip {
        reader: ZipReader,
        entries: HashMap<String, ZipEntry>,
    },
    Folder {
        root: PathBuf,
        _temp: Option<TempDir>,
    },
    Pdf {
        pdf: Pdf,
        pages: HashMap<String, PdfImage>,
    },
}

pub trait Input: Read + Seek + Send {}

impl<T: Read + Seek + Send> Input for T {}

pub struct Source {
    storage: Storage,
    images: Vec<String>,
    comic_info: Option<String>,
}

impl Source {
    pub fn open(path: &Path) -> Result<Self> {
        if path.is_dir() {
            return Self::from_folder(path.to_path_buf(), None);
        }
        let extension = extension_of(&path.to_string_lossy());
        if ZIP_EXTENSIONS.contains(&extension.as_str()) {
            Self::from_zip(ZipReader::open(path)?)
        } else if extension == "pdf" {
            Ok(Self::from_pdf(Pdf::open(path)?))
        } else if TAR_EXTENSIONS.contains(&extension.as_str()) {
            let temp = TempDir::create()?;
            let status = Command::new("tar")
                .arg("-xf")
                .arg(path)
                .arg("-C")
                .arg(&temp.0)
                .status()
                .map_err(|error| {
                    Error::archive(format!("could not run tar to extract {extension}: {error}"))
                })?;
            if !status.success() {
                return Err(Error::archive(format!(
                    "tar could not extract this .{extension} file"
                )));
            }
            let root = temp.0.clone();
            Self::from_folder(root, Some(temp))
        } else {
            Err(Error::new("unsupported input type"))
        }
    }

    pub fn from_input(name: &str, input: Box<dyn Input>) -> Result<Self> {
        let extension = extension_of(name);
        if ZIP_EXTENSIONS.contains(&extension.as_str()) {
            Self::from_zip(ZipReader::from_input(input)?)
        } else if extension == "pdf" {
            Ok(Self::from_pdf(Pdf::from_input(input)?))
        } else {
            Err(Error::new("unsupported input type"))
        }
    }

    fn from_pdf(pdf: Pdf) -> Self {
        let images = pdf.images.iter().map(|image| image.name.clone()).collect();
        let pages = pdf
            .images
            .iter()
            .map(|image| (image.name.clone(), image.clone()))
            .collect();
        Source {
            storage: Storage::Pdf { pdf, pages },
            images,
            comic_info: None,
        }
    }

    fn from_zip(reader: ZipReader) -> Result<Self> {
        let entries: HashMap<String, ZipEntry> = reader
            .entries()
            .iter()
            .filter(|e| !e.is_directory())
            .map(|e| (e.name.clone(), e.clone()))
            .collect();
        let mut images: Vec<String> = entries
            .keys()
            .filter(|n| is_image_name(n))
            .cloned()
            .collect();
        images.sort_by(|a, b| natsort::compare(a, b));
        let comic_info = shallowest(entries.keys().filter(|n| is_comic_info(n)).cloned());
        Ok(Source {
            storage: Storage::Zip { reader, entries },
            images,
            comic_info,
        })
    }

    fn from_folder(root: PathBuf, temp: Option<TempDir>) -> Result<Self> {
        let mut files = Vec::new();
        collect_files(&root, &root, &mut files)?;
        let mut images: Vec<String> = files.iter().filter(|n| is_image_name(n)).cloned().collect();
        images.sort_by(|a, b| natsort::compare(a, b));
        let comic_info = shallowest(files.into_iter().filter(|n| is_comic_info(n)));
        Ok(Source {
            storage: Storage::Folder { root, _temp: temp },
            images,
            comic_info,
        })
    }

    pub fn images(&self) -> &[String] {
        &self.images
    }

    pub fn read(&mut self, relative: &str) -> Result<Vec<u8>> {
        match &mut self.storage {
            Storage::Zip { reader, entries } => {
                let entry = find_entry(entries, relative)?;
                reader.read(&entry)
            }
            Storage::Folder { root, .. } => Ok(fs::read(root.join(relative))?),
            Storage::Pdf { .. } => self.read_raw(relative)?.decode(),
        }
    }

    pub fn outline(&self) -> &[(String, usize)] {
        match &self.storage {
            Storage::Pdf { pdf, .. } => &pdf.outline,
            _ => &[],
        }
    }

    pub fn document_title(&self) -> Option<&str> {
        match &self.storage {
            Storage::Pdf { pdf, .. } => pdf.title.as_deref(),
            _ => None,
        }
    }

    pub fn document_author(&self) -> Option<&str> {
        match &self.storage {
            Storage::Pdf { pdf, .. } => pdf.author.as_deref(),
            _ => None,
        }
    }

    pub fn read_raw(&mut self, relative: &str) -> Result<RawPage> {
        match &mut self.storage {
            Storage::Zip { reader, entries } => {
                let entry = find_entry(entries, relative)?;
                let data = reader.read_raw(&entry)?;
                Ok(RawPage {
                    data,
                    kind: RawKind::Zip(entry),
                })
            }
            Storage::Folder { root, .. } => {
                let path = root.join(relative);
                let data = fs::read(&path).map_err(|error| Error::from(error).at(&path))?;
                Ok(RawPage {
                    data,
                    kind: RawKind::Plain,
                })
            }
            Storage::Pdf { pdf, pages } => {
                let image = pages
                    .get(relative)
                    .ok_or_else(|| Error::archive(format!("{relative} is not in the PDF")))?
                    .clone();
                let data = pdf.read_image(&image)?;
                let kind = match image.encoding {
                    Encoding::Jpeg => RawKind::Plain,
                    Encoding::Flate(flate) => RawKind::Flate(flate),
                };
                Ok(RawPage { data, kind })
            }
        }
    }

    pub fn comic_info(&mut self) -> Result<Option<String>> {
        let Some(name) = self.comic_info.clone() else {
            return Ok(None);
        };
        let bytes = self.read(&name)?;
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    }
}

enum RawKind {
    Plain,
    Zip(ZipEntry),
    Flate(pdf::FlateImage),
}

pub struct RawPage {
    data: Vec<u8>,
    kind: RawKind,
}

impl RawPage {
    pub fn stored_len(&self) -> u64 {
        self.data.len() as u64
    }

    pub fn decode(self) -> Result<Vec<u8>> {
        match self.kind {
            RawKind::Plain => Ok(self.data),
            RawKind::Zip(entry) => zip::decode(&entry, self.data),
            RawKind::Flate(image) => pdf::flate_to_png(&image, &self.data),
        }
    }
}

pub fn parallelism() -> usize {
    if cfg!(target_family = "wasm") {
        return 1;
    }
    thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16)
}

fn find_entry(entries: &HashMap<String, ZipEntry>, name: &str) -> Result<ZipEntry> {
    entries
        .get(name)
        .cloned()
        .ok_or_else(|| Error::archive(format!("{name} is missing from the archive")))
}

fn shallowest(names: impl Iterator<Item = String>) -> Option<String> {
    names.min_by_key(|name| name.matches('/').count())
}

fn collect_files(root: &Path, directory: &Path, files: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            collect_files(root, &path, files)?;
        } else if file_type.is_file() {
            if let Ok(relative) = path.strip_prefix(root) {
                let parts: Vec<String> = relative
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                files.push(parts.join("/"));
            }
        }
    }
    Ok(())
}

pub fn expand_inputs(inputs: &[PathBuf]) -> (Vec<PathBuf>, Vec<String>) {
    let mut jobs = Vec::new();
    let mut problems = Vec::new();
    for input in inputs {
        if !input.exists() {
            problems.push(format!("{}: not found", input.display()));
        } else if input.is_dir() {
            let mut archives: Vec<PathBuf> = fs::read_dir(input)
                .map(|entries| {
                    entries
                        .filter_map(|e| e.ok().map(|e| e.path()))
                        .filter(|p| {
                            p.is_file()
                                && is_archive(p)
                                && !is_hidden(&p.file_name().unwrap_or_default().to_string_lossy())
                        })
                        .collect()
                })
                .unwrap_or_default();
            if archives.is_empty() {
                jobs.push(input.clone());
            } else {
                archives
                    .sort_by(|a, b| natsort::compare(&a.to_string_lossy(), &b.to_string_lossy()));
                jobs.extend(archives);
            }
        } else if is_archive(input) {
            jobs.push(input.clone());
        } else {
            problems.push(format!(
                "{}: not a CBZ, CBR, CB7, PDF or image folder",
                input.display()
            ));
        }
    }
    (jobs, problems)
}
