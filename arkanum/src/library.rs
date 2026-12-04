//! The documents that the scripts of the server send. Tier: enhanced.
//!
//! A document has a topic and lines with fields, see `modules/arkanum/bridge.cpp` in the server
//! tree. The program keeps the last document of each topic, and a window reads it from there. Three
//! topics are different: "foes" adds to a list, "notice" is a line for the player, and "hello" is
//! the answer of a server that has the scripts.

use std::collections::HashMap;

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::snapshot::system_chat_line;
use kuluu_render::SceneState;
use kuluu_session::companion::{CompanionRequest, CompanionUpdate};
use kuluu_session::state::{AgentCommand, AgentEvent};
use kuluu_snapshot::Stage;
use tokio::sync::broadcast;

use crate::targeting::Notice;

/// The server answers sooner than this. If not, the program asks again.
const HELLO_SECS: f64 = 4.0;
/// A server without the scripts gets this number of questions in each zone.
const HELLO_TRIES: u32 = 2;

/// One line of a document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row(Vec<String>);

impl Row {
    fn parse(line: &str) -> Self {
        Self(line.split('\t').map(str::to_string).collect())
    }

    /// The text of a field. A field that is not there is empty.
    pub fn text(&self, field: usize) -> &str {
        self.0.get(field).map_or("", String::as_str)
    }

    /// The number of a field. A field that is not a number is 0.
    pub fn number(&self, field: usize) -> f64 {
        self.text(field).parse().unwrap_or_default()
    }

    pub fn whole(&self, field: usize) -> i64 {
        self.number(field) as i64
    }

    pub fn id(&self, field: usize) -> u32 {
        self.number(field) as u32
    }

    pub fn yes(&self, field: usize) -> bool {
        self.number(field) != 0.0
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    /// The first field of the head is the topic.
    pub head: Row,
    pub rows: Vec<Row>,
    /// The number of documents that came before this one, so that a window sees a new one.
    pub number: u32,
    /// The time of the program when the document came, in seconds.
    pub came_at: f64,
}

impl Document {
    pub fn parse(text: &str) -> Self {
        let mut lines = text.lines().map(Row::parse);
        Self {
            head: lines.next().unwrap_or_default(),
            rows: lines.collect(),
            ..default()
        }
    }
}

/// What the server says about an enemy near the character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Foe {
    pub level: u8,
    /// From 0, which is too weak, to 7, which is incredibly tough.
    pub difficulty: u8,
    pub flags: u8,
}

impl Foe {
    const ATTACKS: u8 = 1;
    const NOTORIOUS: u8 = 2;

    /// The enemy attacks the character when it notices the character.
    pub fn attacks(self) -> bool {
        self.flags & Self::ATTACKS != 0
    }

    pub fn notorious(self) -> bool {
        self.flags & Self::NOTORIOUS != 0
    }
}

/// The parts of a document that is not complete.
#[derive(Debug, Default)]
struct Parts {
    serial: u16,
    texts: Vec<String>,
}

#[derive(Resource, Debug, Default)]
pub struct Library {
    documents: HashMap<String, Document>,
    pub foes: HashMap<u32, Foe>,
    /// The server has the scripts.
    pub known: bool,
    /// How many times a counter of the auction house opened.
    pub counters: u32,
    count: u32,
    parts: Parts,
    /// The character and the zone that the program said hello for.
    greeted: Option<(u32, u64)>,
    tries: u32,
    ask_at: f64,
}

impl Library {
    pub fn get(&self, topic: &str) -> Option<&Document> {
        self.documents.get(topic)
    }

    /// The number of the last document of the topic. 0 when there is none.
    pub fn number(&self, topic: &str) -> u32 {
        self.get(topic).map_or(0, |document| document.number)
    }

    /// Adds one part. The text of the document is the answer when the part is the last one.
    fn take(&mut self, serial: u16, part: u16, parts: u16, text: &str) -> Option<String> {
        if part == 0 {
            self.parts = Parts {
                serial,
                texts: Vec::new(),
            };
        }
        let held = &mut self.parts;
        if held.serial != serial || held.texts.len() != usize::from(part) {
            return None;
        }
        held.texts.push(text.to_string());
        (part + 1 == parts).then(|| std::mem::take(&mut held.texts).concat())
    }

    fn add(&mut self, text: &str, now: f64) -> Option<String> {
        let mut document = Document::parse(text);
        match document.head.text(0) {
            "hello" => self.known = true,
            "notice" => return Some(document.head.text(1).to_string()),
            "foes" => {
                for row in &document.rows {
                    self.foes.insert(
                        row.id(0),
                        Foe {
                            level: row.whole(1) as u8,
                            difficulty: row.whole(2) as u8,
                            flags: row.whole(3) as u8,
                        },
                    );
                }
            }
            _ => {
                self.count += 1;
                document.number = self.count;
                document.came_at = now;
                self.documents
                    .insert(document.head.text(0).to_string(), document);
            }
        }
        None
    }
}

/// The events of the session.
#[derive(Resource)]
pub struct ServerEvents(pub broadcast::Receiver<AgentEvent>);

pub fn read_documents_system(
    events: Option<ResMut<ServerEvents>>,
    time: Res<Time<Real>>,
    mut library: ResMut<Library>,
    mut notice: ResMut<Notice>,
    mut scene: ResMut<SceneState>,
) {
    let Some(mut events) = events else {
        return;
    };
    let now = time.elapsed_secs_f64();
    loop {
        let update = match events.0.try_recv() {
            Ok(AgentEvent::Companion { update }) => update,
            Ok(AgentEvent::AuctionMenuOpened) => {
                library.counters += 1;
                continue;
            }
            Ok(_) | Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
            Err(_) => return,
        };
        let CompanionUpdate::Page {
            serial,
            part,
            parts,
            text,
        } = update
        else {
            continue;
        };
        if let Some(text) = library.take(serial, part, parts, &text) {
            if let Some(line) = library.add(&text, now) {
                // The line also goes to the chat, where the player can read it later.
                scene.push_local_toast(system_chat_line(line.clone()));
                notice.show(line, now);
            }
        }
    }
}

/// Tells the server that this client is ready, after each change of the zone or of the character.
pub fn hello_system(
    scene: Res<SceneState>,
    time: Res<Time<Real>>,
    cmd_tx: Res<CommandTx>,
    mut library: ResMut<Library>,
) {
    let snap = &scene.snapshot;
    let Some(id) = snap.self_char_id.filter(|_| snap.stage == Stage::InZone) else {
        return;
    };
    let now = time.elapsed_secs_f64();
    let here = (id, snap.zone_generation);
    if library.greeted != Some(here) {
        if library.greeted.is_some_and(|(last, _)| last != id) {
            // These belong to the character before this one.
            for topic in ["quests", "queststeps", "questscan"] {
                library.documents.remove(topic);
            }
        }
        library.greeted = Some(here);
        library.known = false;
        library.foes.clear();
        library.documents.remove("marks");
        library.tries = 0;
        library.ask_at = now;
    }
    if library.known || library.tries >= HELLO_TRIES || now < library.ask_at {
        return;
    }
    library.tries += 1;
    library.ask_at = now + HELLO_SECS;
    let _ = cmd_tx.0.try_send(AgentCommand::Companion {
        request: CompanionRequest::Line {
            text: "hello".to_string(),
        },
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_comes_in_parts() {
        let mut library = Library::default();
        assert_eq!(library.take(4, 0, 2, "hunts\tzo"), None);
        let text = library.take(4, 1, 2, "ne\t2\n17\tArgus\n").unwrap();
        assert_eq!(library.add(&text, 1.0), None);
        let hunts = library.get("hunts").unwrap();
        assert_eq!(hunts.head.text(1), "zone");
        assert_eq!(hunts.head.whole(2), 2);
        assert_eq!(hunts.rows.len(), 1);
        assert_eq!(hunts.rows[0].id(0), 17);
        assert_eq!(hunts.rows[0].text(1), "Argus");
        assert_eq!(hunts.rows[0].text(7), "");
    }

    #[test]
    fn a_part_that_is_lost_does_no_harm() {
        let mut library = Library::default();
        assert_eq!(library.take(4, 0, 3, "a"), None);
        assert_eq!(library.take(4, 2, 3, "c"), None);
        assert_eq!(library.take(5, 0, 1, "marks"), Some("marks".to_string()));
    }

    #[test]
    fn the_enemies_add_to_the_list() {
        let mut library = Library::default();
        library.add("foes\n5\t75\t4\t3\n6\t70\t2\t0", 0.0);
        library.add("foes\n6\t71\t3\t1", 0.0);
        assert_eq!(library.foes.len(), 2);
        assert!(library.foes[&5].attacks() && library.foes[&5].notorious());
        assert_eq!(library.foes[&6].level, 71);
    }
}
