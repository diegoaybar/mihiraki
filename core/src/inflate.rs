use crate::error::{Error, Result};

const MAX_BITS: usize = 15;
const FAST_BITS: u32 = 10;
const FAST_MASK: u64 = (1 << FAST_BITS) - 1;

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CODE_LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn corrupt() -> Error {
    Error::archive("corrupt deflate data")
}

struct BitReader<'a> {
    data: &'a [u8],
    position: usize,
    buffer: u64,
    count: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        BitReader {
            data,
            position: 0,
            buffer: 0,
            count: 0,
        }
    }

    fn refill(&mut self) {
        while self.count <= 56 {
            let Some(&byte) = self.data.get(self.position) else {
                break;
            };
            self.buffer |= (byte as u64) << self.count;
            self.position += 1;
            self.count += 8;
        }
    }

    fn consume(&mut self, length: u32) {
        self.buffer >>= length;
        self.count -= length;
    }

    fn bits(&mut self, needed: u32) -> Result<u32> {
        while self.count < needed {
            let byte = *self.data.get(self.position).ok_or_else(corrupt)?;
            self.buffer |= (byte as u64) << self.count;
            self.position += 1;
            self.count += 8;
        }
        let value = (self.buffer & ((1u64 << needed) - 1)) as u32;
        self.buffer >>= needed;
        self.count -= needed;
        Ok(value)
    }

    fn align_to_byte(&mut self) {
        let partial = self.count % 8;
        self.buffer >>= partial;
        self.count -= partial;
    }

    fn copy_bytes(&mut self, length: usize, output: &mut Vec<u8>) -> Result<()> {
        let mut remaining = length;
        while remaining > 0 && self.count >= 8 {
            output.push(self.bits(8)? as u8);
            remaining -= 1;
        }
        let end = self.position.checked_add(remaining).ok_or_else(corrupt)?;
        let slice = self.data.get(self.position..end).ok_or_else(corrupt)?;
        output.extend_from_slice(slice);
        self.position = end;
        Ok(())
    }
}

struct Huffman {
    counts: [u16; MAX_BITS + 1],
    symbols: Vec<u16>,
    fast: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Self> {
        let mut counts = [0u16; MAX_BITS + 1];
        for &length in lengths {
            counts[length as usize] += 1;
        }
        let mut left: i32 = 1;
        for &count in &counts[1..] {
            left = (left << 1) - count as i32;
            if left < 0 {
                return Err(corrupt());
            }
        }
        let mut offsets = [0u16; MAX_BITS + 2];
        for length in 1..=MAX_BITS {
            offsets[length + 1] = offsets[length] + counts[length];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length != 0 {
                symbols[offsets[length as usize] as usize] = symbol as u16;
                offsets[length as usize] += 1;
            }
        }
        let mut fast = vec![0u16; 1 << FAST_BITS];
        let mut next_code = [0u32; MAX_BITS + 2];
        let mut code = 0u32;
        for length in 1..=MAX_BITS {
            let shorter = if length > 1 {
                counts[length - 1] as u32
            } else {
                0
            };
            code = (code + shorter) << 1;
            next_code[length] = code;
        }
        for (symbol, &length) in lengths.iter().enumerate() {
            let length = length as u32;
            if length == 0 {
                continue;
            }
            let assigned = next_code[length as usize];
            next_code[length as usize] += 1;
            if length > FAST_BITS {
                continue;
            }
            let reversed = assigned.reverse_bits() >> (32 - length);
            let mut slot = reversed as usize;
            while slot < fast.len() {
                fast[slot] = (symbol as u16) << 4 | length as u16;
                slot += 1 << length;
            }
        }
        Ok(Huffman {
            counts,
            symbols,
            fast,
        })
    }

    fn decode(&self, reader: &mut BitReader) -> Result<u16> {
        reader.refill();
        let entry = self.fast[(reader.buffer & FAST_MASK) as usize];
        let length = (entry & 0xF) as u32;
        if entry != 0 && length <= reader.count {
            reader.consume(length);
            return Ok(entry >> 4);
        }
        self.decode_slow(reader)
    }

    fn decode_slow(&self, reader: &mut BitReader) -> Result<u16> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for length in 1..=MAX_BITS {
            code |= reader.bits(1)? as i32;
            let count = self.counts[length] as i32;
            if code - first < count {
                return self
                    .symbols
                    .get((index + code - first) as usize)
                    .copied()
                    .ok_or_else(corrupt);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(corrupt())
    }
}

fn fixed_tables() -> Result<(Huffman, Huffman)> {
    let mut lengths = [0u8; 288];
    lengths[..144].fill(8);
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    lengths[280..].fill(8);
    Ok((Huffman::new(&lengths)?, Huffman::new(&[5u8; 30])?))
}

fn dynamic_tables(reader: &mut BitReader) -> Result<(Huffman, Huffman)> {
    let literal_count = reader.bits(5)? as usize + 257;
    let distance_count = reader.bits(5)? as usize + 1;
    let code_length_count = reader.bits(4)? as usize + 4;
    if literal_count > 286 || distance_count > 30 {
        return Err(corrupt());
    }
    let mut code_lengths = [0u8; 19];
    for &position in CODE_LENGTH_ORDER.iter().take(code_length_count) {
        code_lengths[position] = reader.bits(3)? as u8;
    }
    let code_length_table = Huffman::new(&code_lengths)?;

    let mut lengths = vec![0u8; literal_count + distance_count];
    let mut index = 0;
    while index < lengths.len() {
        let symbol = code_length_table.decode(reader)?;
        let (value, repeat) = match symbol {
            0..=15 => (symbol as u8, 1),
            16 => {
                let previous = *lengths.get(index.wrapping_sub(1)).ok_or_else(corrupt)?;
                (previous, 3 + reader.bits(2)? as usize)
            }
            17 => (0, 3 + reader.bits(3)? as usize),
            18 => (0, 11 + reader.bits(7)? as usize),
            _ => return Err(corrupt()),
        };
        if index + repeat > lengths.len() {
            return Err(corrupt());
        }
        lengths[index..index + repeat].fill(value);
        index += repeat;
    }
    if lengths[256] == 0 {
        return Err(corrupt());
    }
    Ok((
        Huffman::new(&lengths[..literal_count])?,
        Huffman::new(&lengths[literal_count..])?,
    ))
}

fn inflate_block(
    reader: &mut BitReader,
    literals: &Huffman,
    distances: &Huffman,
    output: &mut Vec<u8>,
) -> Result<()> {
    loop {
        let symbol = literals.decode(reader)? as usize;
        if symbol < 256 {
            output.push(symbol as u8);
            continue;
        }
        if symbol == 256 {
            return Ok(());
        }
        let length_index = symbol - 257;
        if length_index >= LENGTH_BASE.len() {
            return Err(corrupt());
        }
        let length = LENGTH_BASE[length_index] as usize
            + reader.bits(LENGTH_EXTRA[length_index] as u32)? as usize;
        let distance_index = distances.decode(reader)? as usize;
        if distance_index >= DISTANCE_BASE.len() {
            return Err(corrupt());
        }
        let distance = DISTANCE_BASE[distance_index] as usize
            + reader.bits(DISTANCE_EXTRA[distance_index] as u32)? as usize;
        if distance > output.len() {
            return Err(corrupt());
        }
        let start = output.len() - distance;
        if distance >= length {
            output.extend_from_within(start..start + length);
        } else {
            for offset in 0..length {
                let byte = output[start + offset];
                output.push(byte);
            }
        }
    }
}

pub fn inflate(data: &[u8], expected_size: usize) -> Result<Vec<u8>> {
    let mut reader = BitReader::new(data);
    let mut output = Vec::with_capacity(expected_size);
    loop {
        let last = reader.bits(1)? == 1;
        match reader.bits(2)? {
            0 => {
                reader.align_to_byte();
                let length = reader.bits(16)?;
                let complement = reader.bits(16)?;
                if length != !complement & 0xFFFF {
                    return Err(corrupt());
                }
                reader.copy_bytes(length as usize, &mut output)?;
            }
            1 => {
                let (literals, distances) = fixed_tables()?;
                inflate_block(&mut reader, &literals, &distances, &mut output)?;
            }
            2 => {
                let (literals, distances) = dynamic_tables(&mut reader)?;
                inflate_block(&mut reader, &literals, &distances, &mut output)?;
            }
            _ => return Err(corrupt()),
        }
        if last {
            return Ok(output);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::inflate;

    #[test]
    fn inflates_stored_block() {
        let data = [0x01, 0x05, 0x00, 0xFA, 0xFF, b'h', b'e', b'l', b'l', b'o'];
        assert_eq!(inflate(&data, 5).unwrap(), b"hello");
    }

    #[test]
    fn inflates_fixed_huffman_block_with_back_reference() {
        let data = [0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x27, 0x01];
        assert_eq!(inflate(&data, 0).unwrap(), b"hello hello hello hello");
    }

    #[test]
    fn inflates_dynamic_huffman_block() {
        let hex = "b5cb471682300045d1ad7c37e0b197a1bd2b2ad6590201420b04425bbdd984e3779fe931a48a5b01a814650c4754f0559464100593c8750e4953c3166e1be6dfb041b48b6a508d4a9e7b7078c1746a588c90a74a48fdba590b9d6eaf3f188ec6932908b56ce6b81ef783308a4592ca2c574559d50d66f3c572b5de6c77fbc3f174be18d7dbdd7c3c5fefcff707";
        let data: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let mut expected = b"The quick brown fox jumps over the lazy dog. ".repeat(3);
        expected.extend_from_slice(b"Pack my box with five dozen liquor jugs! 0123456789 abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ");
        assert_eq!(inflate(&data, 0).unwrap(), expected);
    }

    #[test]
    fn rejects_truncated_input() {
        assert!(inflate(&[0xcb, 0x48], 0).is_err());
    }
}
