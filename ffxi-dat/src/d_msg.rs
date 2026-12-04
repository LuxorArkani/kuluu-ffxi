//! Parser for the `d_msg` string tables: the name and help text tables of
//! spells, abilities, mounts and more.
//!
//! The layout is from research/xi-tools/docs/events/dialogue.md ("d_msg") and
//! agrees with research/GordianXI/src/Gordian.Core/Resources/Tables/DMsgStringTable.cs.
//! Both are community references:
//!
//! ```text
//! +0x00 char[5] "d_msg"
//! +0x0A u8      not 0: each byte from the table offset to the file end is XOR 0xFF
//! +0x14 u32     file size
//! +0x18 u32     table offset
//! +0x1C u32     table size. 0: the records have a fixed stride.
//! +0x20 u32     record stride, for a table size of 0
//! +0x28 u32     record count
//! ```
//!
//! With a table size, the body starts with one `(u32 offset, u32 length)` pair
//! for each record, and the offsets are from the end of that table. A record is
//! a `u32` field count, one `(u32 offset, u32 kind)` pair for each field, and
//! the field data. A field of kind 0 is a text: a `u32`, 0x18 bytes of metadata,
//! and a string that ends with a 0 byte. Each other field is a `u32` number.

use std::path::Path;

use crate::archive::DatRoot;

const MAGIC: &[u8; 5] = b"d_msg";
const HEADER_LEN: usize = 0x40;
const XOR_FLAG_OFFSET: usize = 0x0A;
const FILE_SIZE_OFFSET: usize = 0x14;
const TABLE_OFFSET_OFFSET: usize = 0x18;
const TABLE_SIZE_OFFSET: usize = 0x1C;
const STRIDE_OFFSET: usize = 0x20;
const COUNT_OFFSET: usize = 0x28;
const XOR_MASK: u8 = 0xFF;
const TABLE_ENTRY_LEN: usize = 8;
const FIELD_ENTRY_LEN: usize = 8;
const FIELD_COUNT_LEN: usize = 4;
/// A record with more fields than this is not a record.
const MAX_FIELDS: usize = 64;
const TEXT_KIND: u32 = 0;
/// The bytes between the start of a text field and its string.
const TEXT_PREFIX_LEN: usize = 4 + 0x18;
const ASCII_PRINTABLE: std::ops::RangeInclusive<u8> = 0x20..=0x7E;
const LINE_FEED: u8 = 0x0A;

/// The file id of the spell help text table (research/xi-tools/docs/reference/named-dats.md).
pub const SPELL_HELP_FILE_ID: u32 = 0xD9B6;
/// The file id of the ability help text table (same document).
pub const ABILITY_HELP_FILE_ID: u32 = 0xD9B5;
/// The names and the orders of the assaults. The index of a record is the number of the assault.
pub const ASSAULT_FILE_ID: u32 = 0xD9A8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Text(String),
    Number(u32),
}

/// One record: its fields in file order.
pub type Record = Vec<Field>;

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    let raw = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes(raw.try_into().ok()?) as usize)
}

/// The text of a field. A byte that is not printable ASCII and not a line feed has no place in
/// the English tables, so it is left out.
fn decode_text(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|byte| **byte != 0)
        .filter_map(|byte| match *byte {
            LINE_FEED => Some('\n'),
            byte if ASCII_PRINTABLE.contains(&byte) => Some(char::from(byte)),
            _ => None,
        })
        .collect()
}

fn parse_record(block: &[u8]) -> Record {
    let Some(count) = u32_at(block, 0).filter(|count| (1..=MAX_FIELDS).contains(count)) else {
        return Vec::new();
    };
    (0..count)
        .filter_map(|index| {
            let entry = FIELD_COUNT_LEN + index * FIELD_ENTRY_LEN;
            let offset = u32_at(block, entry)?;
            let kind = u32_at(block, entry + 4)? as u32;
            if kind == TEXT_KIND {
                let text = block.get(offset + TEXT_PREFIX_LEN..)?;
                Some(Field::Text(decode_text(text)))
            } else {
                Some(Field::Number(u32_at(block, offset)? as u32))
            }
        })
        .collect()
}

/// The records of a `d_msg` file, or `None` when the bytes are not such a file.
pub fn parse(bytes: &[u8]) -> Option<Vec<Record>> {
    if bytes.len() < HEADER_LEN || !bytes.starts_with(MAGIC) {
        return None;
    }
    let file_size = u32_at(bytes, FILE_SIZE_OFFSET)
        .filter(|size| *size > 0)
        .unwrap_or(bytes.len())
        .min(bytes.len());
    let table_offset = u32_at(bytes, TABLE_OFFSET_OFFSET)?;
    let table_size = u32_at(bytes, TABLE_SIZE_OFFSET)?;
    let stride = u32_at(bytes, STRIDE_OFFSET)?;
    let count = u32_at(bytes, COUNT_OFFSET)?;
    let mut body = bytes.get(table_offset..file_size)?.to_vec();
    if bytes[XOR_FLAG_OFFSET] != 0 {
        for byte in &mut body {
            *byte ^= XOR_MASK;
        }
    }
    let records = if table_size == 0 {
        if stride == 0 {
            return None;
        }
        body.chunks_exact(stride)
            .take(count)
            .map(parse_record)
            .collect()
    } else {
        (0..count.min(table_size / TABLE_ENTRY_LEN))
            .map(|index| {
                let entry = index * TABLE_ENTRY_LEN;
                let block =
                    u32_at(&body, entry)
                        .zip(u32_at(&body, entry + 4))
                        .and_then(|(offset, len)| {
                            let start = table_size + offset;
                            body.get(start..start + len)
                        });
                block.map(parse_record).unwrap_or_default()
            })
            .collect()
    };
    Some(records)
}

/// The help texts of one table, by record index. The index of a record is the id of its spell or
/// its ability.
#[derive(Debug, Default, Clone)]
pub struct HelpTexts {
    by_index: Vec<String>,
}

impl HelpTexts {
    pub fn from_records(records: &[Record]) -> Self {
        Self {
            by_index: records
                .iter()
                .map(|record| {
                    record
                        .iter()
                        .find_map(|field| match field {
                            Field::Text(text) => Some(text.trim().to_string()),
                            Field::Number(_) => None,
                        })
                        .unwrap_or_default()
                })
                .collect(),
        }
    }

    pub fn open_path(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| parse(&bytes))
            .map(|records| Self::from_records(&records))
            .unwrap_or_default()
    }

    /// The table of `file_id` under `root`, or an empty table when the file is not there.
    pub fn open(root: &DatRoot, file_id: u32) -> Self {
        root.resolve(file_id)
            .map(|loc| Self::open_path(&loc.path_under(root)))
            .unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.by_index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_index.is_empty()
    }

    pub fn lookup(&self, id: u16) -> Option<&str> {
        self.by_index
            .get(usize::from(id))
            .map(String::as_str)
            .filter(|text| !text.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_field(text: &str) -> Vec<u8> {
        let mut field = vec![0u8; TEXT_PREFIX_LEN];
        field.extend_from_slice(text.as_bytes());
        field.push(0);
        field
    }

    /// One record with one text field.
    fn record(text: &str) -> Vec<u8> {
        let data_offset = (FIELD_COUNT_LEN + FIELD_ENTRY_LEN) as u32;
        let mut block = 1u32.to_le_bytes().to_vec();
        block.extend_from_slice(&data_offset.to_le_bytes());
        block.extend_from_slice(&TEXT_KIND.to_le_bytes());
        block.extend_from_slice(&text_field(text));
        block
    }

    /// A file with a record table, with its body XOR 0xFF as the shipped tables are.
    fn file(texts: &[&str]) -> Vec<u8> {
        let records: Vec<Vec<u8>> = texts.iter().map(|text| record(text)).collect();
        let table_size = records.len() * TABLE_ENTRY_LEN;
        let mut body = Vec::new();
        let mut data = Vec::new();
        for block in &records {
            body.extend_from_slice(&(data.len() as u32).to_le_bytes());
            body.extend_from_slice(&(block.len() as u32).to_le_bytes());
            data.extend_from_slice(block);
        }
        body.extend_from_slice(&data);
        let mut bytes = vec![0u8; HEADER_LEN];
        bytes[..MAGIC.len()].copy_from_slice(MAGIC);
        bytes[XOR_FLAG_OFFSET] = 1;
        let put = |bytes: &mut Vec<u8>, at: usize, value: usize| {
            bytes[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
        };
        put(&mut bytes, FILE_SIZE_OFFSET, HEADER_LEN + body.len());
        put(&mut bytes, TABLE_OFFSET_OFFSET, HEADER_LEN);
        put(&mut bytes, TABLE_SIZE_OFFSET, table_size);
        put(&mut bytes, COUNT_OFFSET, records.len());
        bytes.extend(body.iter().map(|byte| byte ^ XOR_MASK));
        bytes
    }

    #[test]
    fn a_table_gives_the_text_of_each_record_by_index() {
        let bytes = file(&[".", "Restores target's HP.", "Removes poison from target."]);
        let help = HelpTexts::from_records(&parse(&bytes).unwrap());
        assert_eq!(help.len(), 3);
        assert_eq!(help.lookup(1), Some("Restores target's HP."));
        assert_eq!(help.lookup(2), Some("Removes poison from target."));
        assert_eq!(help.lookup(3), None);
    }

    #[test]
    fn bytes_that_are_not_a_table_give_no_records() {
        assert!(parse(b"not a table").is_none());
        assert!(parse(&[0u8; HEADER_LEN]).is_none());
    }
}
