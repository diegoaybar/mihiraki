use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::crc32;
use crate::error::{Error, Result};
use crate::inflate::inflate;
use crate::source::Input;

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_CENTRAL: u32 = 0x0605_4b50;
const ZIP64_END_OF_CENTRAL: u32 = 0x0606_4b50;
const ZIP64_LOCATOR: u32 = 0x0706_4b50;
const ZIP64_EXTRA: u16 = 0x0001;
const FLAG_ENCRYPTED: u16 = 0x0001;
const FLAG_UTF8: u16 = 0x0800;
const METHOD_STORED: u16 = 0;
const METHOD_DEFLATED: u16 = 8;

fn u16_at(data: &[u8], offset: usize) -> Result<u16> {
    data.get(offset..offset + 2)
        .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
        .ok_or_else(|| Error::archive("truncated zip structure"))
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32> {
    data.get(offset..offset + 4)
        .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .ok_or_else(|| Error::archive("truncated zip structure"))
}

fn u64_at(data: &[u8], offset: usize) -> Result<u64> {
    data.get(offset..offset + 8)
        .map(|bytes| u64::from_le_bytes(bytes.try_into().expect("slice of eight bytes")))
        .ok_or_else(|| Error::archive("truncated zip structure"))
}

#[derive(Clone, Debug)]
pub struct ZipEntry {
    pub name: String,
    flags: u16,
    method: u16,
    crc: u32,
    compressed_size: u64,
    size: u64,
    local_offset: u64,
}

impl ZipEntry {
    pub fn is_directory(&self) -> bool {
        self.name.ends_with('/')
    }
}

pub struct ZipReader {
    file: Box<dyn Input>,
    entries: Vec<ZipEntry>,
}

impl ZipReader {
    pub fn open(path: &Path) -> Result<Self> {
        Self::from_input(Box::new(File::open(path)?))
    }

    pub fn from_input(mut file: Box<dyn Input>) -> Result<Self> {
        let length = file.seek(SeekFrom::End(0))?;
        let tail_length = length.min(65_557);
        let tail_start = length - tail_length;
        let mut tail = vec![0u8; tail_length as usize];
        file.seek(SeekFrom::Start(tail_start))?;
        file.read_exact(&mut tail)?;

        let end = (0..tail.len().saturating_sub(21))
            .rev()
            .find(|&index| u32_at(&tail, index).ok() == Some(END_OF_CENTRAL))
            .ok_or_else(|| Error::archive("not a zip archive"))?;

        let mut entry_count = u16_at(&tail, end + 10)? as u64;
        let mut directory_size = u32_at(&tail, end + 12)? as u64;
        let mut directory_offset = u32_at(&tail, end + 16)? as u64;

        if entry_count == 0xFFFF || directory_size == 0xFFFF_FFFF || directory_offset == 0xFFFF_FFFF
        {
            let locator = end
                .checked_sub(20)
                .ok_or_else(|| Error::archive("missing zip64 locator"))?;
            if u32_at(&tail, locator)? != ZIP64_LOCATOR {
                return Err(Error::archive("missing zip64 locator"));
            }
            let record_offset = u64_at(&tail, locator + 8)?;
            let mut record = [0u8; 56];
            file.seek(SeekFrom::Start(record_offset))?;
            file.read_exact(&mut record)?;
            if u32_at(&record, 0)? != ZIP64_END_OF_CENTRAL {
                return Err(Error::archive("corrupt zip64 directory"));
            }
            entry_count = u64_at(&record, 32)?;
            directory_size = u64_at(&record, 40)?;
            directory_offset = u64_at(&record, 48)?;
        }

        if directory_offset
            .checked_add(directory_size)
            .is_none_or(|stop| stop > length)
        {
            return Err(Error::archive("zip directory points outside the file"));
        }
        let mut directory = vec![0u8; directory_size as usize];
        file.seek(SeekFrom::Start(directory_offset))?;
        file.read_exact(&mut directory)?;

        let mut entries = Vec::with_capacity(entry_count.min(65_536) as usize);
        let mut cursor = 0usize;
        for _ in 0..entry_count {
            if u32_at(&directory, cursor)? != CENTRAL_HEADER {
                return Err(Error::archive("corrupt zip directory"));
            }
            let flags = u16_at(&directory, cursor + 8)?;
            let method = u16_at(&directory, cursor + 10)?;
            let crc = u32_at(&directory, cursor + 16)?;
            let mut compressed_size = u32_at(&directory, cursor + 20)? as u64;
            let mut size = u32_at(&directory, cursor + 24)? as u64;
            let name_length = u16_at(&directory, cursor + 28)? as usize;
            let extra_length = u16_at(&directory, cursor + 30)? as usize;
            let comment_length = u16_at(&directory, cursor + 32)? as usize;
            let mut local_offset = u32_at(&directory, cursor + 42)? as u64;
            let name_start = cursor + 46;
            let extra_start = name_start + name_length;
            let name_bytes = directory
                .get(name_start..extra_start)
                .ok_or_else(|| Error::archive("corrupt zip directory"))?;
            let name = String::from_utf8_lossy(name_bytes).replace('\\', "/");
            let extra = directory
                .get(extra_start..extra_start + extra_length)
                .ok_or_else(|| Error::archive("corrupt zip directory"))?;

            let mut field = 0usize;
            while field + 4 <= extra.len() {
                let id = u16_at(extra, field)?;
                let field_length = u16_at(extra, field + 2)? as usize;
                if id == ZIP64_EXTRA {
                    let mut value = field + 4;
                    if size == 0xFFFF_FFFF {
                        size = u64_at(extra, value)?;
                        value += 8;
                    }
                    if compressed_size == 0xFFFF_FFFF {
                        compressed_size = u64_at(extra, value)?;
                        value += 8;
                    }
                    if local_offset == 0xFFFF_FFFF {
                        local_offset = u64_at(extra, value)?;
                    }
                }
                field += 4 + field_length;
            }

            entries.push(ZipEntry {
                name,
                flags,
                method,
                crc,
                compressed_size,
                size,
                local_offset,
            });
            cursor = extra_start + extra_length + comment_length;
        }
        Ok(ZipReader { file, entries })
    }

    pub fn entries(&self) -> &[ZipEntry] {
        &self.entries
    }

    pub fn read(&mut self, entry: &ZipEntry) -> Result<Vec<u8>> {
        let raw = self.read_raw(entry)?;
        decode(entry, raw)
    }

    pub fn read_raw(&mut self, entry: &ZipEntry) -> Result<Vec<u8>> {
        if entry.flags & FLAG_ENCRYPTED != 0 {
            return Err(Error::archive(format!("{} is encrypted", entry.name)));
        }
        let mut header = [0u8; 30];
        self.file.seek(SeekFrom::Start(entry.local_offset))?;
        self.file.read_exact(&mut header)?;
        if u32_at(&header, 0)? != LOCAL_HEADER {
            return Err(Error::archive(format!("corrupt zip entry {}", entry.name)));
        }
        let skip = u16_at(&header, 26)? as i64 + u16_at(&header, 28)? as i64;
        self.file.seek(SeekFrom::Current(skip))?;
        let mut compressed = vec![0u8; entry.compressed_size as usize];
        self.file.read_exact(&mut compressed)?;
        Ok(compressed)
    }
}

pub fn decode(entry: &ZipEntry, compressed: Vec<u8>) -> Result<Vec<u8>> {
    let data = match entry.method {
        METHOD_STORED => compressed,
        METHOD_DEFLATED => inflate(&compressed, entry.size as usize)
            .map_err(|error| Error::archive(format!("{}: {error}", entry.name)))?,
        other => {
            return Err(Error::archive(format!(
                "{} uses zip compression method {other}, which is not supported",
                entry.name
            )))
        }
    };
    if data.len() as u64 != entry.size || crc32::checksum(&data) != entry.crc {
        return Err(Error::archive(format!(
            "{} is damaged (checksum mismatch)",
            entry.name
        )));
    }
    Ok(data)
}

pub struct ZipWriter<W: Write> {
    output: W,
    offset: u64,
    directory: Vec<u8>,
    count: usize,
    dos_time: u16,
    dos_date: u16,
}

impl<W: Write> ZipWriter<W> {
    pub fn new(output: W, dos_time: u16, dos_date: u16) -> Self {
        ZipWriter {
            output,
            offset: 0,
            directory: Vec::new(),
            count: 0,
            dos_time,
            dos_date,
        }
    }

    pub fn add_stored(&mut self, name: &str, data: &[u8]) -> Result<()> {
        let too_large = || Error::archive("EPUB would be larger than 4 GB, which is not supported");
        let size = u32::try_from(data.len()).map_err(|_| too_large())?;
        let offset = u32::try_from(self.offset).map_err(|_| too_large())?;
        let name_length =
            u16::try_from(name.len()).map_err(|_| Error::archive("file name too long"))?;
        let crc = crc32::checksum(data);

        let mut header = Vec::with_capacity(30 + name.len());
        header.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
        header.extend_from_slice(&20u16.to_le_bytes());
        header.extend_from_slice(&FLAG_UTF8.to_le_bytes());
        header.extend_from_slice(&METHOD_STORED.to_le_bytes());
        header.extend_from_slice(&self.dos_time.to_le_bytes());
        header.extend_from_slice(&self.dos_date.to_le_bytes());
        header.extend_from_slice(&crc.to_le_bytes());
        header.extend_from_slice(&size.to_le_bytes());
        header.extend_from_slice(&size.to_le_bytes());
        header.extend_from_slice(&name_length.to_le_bytes());
        header.extend_from_slice(&0u16.to_le_bytes());
        header.extend_from_slice(name.as_bytes());
        self.output.write_all(&header)?;
        self.output.write_all(data)?;

        let directory = &mut self.directory;
        directory.extend_from_slice(&CENTRAL_HEADER.to_le_bytes());
        directory.extend_from_slice(&((3u16 << 8) | 20).to_le_bytes());
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&FLAG_UTF8.to_le_bytes());
        directory.extend_from_slice(&METHOD_STORED.to_le_bytes());
        directory.extend_from_slice(&self.dos_time.to_le_bytes());
        directory.extend_from_slice(&self.dos_date.to_le_bytes());
        directory.extend_from_slice(&crc.to_le_bytes());
        directory.extend_from_slice(&size.to_le_bytes());
        directory.extend_from_slice(&size.to_le_bytes());
        directory.extend_from_slice(&name_length.to_le_bytes());
        directory.extend_from_slice(&[0u8; 8]);
        directory.extend_from_slice(&(0o100644u32 << 16).to_le_bytes());
        directory.extend_from_slice(&offset.to_le_bytes());
        directory.extend_from_slice(name.as_bytes());

        self.offset += header.len() as u64 + data.len() as u64;
        self.count += 1;
        Ok(())
    }

    pub fn finish(mut self) -> Result<W> {
        let too_large = || Error::archive("EPUB would be larger than 4 GB, which is not supported");
        let count =
            u16::try_from(self.count).map_err(|_| Error::archive("too many files for one EPUB"))?;
        let directory_size = u32::try_from(self.directory.len()).map_err(|_| too_large())?;
        let directory_offset = u32::try_from(self.offset).map_err(|_| too_large())?;
        self.output.write_all(&self.directory)?;
        let mut end = Vec::with_capacity(22);
        end.extend_from_slice(&END_OF_CENTRAL.to_le_bytes());
        end.extend_from_slice(&[0u8; 4]);
        end.extend_from_slice(&count.to_le_bytes());
        end.extend_from_slice(&count.to_le_bytes());
        end.extend_from_slice(&directory_size.to_le_bytes());
        end.extend_from_slice(&directory_offset.to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes());
        self.output.write_all(&end)?;
        self.output.flush()?;
        Ok(self.output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn written_archive_reads_back() {
        let path = env::temp_dir().join(format!("mihiraki-zip-test-{}.zip", std::process::id()));
        let mut writer = ZipWriter::new(File::create(&path).unwrap(), 0, 0x21);
        writer
            .add_stored("mimetype", b"application/epub+zip")
            .unwrap();
        writer.add_stored("dir/page.bin", &[7u8; 1000]).unwrap();
        writer.finish().unwrap();

        let mut reader = ZipReader::open(&path).unwrap();
        let entries = reader.entries().to_vec();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "mimetype");
        assert_eq!(reader.read(&entries[0]).unwrap(), b"application/epub+zip");
        assert_eq!(reader.read(&entries[1]).unwrap(), vec![7u8; 1000]);
        std::fs::remove_file(path).unwrap();
    }
}
