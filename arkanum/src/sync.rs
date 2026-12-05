//! The level sync window. Tier: enhanced.
//!
//! The party leader picks a level near the true level of one member, and can lock it. The server
//! keeps the sync: `server-src/modules/arkanum/lua/sync.lua` has the commands and the document.
//! When the world setting is off, the window uses the level sync of the game.

use bevy::prelude::*;
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::{AgentCommand, PartyOp};

use crate::library::{Document, Row};
use crate::options::WindowKey;
use crate::panel::{Asks, Game, Line, Pane, Panel, View, Width};
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 520.0;
const LIST_WIDTH_PX: f32 = 492.0;
const LINES: usize = 6;
const NAME_CHARS: usize = 16;
const LEVEL_CHARS: usize = 12;
const PICK_CHARS: usize = 4;
/// An open window asks again this often, because a member can level up.
const AGAIN_SECS: f64 = 5.0;

const HEAD_BETTER: usize = 1;
const HEAD_ACTIVE: usize = 2;
const HEAD_LEVEL: usize = 3;
const HEAD_LOCKED: usize = 4;
const HEAD_ANCHOR: usize = 5;
const HEAD_LEADER: usize = 6;
const HEAD_LEVELS: usize = 7;

const ROW_ID: usize = 0;
const ROW_NAME: usize = 1;
const ROW_TRUE: usize = 2;
const ROW_NOW: usize = 3;
const ROW_IN: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Down,
    Up,
    Lock,
    Start,
    End,
    /// The level sync of the game, to the level of this member.
    GameSync(String),
}

#[derive(Resource, Debug)]
pub struct SyncUi {
    open: bool,
    /// The level that the leader picked. None: the level of the sync, or the lowest true level.
    level: Option<i64>,
    locked: bool,
    ask_at: f64,
}

impl Default for SyncUi {
    fn default() -> Self {
        Self {
            open: false,
            level: None,
            locked: true,
            ask_at: 0.0,
        }
    }
}

/// "35-45 70-75" is two ranges of levels.
fn ranges(text: &str) -> Vec<(i64, i64)> {
    text.split_whitespace()
        .filter_map(|part| match part.split_once('-') {
            Some((low, high)) => Some((low.parse().ok()?, high.parse().ok()?)),
            None => part.parse().ok().map(|level| (level, level)),
        })
        .collect()
}

fn allowed(ranges: &[(i64, i64)], level: i64) -> bool {
    ranges
        .iter()
        .any(|(low, high)| (*low..=*high).contains(&level))
}

/// The next level that the leader can pick, up or down from this one.
fn step(ranges: &[(i64, i64)], level: i64, up: bool) -> i64 {
    let mut levels: Vec<i64> = ranges.iter().flat_map(|(low, high)| *low..=*high).collect();
    levels.sort_unstable();
    let next = if up {
        levels.iter().find(|one| **one > level)
    } else {
        levels.iter().rev().find(|one| **one < level)
    };
    next.copied().unwrap_or(level)
}

/// The level that the window shows first: the level of the sync, or else the lowest true level
/// that the leader can pick.
fn first_level(document: &Document) -> i64 {
    let ranges = ranges(document.head.text(HEAD_LEVELS));
    if document.head.yes(HEAD_ACTIVE) {
        return document.head.whole(HEAD_LEVEL);
    }
    let lowest = document
        .rows
        .iter()
        .map(|row| row.whole(ROW_TRUE))
        .filter(|level| allowed(&ranges, *level))
        .min();
    lowest
        .or_else(|| ranges.first().map(|(low, _)| *low))
        .unwrap_or(0)
}

fn state_line(document: &Document) -> Line<Act> {
    let head = &document.head;
    if !head.yes(HEAD_ACTIVE) {
        return Line::new().tinted("There is no level sync.", palette::MUTED);
    }
    let level = head.whole(HEAD_LEVEL);
    if head.yes(HEAD_LOCKED) {
        return Line::new().tinted(format!("Level {level}, locked."), palette::NOTICE);
    }
    let anchor = head.id(HEAD_ANCHOR);
    let name = document
        .rows
        .iter()
        .find(|row| row.id(ROW_ID) == anchor)
        .map(|row| row.text(ROW_NAME));
    let words = match name {
        Some(name) => format!("Level {level}. It follows the level of {name}."),
        // The level sync of the game.
        None => format!("Level {level}."),
    };
    Line::new().tinted(words, palette::NOTICE)
}

fn member_line(row: &Row, game_sync: bool) -> Line<Act> {
    let (true_level, now) = (row.whole(ROW_TRUE), row.whole(ROW_NOW));
    let level = if row.yes(ROW_IN) && now != true_level {
        format!("{now} (true {true_level})")
    } else {
        now.to_string()
    };
    let tint = if row.yes(ROW_IN) {
        palette::NOTICE
    } else {
        palette::TEXT
    };
    Line::new()
        .wide(
            row.text(ROW_NAME),
            palette::PLAYER,
            Width::Chars(NAME_CHARS),
        )
        .wide(level, tint, Width::Chars(LEVEL_CHARS))
        .button_if(
            game_sync,
            "Sync to",
            Act::GameSync(row.text(ROW_NAME).to_string()),
        )
}

impl SyncUi {
    fn read<'a>(&self, game: &'a Game) -> Option<&'a Document> {
        game.library.get("sync")
    }

    /// A level that the leader picked stops being allowed when a member levels up or leaves.
    fn picked(&self, document: &Document) -> i64 {
        let ranges = ranges(document.head.text(HEAD_LEVELS));
        self.level
            .filter(|level| allowed(&ranges, *level))
            .unwrap_or_else(|| first_level(document))
    }

    fn controls(&self, document: &Document) -> Vec<Line<Act>> {
        let head = &document.head;
        if document.rows.len() < 2 {
            return vec![Line::note("You need a party for a level sync.")];
        }
        if !head.yes(HEAD_LEADER) {
            return vec![Line::note(
                "Only the party leader can change the level sync.",
            )];
        }
        if !head.yes(HEAD_BETTER) {
            return vec![Line::new().button("End the level sync", Act::End)];
        }
        let active = head.yes(HEAD_ACTIVE);
        let level = self.picked(document);
        vec![Line::new()
            .text("Level")
            .button("-", Act::Down)
            .number(level.to_string(), palette::TEXT, PICK_CHARS)
            .button("+", Act::Up)
            .choice("Lock", Act::Lock, self.locked)
            .button(if active { "Change" } else { "Start" }, Act::Start)
            .button_if(active, "End", Act::End)]
    }
}

impl Panel for SyncUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Sync;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.level = None;
        self.ask_at = 0.0;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let mut view = View::new("Level sync");
        let Some(document) = self.read(game) else {
            view.top = vec![Line::note(if game.library.known {
                "The server looks for your party."
            } else {
                "This server does not give this window."
            })];
            return view;
        };
        let game_sync = !document.head.yes(HEAD_BETTER) && document.head.yes(HEAD_LEADER);
        view.top = vec![state_line(document)];
        let lines = document
            .rows
            .iter()
            .map(|row| member_line(row, game_sync))
            .collect();
        view.panes = vec![Pane::new(LIST_WIDTH_PX, LINES, lines)];
        view.foot = self.controls(document);
        view.hint = if document.head.yes(HEAD_BETTER) {
            "Pick a level near the level of one member. Each member gets the experience points of \
             that level for its true level. A locked sync stays until the leader ends it."
        } else {
            "The level sync of the game: each member goes down to the level of one member."
        }
        .to_string();
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        let Some(document) = self.read(game) else {
            return;
        };
        let ranges = ranges(document.head.text(HEAD_LEVELS));
        let level = self.picked(document);
        match act {
            Act::Down => self.level = Some(step(&ranges, level, false)),
            Act::Up => self.level = Some(step(&ranges, level, true)),
            Act::Lock => self.locked = !self.locked,
            Act::Start => {
                let locked = u8::from(self.locked);
                asks.server(CompanionRequest::Line {
                    text: format!("sync set {level} {locked}"),
                });
            }
            Act::End if document.head.yes(HEAD_BETTER) => {
                asks.server(CompanionRequest::Line {
                    text: "sync off".to_string(),
                });
            }
            Act::End => asks.send(AgentCommand::Party {
                op: PartyOp::EndLevelSync,
            }),
            Act::GameSync(name) => asks.send(AgentCommand::Party {
                op: PartyOp::LevelSync { name },
            }),
        }
        self.ask_at = game.now() + AGAIN_SECS;
    }

    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        if self.open && game.now() >= self.ask_at {
            self.ask_at = game.now() + AGAIN_SECS;
            asks.server(CompanionRequest::Line {
                text: "sync".to_string(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levels_of_the_server_are_ranges() {
        assert_eq!(ranges("35-45 70-75"), vec![(35, 45), (70, 75)]);
        assert_eq!(ranges("10"), vec![(10, 10)]);
        assert!(allowed(&ranges("35-45 70-75"), 72));
        assert!(!allowed(&ranges("35-45 70-75"), 50));
    }

    #[test]
    fn a_step_jumps_over_the_levels_that_are_not_allowed() {
        let levels = ranges("35-45 70-75");
        assert_eq!(step(&levels, 45, true), 70);
        assert_eq!(step(&levels, 70, false), 45);
        assert_eq!(step(&levels, 75, true), 75);
        assert_eq!(step(&levels, 35, false), 35);
    }

    #[test]
    fn the_window_starts_at_the_sync_or_at_the_lowest_true_level() {
        let idle = Document::parse(
            "sync\t1\t0\t0\t0\t0\t1\t35-45 70-75\n2\tSmokey\t75\t75\t0\n9\tCinder\t40\t40\t0",
        );
        assert_eq!(first_level(&idle), 40);
        let active = Document::parse(
            "sync\t1\t1\t37\t1\t0\t1\t35-45 70-75\n2\tSmokey\t75\t37\t1\n9\tCinder\t40\t37\t1",
        );
        assert_eq!(first_level(&active), 37);
    }
}
