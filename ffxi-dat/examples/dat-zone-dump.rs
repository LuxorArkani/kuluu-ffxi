//! Writes the entity names, the dialog lines and the event ids of a zone as tab-separated
//! lines. A comparison with the data of a server shows the ids that do not agree.

use std::env;

use ffxi_dat::dmsg::StringDat;
use ffxi_dat::event_dat::EventDat;
use ffxi_dat::{DatRoot, NpcNameTable};

fn main() {
    let root = DatRoot::from_env_or_default().expect("the game files");
    for zone in env::args()
        .skip(1)
        .filter_map(|arg| arg.parse::<u16>().ok())
    {
        if let Ok(names) = NpcNameTable::open(&root, zone) {
            for index in 0..names.len() {
                if let Some(id) = names.record_id(index) {
                    let name = names.lookup_by_id(id).unwrap_or_default();
                    println!("name\t{zone}\t{id}\t{name}");
                }
            }
        }
        let read = |file_id: u32| {
            let place = root.resolve(file_id).ok()?;
            std::fs::read(place.path_under(&root)).ok()
        };
        let text_file = ffxi_dat::zone_dat::string_dat_file_id(zone);
        if let Some(lines) = read(text_file).and_then(|bytes| StringDat::parse(&bytes).ok()) {
            for index in 0..lines.len() {
                let text = lines.text(index).unwrap_or_default();
                println!("text\t{zone}\t{index}\t{}", text.escape_debug());
            }
        }
        let event_file = ffxi_dat::event_locate::event_dat_file_id(zone);
        if let Some(events) = read(event_file).and_then(|bytes| EventDat::parse(&bytes).ok()) {
            for block in &events.blocks {
                println!("event\t{zone}\t{}\t{:?}", block.actor, block.event_ids);
            }
        }
    }
}
