use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::crc32;
use crate::error::{Error, Result};
use crate::inflate::inflate;
use crate::source::Input;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Null,
    Bool(bool),
    Number(f64),
    Name(String),
    Text(Vec<u8>),
    Array(Vec<Value>),
    Dict(HashMap<String, Value>),
    Ref(u32),
}

impl Value {
    fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Dict(dict) => dict.get(key),
            _ => None,
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Value::Number(number) => Some(*number),
            _ => None,
        }
    }

    fn name(&self) -> Option<&str> {
        match self {
            Value::Name(name) => Some(name),
            _ => None,
        }
    }

    fn array(&self) -> &[Value] {
        match self {
            Value::Array(items) => items,
            _ => &[],
        }
    }
}

struct Parser<'a> {
    data: &'a [u8],
    at: usize,
}

fn is_delimiter(byte: u8) -> bool {
    byte.is_ascii_whitespace() || b"()<>[]{}/%".contains(&byte)
}

impl<'a> Parser<'a> {
    fn new(data: &'a [u8]) -> Self {
        Parser { data, at: 0 }
    }

    fn skip_space(&mut self) {
        while let Some(&byte) = self.data.get(self.at) {
            if byte == b'%' {
                while self
                    .data
                    .get(self.at)
                    .is_some_and(|&b| b != b'\n' && b != b'\r')
                {
                    self.at += 1;
                }
            } else if byte.is_ascii_whitespace() || byte == 0 {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    fn word(&mut self) -> &'a [u8] {
        self.skip_space();
        let start = self.at;
        while self.data.get(self.at).is_some_and(|&b| !is_delimiter(b)) {
            self.at += 1;
        }
        &self.data[start..self.at]
    }

    fn integer(&mut self) -> Option<u64> {
        std::str::from_utf8(self.word()).ok()?.parse().ok()
    }

    fn peek_keyword(&mut self, keyword: &[u8]) -> bool {
        self.skip_space();
        self.data[self.at..].starts_with(keyword)
    }

    fn value(&mut self) -> Result<Value> {
        self.skip_space();
        let byte = *self.data.get(self.at).ok_or_else(truncated)?;
        match byte {
            b'/' => {
                self.at += 1;
                let raw = self.word();
                Ok(Value::Name(decode_name(raw)))
            }
            b'(' => self.literal_string().map(Value::Text),
            b'<' if self.data.get(self.at + 1) == Some(&b'<') => {
                self.at += 2;
                let mut dict = HashMap::new();
                loop {
                    self.skip_space();
                    if self.data[self.at..].starts_with(b">>") {
                        self.at += 2;
                        return Ok(Value::Dict(dict));
                    }
                    let key = self.value()?;
                    let key = key
                        .name()
                        .ok_or_else(|| broken("dictionary key"))?
                        .to_string();
                    dict.insert(key, self.value()?);
                }
            }
            b'<' => {
                self.at += 1;
                let end = self.data[self.at..]
                    .iter()
                    .position(|&b| b == b'>')
                    .ok_or_else(truncated)?;
                let digits: Vec<u8> = self.data[self.at..self.at + end]
                    .iter()
                    .filter(|b| b.is_ascii_hexdigit())
                    .copied()
                    .collect();
                self.at += end + 1;
                let text = digits
                    .chunks(2)
                    .map(|pair| {
                        let hex = |b: u8| (b as char).to_digit(16).unwrap_or(0) as u8;
                        hex(pair[0]) << 4 | pair.get(1).map_or(0, |&b| hex(b))
                    })
                    .collect();
                Ok(Value::Text(text))
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                loop {
                    self.skip_space();
                    if self.data.get(self.at) == Some(&b']') {
                        self.at += 1;
                        return Ok(Value::Array(items));
                    }
                    items.push(self.value()?);
                }
            }
            _ => {
                let word = self.word();
                if word.is_empty() {
                    self.at += 1;
                    return Err(broken("unexpected character"));
                }
                match word {
                    b"true" => Ok(Value::Bool(true)),
                    b"false" => Ok(Value::Bool(false)),
                    b"null" => Ok(Value::Null),
                    _ => {
                        let text = std::str::from_utf8(word).map_err(|_| broken("number"))?;
                        let number: f64 = text.parse().map_err(|_| broken("number"))?;
                        let saved = self.at;
                        if let (Some(_), true) = (self.integer(), self.peek_keyword(b"R")) {
                            self.at += 1;
                            return Ok(Value::Ref(number as u32));
                        }
                        self.at = saved;
                        Ok(Value::Number(number))
                    }
                }
            }
        }
    }

    fn literal_string(&mut self) -> Result<Vec<u8>> {
        self.at += 1;
        let mut out = Vec::new();
        let mut depth = 1;
        loop {
            let byte = *self.data.get(self.at).ok_or_else(truncated)?;
            self.at += 1;
            match byte {
                b'\\' => {
                    let escaped = *self.data.get(self.at).ok_or_else(truncated)?;
                    self.at += 1;
                    match escaped {
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'\r' | b'\n' => {}
                        b'0'..=b'7' => {
                            let mut code = (escaped - b'0') as u32;
                            for _ in 0..2 {
                                match self.data.get(self.at) {
                                    Some(&d @ b'0'..=b'7') => {
                                        code = code * 8 + (d - b'0') as u32;
                                        self.at += 1;
                                    }
                                    _ => break,
                                }
                            }
                            out.push(code as u8);
                        }
                        other => out.push(other),
                    }
                }
                b'(' => {
                    depth += 1;
                    out.push(byte);
                }
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(out);
                    }
                    out.push(byte);
                }
                _ => out.push(byte),
            }
        }
    }
}

fn decode_name(raw: &[u8]) -> String {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'#' && i + 2 < raw.len() {
            if let Ok(byte) = u8::from_str_radix(&String::from_utf8_lossy(&raw[i + 1..i + 3]), 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(raw[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn truncated() -> Error {
    Error::archive("the PDF is truncated")
}

fn broken(what: &str) -> Error {
    Error::archive(format!("the PDF is damaged ({what})"))
}

fn text_of(bytes: &[u8]) -> String {
    if let Some(utf16) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = utf16
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        bytes.iter().map(|&b| b as char).collect()
    }
    .trim()
    .to_string()
}

fn zlib_inflate(data: &[u8]) -> Result<Vec<u8>> {
    let body = data.get(2..).ok_or_else(truncated)?;
    inflate(body, data.len() * 4)
}

fn unpredict(data: &[u8], row_bytes: usize, pixel_bytes: usize) -> Result<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(data.len());
    for (row_index, row) in data.chunks(row_bytes + 1).enumerate() {
        let (&filter, row) = row.split_first().ok_or_else(truncated)?;
        let start = out.len();
        for (x, &value) in row.iter().enumerate() {
            let left = if x >= pixel_bytes {
                out[start + x - pixel_bytes]
            } else {
                0
            };
            let up = if row_index > 0 {
                out[start + x - row_bytes]
            } else {
                0
            };
            let up_left = if row_index > 0 && x >= pixel_bytes {
                out[start + x - row_bytes - pixel_bytes]
            } else {
                0
            };
            out.push(value.wrapping_add(match filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((left as u16 + up as u16) / 2) as u8,
                4 => {
                    let p = left as i16 + up as i16 - up_left as i16;
                    let (pa, pb, pc) = (
                        (p - left as i16).abs(),
                        (p - up as i16).abs(),
                        (p - up_left as i16).abs(),
                    );
                    if pa <= pb && pa <= pc {
                        left
                    } else if pb <= pc {
                        up
                    } else {
                        up_left
                    }
                }
                _ => return Err(broken("row predictor")),
            }));
        }
    }
    Ok(out)
}

#[derive(Clone, Debug)]
pub struct FlateImage {
    width: u32,
    height: u32,
    components: u8,
    bits: u8,
    predictor: Option<(usize, usize)>,
}

#[derive(Clone, Debug)]
pub enum Encoding {
    Jpeg,
    Flate(FlateImage),
}

#[derive(Clone, Debug)]
pub struct PdfImage {
    pub name: String,
    offset: u64,
    length: u64,
    pub encoding: Encoding,
}

enum Location {
    Offset(u64),
    Packed { stream: u32, index: usize },
}

struct Object {
    value: Value,
    stream: Option<(u64, u64)>,
}

pub struct Pdf {
    file: Box<dyn Input>,
    size: u64,
    locations: HashMap<u32, Location>,
    packed: HashMap<u32, Vec<(u32, Value)>>,
    pub images: Vec<PdfImage>,
    pub outline: Vec<(String, usize)>,
    pub title: Option<String>,
    pub author: Option<String>,
}

impl Pdf {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|error| Error::from(error).at(path))?;
        Self::from_input(Box::new(file))
    }

    pub fn from_input(mut file: Box<dyn Input>) -> Result<Self> {
        let size = file.seek(SeekFrom::End(0))?;
        let mut pdf = Pdf {
            file,
            size,
            locations: HashMap::new(),
            packed: HashMap::new(),
            images: Vec::new(),
            outline: Vec::new(),
            title: None,
            author: None,
        };
        let tail = pdf.read_at(size.saturating_sub(2048), 2048)?;
        let marker = tail
            .windows(9)
            .rposition(|window| window == b"startxref")
            .ok_or_else(|| broken("no cross-reference table"))?;
        let start = Parser::new(&tail[marker + 9..])
            .integer()
            .ok_or_else(|| broken("cross-reference offset"))?;
        let trailer = pdf.read_xref_chain(start)?;

        if let Some(info) = trailer
            .get("Info")
            .map(|info| pdf.resolve(info))
            .transpose()?
        {
            let field = |key: &str| match info.get(key) {
                Some(Value::Text(text)) => Some(text_of(text)).filter(|text| !text.is_empty()),
                _ => None,
            };
            pdf.title = field("Title");
            pdf.author = field("Author");
        }
        let root = pdf.resolve(trailer.get("Root").ok_or_else(|| broken("no catalog"))?)?;
        let pages_root = root
            .get("Pages")
            .ok_or_else(|| broken("no page tree"))?
            .clone();
        let mut page_refs = Vec::new();
        pdf.collect_pages(&pages_root, None, &mut page_refs, 0)?;
        for (number, (_, resources)) in page_refs.iter().enumerate() {
            if let Some(image) = pdf.page_image(resources, number + 1)? {
                pdf.images.push(image);
            }
        }
        if let Some(outlines) = root.get("Outlines") {
            pdf.outline = pdf.read_outline(outlines, &page_refs).unwrap_or_default();
        }
        Ok(pdf)
    }

    fn read_at(&mut self, offset: u64, length: u64) -> Result<Vec<u8>> {
        let length = length.min(self.size.saturating_sub(offset));
        let mut buffer = vec![0; length as usize];
        self.file
            .seek(SeekFrom::Start(offset))
            .and_then(|_| self.file.read_exact(&mut buffer))
            .map_err(Error::from)?;
        Ok(buffer)
    }

    pub fn read_image(&mut self, image: &PdfImage) -> Result<Vec<u8>> {
        self.read_at(image.offset, image.length)
    }

    fn read_xref_chain(&mut self, mut offset: u64) -> Result<HashMap<String, Value>> {
        let mut trailer: Option<HashMap<String, Value>> = None;
        let mut seen = Vec::new();
        loop {
            if seen.contains(&offset) {
                break;
            }
            seen.push(offset);
            let head = self.read_at(offset, 32)?;
            let section = if head.starts_with(b"xref") {
                self.read_xref_table(offset)?
            } else {
                self.read_xref_stream(offset)?
            };
            if let Some(Value::Number(stream)) = section.get("XRefStm") {
                self.read_xref_stream(*stream as u64)?;
            }
            let previous = section.get("Prev").and_then(Value::number);
            if trailer.is_none() {
                trailer = Some(section);
            }
            match previous {
                Some(previous) => offset = previous as u64,
                None => break,
            }
        }
        trailer.ok_or_else(|| broken("no trailer"))
    }

    fn read_xref_table(&mut self, offset: u64) -> Result<HashMap<String, Value>> {
        let mut length = 1 << 16;
        loop {
            let data = self.read_at(offset, length)?;
            if let Some(end) = data.windows(7).position(|window| window == b"trailer") {
                let mut parser = Parser::new(&data[4..end]);
                while let (Some(first), Some(count)) = (parser.integer(), parser.integer()) {
                    for number in first..first + count {
                        let entry_offset = parser.integer().ok_or_else(|| broken("xref entry"))?;
                        let _generation = parser.integer();
                        let kind = parser.word();
                        if kind == b"n" {
                            self.locations
                                .entry(number as u32)
                                .or_insert(Location::Offset(entry_offset));
                        }
                    }
                }
                return match Parser::new(&data[end + 7..]).value()? {
                    Value::Dict(dict) => Ok(dict),
                    _ => Err(broken("trailer")),
                };
            }
            if length >= self.size {
                return Err(broken("no trailer"));
            }
            length *= 4;
        }
    }

    fn read_xref_stream(&mut self, offset: u64) -> Result<HashMap<String, Value>> {
        let object = self.object_at(offset)?;
        let data = self.stream_data(&object)?;
        let Value::Dict(dict) = object.value else {
            return Err(broken("cross-reference stream"));
        };
        let widths: Vec<usize> = dict
            .get("W")
            .map(Value::array)
            .unwrap_or_default()
            .iter()
            .filter_map(Value::number)
            .map(|width| width as usize)
            .collect();
        if widths.len() != 3 {
            return Err(broken("cross-reference widths"));
        }
        let size = dict.get("Size").and_then(Value::number).unwrap_or(0.0) as u64;
        let index: Vec<u64> = match dict.get("Index") {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(Value::number)
                .map(|n| n as u64)
                .collect(),
            _ => vec![0, size],
        };
        let field = |bytes: &[u8]| bytes.iter().fold(0u64, |acc, &b| acc << 8 | b as u64);
        let entry_size: usize = widths.iter().sum();
        let mut entries = data.chunks_exact(entry_size);
        for range in index.chunks_exact(2) {
            for number in range[0]..range[0] + range[1] {
                let Some(entry) = entries.next() else { break };
                let kind = if widths[0] == 0 {
                    1
                } else {
                    field(&entry[..widths[0]])
                };
                let second = field(&entry[widths[0]..widths[0] + widths[1]]);
                let third = field(&entry[widths[0] + widths[1]..]);
                let location = match kind {
                    1 => Location::Offset(second),
                    2 => Location::Packed {
                        stream: second as u32,
                        index: third as usize,
                    },
                    _ => continue,
                };
                self.locations.entry(number as u32).or_insert(location);
            }
        }
        Ok(dict)
    }

    fn object_at(&mut self, offset: u64) -> Result<Object> {
        let mut length = 1 << 14;
        loop {
            let data = self.read_at(offset, length)?;
            let mut parser = Parser::new(&data);
            let parsed = (|| {
                parser.integer().ok_or_else(|| broken("object number"))?;
                parser
                    .integer()
                    .ok_or_else(|| broken("object generation"))?;
                if parser.word() != b"obj" {
                    return Err(broken("object header"));
                }
                let value = parser.value()?;
                if parser.at + 16 > data.len() && length < self.size.saturating_sub(offset) {
                    return Err(truncated());
                }
                let stream = if parser.peek_keyword(b"stream") {
                    parser.at += 6;
                    if data.get(parser.at) == Some(&b'\r') {
                        parser.at += 1;
                    }
                    if data.get(parser.at) == Some(&b'\n') {
                        parser.at += 1;
                    }
                    Some(offset + parser.at as u64)
                } else {
                    None
                };
                Ok((value, stream))
            })();
            match parsed {
                Ok((value, stream_start)) => {
                    let stream = match stream_start {
                        Some(start) => {
                            let length = match value.get("Length") {
                                Some(Value::Number(length)) => *length as u64,
                                Some(reference @ Value::Ref(_)) => self
                                    .resolve(reference)?
                                    .number()
                                    .ok_or_else(|| broken("stream length"))?
                                    as u64,
                                _ => return Err(broken("stream length")),
                            };
                            Some((start, length))
                        }
                        None => None,
                    };
                    return Ok(Object { value, stream });
                }
                Err(_) if length < self.size.saturating_sub(offset) => length *= 8,
                Err(error) => return Err(error),
            }
        }
    }

    fn stream_data(&mut self, object: &Object) -> Result<Vec<u8>> {
        let (start, length) = object.stream.ok_or_else(|| broken("expected a stream"))?;
        let raw = self.read_at(start, length)?;
        let filters: Vec<&str> = match object.value.get("Filter") {
            Some(Value::Name(name)) => vec![name],
            Some(Value::Array(items)) => items.iter().filter_map(Value::name).collect(),
            _ => vec![],
        };
        match filters.as_slice() {
            [] => Ok(raw),
            ["FlateDecode"] => {
                let data = zlib_inflate(&raw)?;
                let parms = object.value.get("DecodeParms");
                let predictor = parms
                    .and_then(|p| p.get("Predictor"))
                    .and_then(Value::number)
                    .unwrap_or(1.0);
                if predictor >= 10.0 {
                    let columns = parms
                        .and_then(|p| p.get("Columns"))
                        .and_then(Value::number)
                        .unwrap_or(1.0) as usize;
                    unpredict(&data, columns, 1)
                } else {
                    Ok(data)
                }
            }
            other => Err(Error::archive(format!(
                "unsupported PDF stream encoding {other:?}"
            ))),
        }
    }

    fn resolve(&mut self, value: &Value) -> Result<Value> {
        let Value::Ref(number) = value else {
            return Ok(value.clone());
        };
        match self.locations.get(number) {
            Some(Location::Offset(offset)) => {
                let offset = *offset;
                Ok(self.object_at(offset)?.value)
            }
            Some(Location::Packed { stream, index }) => {
                let (stream, index) = (*stream, *index);
                if !self.packed.contains_key(&stream) {
                    let objects = self.unpack(stream)?;
                    self.packed.insert(stream, objects);
                }
                self.packed[&stream]
                    .get(index)
                    .filter(|(packed_number, _)| packed_number == number)
                    .or_else(|| self.packed[&stream].iter().find(|(n, _)| n == number))
                    .map(|(_, value)| value.clone())
                    .ok_or_else(|| broken("object stream index"))
            }
            None => Ok(Value::Null),
        }
    }

    fn unpack(&mut self, stream: u32) -> Result<Vec<(u32, Value)>> {
        let Some(Location::Offset(offset)) = self.locations.get(&stream) else {
            return Err(broken("object stream location"));
        };
        let object = self.object_at(*offset)?;
        let data = self.stream_data(&object)?;
        let count = object.value.get("N").and_then(Value::number).unwrap_or(0.0) as usize;
        let first = object
            .value
            .get("First")
            .and_then(Value::number)
            .unwrap_or(0.0) as usize;
        let mut header = Parser::new(&data[..first.min(data.len())]);
        let pairs: Vec<(u32, usize)> = (0..count)
            .map_while(|_| Some((header.integer()? as u32, header.integer()? as usize)))
            .collect();
        pairs
            .into_iter()
            .map(|(number, at)| {
                let mut parser = Parser::new(data.get(first + at..).ok_or_else(truncated)?);
                Ok((number, parser.value()?))
            })
            .collect()
    }

    fn collect_pages(
        &mut self,
        node: &Value,
        inherited: Option<Value>,
        pages: &mut Vec<(Value, Option<Value>)>,
        depth: usize,
    ) -> Result<()> {
        if depth > 64 {
            return Err(broken("page tree too deep"));
        }
        let dict = self.resolve(node)?;
        let resources = match dict.get("Resources") {
            Some(resources) => Some(self.resolve(resources)?),
            None => inherited,
        };
        match dict.get("Kids") {
            Some(kids) => {
                for kid in self.resolve(kids)?.array().to_vec() {
                    self.collect_pages(&kid, resources.clone(), pages, depth + 1)?;
                }
            }
            None => pages.push((node.clone(), resources)),
        }
        Ok(())
    }

    fn page_image(&mut self, resources: &Option<Value>, number: usize) -> Result<Option<PdfImage>> {
        let Some(resources) = resources else {
            return Ok(None);
        };
        let Some(xobjects) = resources.get("XObject") else {
            return Ok(None);
        };
        let Value::Dict(xobjects) = self.resolve(xobjects)? else {
            return Ok(None);
        };
        let mut best: Option<(u64, PdfImage)> = None;
        for reference in xobjects.values() {
            let Value::Ref(object_number) = reference else {
                continue;
            };
            let Some(Location::Offset(offset)) = self.locations.get(object_number) else {
                continue;
            };
            let object = self.object_at(*offset)?;
            let dict = &object.value;
            if dict.get("Subtype").and_then(Value::name) != Some("Image") {
                continue;
            }
            let Some((start, length)) = object.stream else {
                continue;
            };
            let width = dict.get("Width").and_then(Value::number).unwrap_or(0.0) as u32;
            let height = dict.get("Height").and_then(Value::number).unwrap_or(0.0) as u32;
            let filters: Vec<String> = match dict.get("Filter") {
                Some(Value::Name(name)) => vec![name.clone()],
                Some(Value::Array(items)) => items
                    .iter()
                    .filter_map(Value::name)
                    .map(String::from)
                    .collect(),
                _ => vec![],
            };
            let encoding = match filters
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice()
            {
                ["DCTDecode"] => Encoding::Jpeg,
                ["FlateDecode"] => {
                    let space = match dict.get("ColorSpace") {
                        Some(value @ Value::Array(_)) => value
                            .array()
                            .first()
                            .and_then(Value::name)
                            .map(String::from),
                        Some(Value::Name(name)) => Some(name.clone()),
                        _ => None,
                    };
                    let components = match space.as_deref() {
                        Some("DeviceGray" | "CalGray") => 1,
                        Some("DeviceRGB" | "CalRGB") => 3,
                        Some("ICCBased") => match dict.get("ColorSpace").map(Value::array) {
                            Some([_, stream @ Value::Ref(_), ..]) => {
                                let profile = self.resolve(stream)?;
                                profile.get("N").and_then(Value::number).unwrap_or(3.0) as u8
                            }
                            _ => 3,
                        },
                        _ => continue,
                    };
                    let bits = dict
                        .get("BitsPerComponent")
                        .and_then(Value::number)
                        .unwrap_or(8.0) as u8;
                    if !(components == 1 || components == 3)
                        || !(bits == 8 || (bits == 1 && components == 1))
                    {
                        continue;
                    }
                    let parms = dict.get("DecodeParms");
                    let predictor = parms
                        .and_then(|p| p.get("Predictor"))
                        .and_then(Value::number)
                        .filter(|&p| p >= 10.0)
                        .map(|_| {
                            let row =
                                (width as usize * components as usize * bits as usize).div_ceil(8);
                            (row, (components as usize * bits as usize).div_ceil(8))
                        });
                    Encoding::Flate(FlateImage {
                        width,
                        height,
                        components,
                        bits,
                        predictor,
                    })
                }
                _ => continue,
            };
            let area = width as u64 * height as u64;
            if best.as_ref().is_none_or(|(best_area, _)| area > *best_area) {
                let extension = if matches!(encoding, Encoding::Jpeg) {
                    "jpg"
                } else {
                    "png"
                };
                best = Some((
                    area,
                    PdfImage {
                        name: format!("page-{number:04}.{extension}"),
                        offset: start,
                        length,
                        encoding,
                    },
                ));
            }
        }
        Ok(best.map(|(_, image)| image))
    }

    fn read_outline(
        &mut self,
        outlines: &Value,
        pages: &[(Value, Option<Value>)],
    ) -> Result<Vec<(String, usize)>> {
        let root = self.resolve(outlines)?;
        let mut item = root.get("First").cloned();
        let mut entries = Vec::new();
        let mut guard = 0;
        while let Some(reference) = item {
            guard += 1;
            if guard > 10_000 {
                break;
            }
            let node = self.resolve(&reference)?;
            let title = match node.get("Title") {
                Some(Value::Text(text)) => text_of(text),
                _ => String::new(),
            };
            let destination = match node.get("Dest") {
                Some(destination) => Some(self.resolve(destination)?),
                None => match node.get("A") {
                    Some(action) => self.resolve(action)?.get("D").cloned(),
                    None => None,
                },
            };
            let page = destination
                .and_then(|destination| destination.array().first().cloned())
                .and_then(|target| pages.iter().position(|(page, _)| *page == target));
            if let (false, Some(page)) = (title.is_empty(), page) {
                entries.push((title, page));
            }
            item = node.get("Next").cloned();
        }
        Ok(entries)
    }
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &byte in chunk {
            a += byte as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

fn zlib_store(data: &[u8]) -> Vec<u8> {
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = data.chunks(65_535).collect();
    for (index, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(index + 1 == blocks.len()));
        zlib.extend_from_slice(&(block.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    zlib.extend_from_slice(&adler32(data).to_be_bytes());
    zlib
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    let crc = crc32::checksum(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

pub fn flate_to_png(image: &FlateImage, raw: &[u8]) -> Result<Vec<u8>> {
    let data = zlib_inflate(raw)?;
    let row_bytes =
        (image.width as usize * image.components as usize * image.bits as usize).div_ceil(8);
    let pixels = match image.predictor {
        Some((row, pixel)) => unpredict(&data, row, pixel)?,
        None => data,
    };
    if pixels.len() < row_bytes * image.height as usize {
        return Err(truncated());
    }
    let mut rows = Vec::with_capacity((row_bytes + 1) * image.height as usize);
    for row in pixels.chunks_exact(row_bytes).take(image.height as usize) {
        rows.push(0);
        rows.extend_from_slice(row);
    }
    let zlib = zlib_store(&rows);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&image.width.to_be_bytes());
    header.extend_from_slice(&image.height.to_be_bytes());
    header.extend_from_slice(&[
        image.bits,
        if image.components == 1 { 0 } else { 2 },
        0,
        0,
        0,
    ]);
    png_chunk(&mut png, b"IHDR", &header);
    png_chunk(&mut png, b"IDAT", &zlib);
    png_chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_values_and_references() {
        let mut parser = Parser::new(
            b"<< /Type /Page /Kids [1 0 R 2 0 R] /Size 12 /T (a\\(b\\)) /H <4142> /N /A#20B >>",
        );
        let value = parser.value().unwrap();
        assert_eq!(value.get("Type"), Some(&Value::Name("Page".into())));
        assert_eq!(
            value.get("Kids").unwrap().array(),
            &[Value::Ref(1), Value::Ref(2)]
        );
        assert_eq!(value.get("Size"), Some(&Value::Number(12.0)));
        assert_eq!(value.get("T"), Some(&Value::Text(b"a(b)".to_vec())));
        assert_eq!(value.get("H"), Some(&Value::Text(b"AB".to_vec())));
        assert_eq!(value.get("N"), Some(&Value::Name("A B".into())));
    }

    #[test]
    fn utf16_titles_are_decoded() {
        assert_eq!(text_of(&[0xFE, 0xFF, 0, b'H', 0, b'i']), "Hi");
        assert_eq!(text_of(b" Chapter 1 "), "Chapter 1");
    }

    #[test]
    fn up_predictor_rows_are_restored() {
        let encoded = [2, 1, 2, 2, 1, 1];
        assert_eq!(unpredict(&encoded, 2, 1).unwrap(), vec![1, 2, 2, 3]);
    }

    fn sample_pdf(path: &Path) {
        let pixels: Vec<u8> = (0..6u8).collect();
        let image = zlib_store(&pixels);
        let mut objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R /Outlines 6 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 /Resources << /XObject << /Im0 4 0 R >> >> >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R >>".to_vec(),
            format!("<< /Subtype /Image /Width 3 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n", image.len()).into_bytes(),
            b"<< /Type /Page /Parent 2 0 R >>".to_vec(),
            b"<< /First 7 0 R >>".to_vec(),
            b"<< /Title (Opening) /Dest [5 0 R /Fit] >>".to_vec(),
        ];
        objects[3].extend_from_slice(&image);
        objects[3].extend_from_slice(b"\nendstream");
        let mut file = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(file.len());
            file.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
            file.extend_from_slice(object);
            file.extend_from_slice(b"\nendobj\n");
        }
        let xref = file.len();
        file.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
        );
        for offset in offsets {
            file.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        file.extend_from_slice(
            format!("trailer\n<< /Size {} /Root 1 0 R /Info << /Author (Jane Doe) >> >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1)
                .as_bytes(),
        );
        std::fs::write(path, file).unwrap();
    }

    #[test]
    fn reads_pages_metadata_and_outline() {
        let path = std::env::temp_dir().join(format!("mihiraki-pdf-{}.pdf", std::process::id()));
        sample_pdf(&path);
        let mut pdf = Pdf::open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let names: Vec<&str> = pdf.images.iter().map(|image| image.name.as_str()).collect();
        assert_eq!(names, ["page-0001.png", "page-0002.png"]);
        assert_eq!(pdf.author.as_deref(), Some("Jane Doe"));
        assert_eq!(pdf.outline, vec![("Opening".to_string(), 1)]);
        let image = pdf.images[1].clone();
        let raw = pdf.read_image(&image).unwrap();
        let Encoding::Flate(flate) = &image.encoding else {
            panic!("expected a flate image")
        };
        let png = flate_to_png(flate, &raw).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert_eq!(&png[16..24], &[0, 0, 0, 3, 0, 0, 0, 2]);
    }

    #[test]
    fn adler_matches_the_reference_value() {
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }
}
