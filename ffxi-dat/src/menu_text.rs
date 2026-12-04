//! The texts of the quests, the missions and the key items.
//!
//! The file is the one that [`crate::key_item`] reads the names from. It has one section for each
//! log of the game, and all the sections have the same layout: an entry count, then one record of
//! five words for each entry, then the texts. A record has the id, two names, and the place of a
//! list with the lines of the text. In the section of the key items the second name is the one of
//! the key item, because the first name is its article.

use std::collections::{BTreeMap, HashMap};

use crate::archive::DatRoot;
use crate::chunk;
use crate::key_item::{read_text_at, read_u32_le, text_path};

const ID_PREFIX: &[u8] = b"menu    ";
const ID_LEN: usize = 16;
const COUNT_AT: usize = ID_LEN + size_of::<u32>();
const RECORDS_AT: usize = COUNT_AT + size_of::<u32>();
const RECORD_LEN: usize = 5 * size_of::<u32>();
const NAME_WORD: usize = 1;
const SECOND_NAME_WORD: usize = 2;
const LINES_WORD: usize = 3;
/// A list that is longer is not a list of lines.
const MAX_LINES: usize = 24;

/// The name of a section in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Log {
    SandoriaQuests,
    BastokQuests,
    WindurstQuests,
    JeunoQuests,
    OtherQuests,
    OutlandsQuests,
    AhtUrhganQuests,
    SandoriaMissions,
    BastokMissions,
    WindurstMissions,
    ZilartMissions,
    PromathiaMissions,
    AhtUrhganMissions,
    Assaults,
    KeyItems,
}

impl Log {
    const EACH: [(Log, &'static [u8]); 15] = [
        (Log::SandoriaQuests, b"sd_qs_e "),
        (Log::BastokQuests, b"bs_qs_e "),
        (Log::WindurstQuests, b"ws_qs_e "),
        (Log::JeunoQuests, b"jn_qs_e "),
        (Log::OtherQuests, b"ot_qs_e "),
        (Log::OutlandsQuests, b"fr_qs_e "),
        (Log::AhtUrhganQuests, b"at_qs_e "),
        (Log::SandoriaMissions, b"sd_ms_e "),
        (Log::BastokMissions, b"bs_ms_e "),
        (Log::WindurstMissions, b"ws_ms_e "),
        (Log::ZilartMissions, b"zl_ms_e "),
        (Log::PromathiaMissions, b"pr_sc_e "),
        (Log::AhtUrhganMissions, b"at_ms_e "),
        (Log::Assaults, b"as_ms_e "),
        (Log::KeyItems, b"sc_item_"),
    ];

    fn of(id: &[u8]) -> Option<Log> {
        let name = id.strip_prefix(ID_PREFIX)?;
        Log::EACH
            .iter()
            .find(|(_, own)| *own == name)
            .map(|(log, _)| *log)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub lines: Vec<String>,
}

/// The file has Japanese texts in the places that no quest uses. They do not decode to ASCII.
fn is_used(entry: &Entry) -> bool {
    !entry.name.is_empty() && entry.name.is_ascii()
}

fn read_record(section: &[u8], at: usize, name_word: usize) -> Option<(u16, Entry)> {
    let word = |index: usize| read_u32_le(section, at + index * size_of::<u32>());
    let id = u16::try_from(word(0)?).ok()?;
    let name = read_text_at(section, word(name_word)? as usize)?;
    let list = word(LINES_WORD)? as usize;
    let count = read_u32_le(section, list)? as usize;
    let lines = (1..=count.min(MAX_LINES))
        .filter_map(|line| {
            let at = read_u32_le(section, list + line * size_of::<u32>())?;
            read_text_at(section, at as usize)
        })
        .collect();
    Some((id, Entry { name, lines }))
}

fn read_section(log: Log, section: &[u8]) -> BTreeMap<u16, Entry> {
    let name_word = match log {
        Log::KeyItems => SECOND_NAME_WORD,
        _ => NAME_WORD,
    };
    let count = read_u32_le(section, COUNT_AT).unwrap_or(0) as usize;
    let records = section.len().saturating_sub(RECORDS_AT) / RECORD_LEN;
    (0..count.min(records))
        .filter_map(|record| read_record(section, RECORDS_AT + record * RECORD_LEN, name_word))
        .filter(|(_, entry)| is_used(entry))
        .collect()
}

#[derive(Debug, Default)]
pub struct MenuTexts(HashMap<Log, BTreeMap<u16, Entry>>);

impl MenuTexts {
    pub fn open(root: &DatRoot) -> Self {
        std::fs::read(text_path(root)).map_or_else(|_| Self::default(), |bytes| Self::parse(&bytes))
    }

    pub fn parse(bytes: &[u8]) -> Self {
        Self(
            chunk::walk(bytes)
                .filter_map(|part| part.ok())
                .filter_map(|part| {
                    let log = Log::of(part.data.get(..ID_LEN)?)?;
                    Some((log, read_section(log, part.data)))
                })
                .collect(),
        )
    }

    pub fn get(&self, log: Log, id: u16) -> Option<&Entry> {
        self.0.get(&log)?.get(&id)
    }

    pub fn all(&self, log: Log) -> impl Iterator<Item = (u16, &Entry)> {
        self.0
            .get(&log)
            .into_iter()
            .flatten()
            .map(|(id, entry)| (*id, entry))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(section: &mut Vec<u8>, value: u32) {
        section.extend_from_slice(&value.to_le_bytes());
    }

    /// One record with a name and one line. A text with one letter has no rotation.
    fn section(id: &[u8; ID_LEN]) -> Vec<u8> {
        let mut section = id.to_vec();
        put(&mut section, 0);
        put(&mut section, 1);
        let list = (RECORDS_AT + RECORD_LEN) as u32;
        let texts = list + 8;
        for value in [7, texts, texts + 2, list, list, 1, texts + 4] {
            put(&mut section, value);
        }
        section.extend_from_slice(b"A\0B\0C\0");
        section
    }

    #[test]
    fn a_record_has_a_name_and_lines() {
        let quests = read_section(Log::JeunoQuests, &section(b"menu    jn_qs_e "));
        assert_eq!(quests[&7].name, "A");
        assert_eq!(quests[&7].lines, ["C"]);
        let items = read_section(Log::KeyItems, &section(b"menu    sc_item_"));
        assert_eq!(items[&7].name, "B");
    }

    #[test]
    fn a_section_that_is_too_short_is_empty() {
        assert!(read_section(Log::JeunoQuests, b"menu    jn_qs_e ").is_empty());
        assert_eq!(Log::of(b"menu    chmkfnt "), None);
    }
}
