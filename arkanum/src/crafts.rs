//! The recipe book: what a character can make, what it needs, and the work itself. Tier: enhanced.

use bevy::prelude::*;
use ffxi_proto::decode::CliStatus2;
use kuluu_session::companion::CompanionRequest;

use crate::library::Row;
use crate::options::WindowKey;
use crate::panel::{chars_in, paragraph, Asks, Game, Line, Pane, Panel, View, Width};
use crate::texts::item_name;
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 860.0;
const LIST_WIDTH_PX: f32 = 440.0;
const DETAIL_WIDTH_PX: f32 = 382.0;
const LINES: usize = 16;
const FIELD_CHARS: usize = 30;
const LEVEL_CHARS: usize = 4;
const CAN_CHARS: usize = 5;
const HAVE_CHARS: usize = 8;
/// The program asks this long after the last letter.
const TYPING_SECS: f64 = 0.4;
/// The recipes near the skill of the character, from this many levels below it.
const LEVELS_BELOW: i64 = 10;
const LEVELS_SHOWN: i64 = 20;
const LEVEL_STEP: i64 = 10;
/// The server refuses a recipe that is more than this many levels above the skill.
const TOO_HARD: i64 = 15;
const ALL: i64 = 99;
const TIMES: [(i64, &str); 4] = [(1, "Make 1"), (5, "5"), (12, "12"), (ALL, "All")];

const NOT_STARTED: i64 = -1;
const FAILED: i64 = 0;
const NORMAL: i64 = 1;

const CRAFTS: [(u8, &str); 8] = [
    (49, "Wood"),
    (50, "Smith"),
    (51, "Gold"),
    (52, "Cloth"),
    (53, "Leather"),
    (54, "Bone"),
    (55, "Alchemy"),
    (56, "Cooking"),
];

fn craft_name(craft: i64) -> &'static str {
    CRAFTS
        .iter()
        .find(|(id, _)| i64::from(*id) == craft)
        .map_or("?", |(_, name)| name)
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Tab {
    #[default]
    Can,
    Search,
    Craft(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Open(Tab),
    Search,
    Levels(i64),
    Pick(u32),
    Make(i64),
    Stop,
}

#[derive(Resource, Debug, Default)]
pub struct CraftsUi {
    open: bool,
    tab: Tab,
    search: String,
    /// The player looks at higher or lower recipes than the ones for the skill.
    shift: i64,
    picked: Option<u32>,
    ask_at: Option<f64>,
    /// The number of items that the player still wants, while the work goes on.
    left: Option<i64>,
    /// The last answer of the server, in words.
    result: String,
    crafted: u32,
    zone: u64,
}

/// The parts of an entry such as "1234:2:5".
fn numbers(entry: &str) -> Vec<i64> {
    entry
        .split(':')
        .map(|part| part.parse().unwrap_or_default())
        .collect()
}

fn entries(field: &str) -> impl Iterator<Item = Vec<i64>> + '_ {
    field
        .split(',')
        .filter(|entry| !entry.is_empty())
        .map(numbers)
}

fn with_count(item: i64, count: i64) -> String {
    let name = item_name(item as u16);
    if count > 1 {
        format!("{name} x{count}")
    } else {
        name
    }
}

/// The craft with the highest level is the one that the recipe is in.
fn main_skill(row: &Row) -> (i64, i64) {
    entries(row.text(6))
        .map(|skill| (skill[0], skill.get(1).copied().unwrap_or_default()))
        .max_by_key(|(_, level)| *level)
        .unwrap_or_default()
}

impl CraftsUi {
    fn own_level(game: &Game, craft: i64) -> i64 {
        game.snap()
            .skills
            .get(craft as usize)
            .map_or(0, |raw| i64::from(CliStatus2::craft(*raw).level))
    }

    /// The craft and the lowest level of it that the recipe needs, when the character is below it.
    fn too_hard(game: &Game, row: &Row) -> Option<(i64, i64)> {
        entries(row.text(6))
            .map(|skill| (skill[0], skill.get(1).map_or(0, |level| level - TOO_HARD)))
            .find(|(craft, level)| Self::own_level(game, *craft) < *level)
    }

    fn levels(&self, game: &Game, craft: u8) -> (i64, i64) {
        let own = Self::own_level(game, craft.into());
        let low = (own - LEVELS_BELOW + self.shift).max(0);
        (low, low + LEVELS_SHOWN)
    }

    fn ask(&self, game: &Game, asks: &mut Asks) {
        let text = match self.tab {
            Tab::Can => "recipes can".to_string(),
            Tab::Search if self.search.trim().is_empty() => return,
            Tab::Search => format!("recipes name {}", self.search.trim()),
            Tab::Craft(craft) => {
                let (low, high) = self.levels(game, craft);
                format!("recipes craft {craft} {low} {high}")
            }
        };
        asks.server(CompanionRequest::Line { text });
    }

    fn picked<'a>(&self, game: &'a Game) -> Option<&'a Row> {
        let wanted = self.picked?;
        game.library
            .get("recipes")?
            .rows
            .iter()
            .find(|row| row.id(0) == wanted)
    }

    fn recipe_line(&self, game: &Game, row: &Row) -> Line<Act> {
        let (craft, level) = main_skill(row);
        let own = Self::own_level(game, craft);
        let tint = if Self::too_hard(game, row).is_some() {
            palette::ENEMY
        } else if level > own {
            palette::NOTICE
        } else {
            palette::MUTED
        };
        let can = row.whole(7);
        let (can, can_tint) = if can > 0 {
            (format!("x{can}"), palette::NPC)
        } else {
            (String::new(), palette::MUTED)
        };
        let item = row.whole(1);
        let line = Line::new().item(item as u16).wide(
            with_count(item, row.whole(2)),
            palette::TEXT,
            Width::Rest,
        );
        let line = if matches!(self.tab, Tab::Craft(_)) {
            line
        } else {
            line.tinted(craft_name(craft), palette::MUTED)
        };
        line.number(level.to_string(), tint, LEVEL_CHARS)
            .number(can, can_tint, CAN_CHARS)
            .on_click(Act::Pick(row.id(0)))
            .picked(self.picked == Some(row.id(0)))
    }

    fn detail_lines(&self, game: &Game) -> Vec<Line<Act>> {
        let Some(row) = self.picked(game) else {
            return vec![Line::note("Click a recipe.")];
        };
        let chars = chars_in(DETAIL_WIDTH_PX);
        let item = row.whole(1);
        let (name, texts) = game.item_text(item as u16);
        let mut lines = vec![Line::new().item(item as u16).tinted(name, palette::NOTICE)];
        for text in texts {
            lines.extend(paragraph(&text, chars, palette::TEXT));
        }
        for skill in entries(row.text(6)) {
            let level = skill.get(1).copied().unwrap_or_default();
            let own = Self::own_level(game, skill[0]);
            let tint = if own >= level {
                palette::NPC
            } else {
                palette::NOTICE
            };
            lines.push(
                Line::new()
                    .tinted(format!("{} {level}", craft_name(skill[0])), palette::TEXT)
                    .tinted(format!("you have {own}"), tint),
            );
        }
        lines.push(Line::note("It needs"));
        for need in entries(row.text(4)).chain(entries(row.text(5))) {
            let count = need.get(1).copied().unwrap_or(1);
            let have = need.get(2).copied().unwrap_or_default();
            let tint = if have >= count {
                palette::NPC
            } else {
                palette::ENEMY
            };
            lines.push(
                Line::new()
                    .item(need[0] as u16)
                    .wide(item_name(need[0] as u16), palette::TEXT, Width::Rest)
                    .number(format!("{have}/{count}"), tint, HAVE_CHARS),
            );
        }
        if let Some(entry) = Some(row.whole(8) as u16).filter(|id| *id != 0) {
            let name = ffxi_vocab::key_item_names::lookup(entry).unwrap_or("a key item");
            lines.push(Line::new().text(name));
        }
        if !row.text(3).is_empty() {
            lines.push(Line::note("High quality"));
            let mut better: Vec<_> = entries(row.text(3)).collect();
            better.dedup();
            for better in better {
                let count = better.get(1).copied().unwrap_or(1);
                lines.push(
                    Line::new()
                        .item(better[0] as u16)
                        .text(with_count(better[0], count)),
                );
            }
        }
        lines
    }

    fn foot(&self, game: &Game) -> Vec<Line<Act>> {
        let mut line = Line::new();
        if let Some(left) = self.left {
            let words = if left > 0 {
                format!("You work. {left} more after this one.")
            } else {
                "You work.".to_string()
            };
            line = line.tinted(words, palette::NOTICE).button_if(
                left > 0,
                "Stop after this one",
                Act::Stop,
            );
        } else if let Some(row) = self.picked(game) {
            if let Some((craft, level)) = Self::too_hard(game, row) {
                line = line.tinted(
                    format!("Too difficult: you need {} {level}.", craft_name(craft)),
                    palette::ENEMY,
                );
            } else if row.whole(7) > 0 {
                for (times, label) in TIMES {
                    line = line.button_if(
                        times == ALL || times <= row.whole(7),
                        label,
                        Act::Make(times),
                    );
                }
            } else {
                line = line.tinted("You do not have all of it.", palette::MUTED);
            }
        }
        vec![line.tinted(&self.result, palette::TEXT)]
    }

    /// Reads the answer after each item.
    fn read_result(&mut self, game: &Game) {
        let Some(crafted) = game.library.get("crafted") else {
            return;
        };
        if crafted.number == self.crafted {
            return;
        }
        self.crafted = crafted.number;
        let head = &crafted.head;
        let made = with_count(head.whole(3), head.whole(4));
        self.result = match head.whole(2) {
            NOT_STARTED => "The work did not start.".to_string(),
            FAILED => "It failed, and some of it is lost.".to_string(),
            NORMAL => format!("You made {made}."),
            _ => format!("High quality! You made {made}."),
        };
        let goes_on = head.whole(5) > 0 && head.whole(2) != NOT_STARTED;
        self.left = goes_on.then(|| head.whole(5) - 1);
        self.ask_at = Some(game.now());
    }
}

impl Panel for CraftsUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Crafts;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.ask_at = Some(0.0);
    }

    fn view(&self, game: &Game) -> View<Act> {
        let mut view = View::new("Recipe book");
        view.tabs = [(Tab::Can, "I can make"), (Tab::Search, "Search")]
            .into_iter()
            .chain(CRAFTS.map(|(craft, name)| (Tab::Craft(craft), name)))
            .map(|(tab, name)| (name.to_string(), Act::Open(tab), tab == self.tab))
            .collect();
        match self.tab {
            Tab::Can => {}
            Tab::Search => view.top.push(Line::new().field(
                Act::Search,
                &self.search,
                "Type the name of an item",
                Width::Chars(FIELD_CHARS),
            )),
            Tab::Craft(craft) => {
                let (low, high) = self.levels(game, craft);
                let own = Self::own_level(game, craft.into());
                view.top.push(
                    Line::new()
                        .tinted(format!("Your level is {own}."), palette::MUTED)
                        .button_if(low > 0, "Lower", Act::Levels(-LEVEL_STEP))
                        .text(format!("Levels {low} to {high}"))
                        .button("Higher", Act::Levels(LEVEL_STEP)),
                );
            }
        }
        let word = match self.tab {
            Tab::Can => "can",
            Tab::Search => "name",
            Tab::Craft(_) => "craft",
        };
        let document = game
            .library
            .get("recipes")
            .filter(|document| document.head.text(1) == word);
        let mut lines = Vec::new();
        if let Some(document) = document {
            lines.extend(document.rows.iter().map(|row| self.recipe_line(game, row)));
            let more = document.head.whole(2) - document.rows.len() as i64;
            if more > 0 {
                lines.push(Line::note(format!("And {more} more.")));
            }
            if lines.is_empty() {
                lines.push(Line::note(match self.tab {
                    Tab::Can => "You have nothing to make a thing from.",
                    _ => "There is none.",
                }));
            }
        } else if !game.library.known {
            lines.push(Line::note("This server does not have this window."));
        }
        let subject = match self.tab {
            Tab::Can => 0,
            Tab::Search => 1,
            Tab::Craft(craft) => u64::from(craft) + (self.levels(game, craft).0 as u64) * 1000,
        };
        view.panes = vec![
            Pane::new(LIST_WIDTH_PX, LINES, lines).about(subject),
            Pane::new(DETAIL_WIDTH_PX, LINES, self.detail_lines(game))
                .about(u64::from(self.picked.unwrap_or_default())),
        ];
        view.foot = self.foot(game);
        view.hint = "The things must be in your inventory. The green number is how many you can \
                     make."
            .to_string();
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        match act {
            Act::Open(tab) => {
                self.tab = tab;
                self.shift = 0;
                self.ask(game, asks);
            }
            Act::Search => {}
            Act::Levels(step) => {
                self.shift += step;
                self.ask(game, asks);
            }
            Act::Pick(id) => {
                self.picked = Some(id);
                self.result.clear();
            }
            Act::Make(times) => {
                if let Some(row) = self.picked(game) {
                    let times = times.min(row.whole(7));
                    let id = row.id(0);
                    self.left = Some(times - 1);
                    self.result.clear();
                    asks.server(CompanionRequest::Line {
                        text: format!("craft {id} {times}"),
                    });
                }
            }
            Act::Stop => {
                self.left = Some(0);
                asks.server(CompanionRequest::Line {
                    text: "craft 0 0".to_string(),
                });
            }
        }
    }

    fn typed(&mut self, _field: Act, text: String, game: &Game, _asks: &mut Asks) {
        self.search = text;
        self.ask_at = Some(game.now() + TYPING_SECS);
    }

    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        let zone = game.snap().zone_generation;
        if self.zone != zone {
            self.zone = zone;
            self.left = None;
        }
        self.read_result(game);
        if self.open && self.ask_at.is_some_and(|at| game.now() >= at) {
            self.ask_at = None;
            self.ask(game, asks);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_in_a_field_has_entries_with_numbers() {
        let needs: Vec<_> = entries("640:2:11,4096:1:0").collect();
        assert_eq!(needs, [[640, 2, 11], [4096, 1, 0]]);
        assert_eq!(entries("").count(), 0);
    }
}
