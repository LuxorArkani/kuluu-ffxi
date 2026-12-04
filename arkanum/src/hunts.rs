//! The window with the notorious monsters of the world. Tier: enhanced.

use bevy::prelude::*;
use kuluu_session::companion::CompanionRequest;

use crate::foe::time_words;
use crate::library::{Document, Row};
use crate::map::area_name;
use crate::options::WindowKey;
use crate::panel::{Asks, Game, Line, Pane, Panel, View, Width};
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 820.0;
const LIST_WIDTH_PX: f32 = 790.0;
const LINES: usize = 17;
const NAME_CHARS: usize = 25;
const ZONE_CHARS: usize = 25;
const LEVEL_CHARS: usize = 6;
const PLACE_CHARS: usize = 7;
/// The program asks for the list again after this time while the window is open.
const AGAIN_SECS: f64 = 20.0;
/// The program asks this long after the last letter.
const TYPING_SECS: f64 = 0.4;
const FIELD_WIDTH: usize = 28;

const UP: i64 = 1;
const DOWN: i64 = 2;

const WAY_LOTTERY: i64 = 2;
const WAY_FORCED: i64 = 3;
const WAY_NIGHT: i64 = 4;
const WAY_WEATHER: i64 = 5;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Tab {
    #[default]
    Zone,
    Level,
    Name,
}

impl Tab {
    const EACH: [(Tab, &'static str); 3] = [
        (Tab::Zone, "This area"),
        (Tab::Level, "For my level"),
        (Tab::Name, "Search"),
    ];

    /// The word of the server for the question.
    fn word(self) -> &'static str {
        match self {
            Tab::Zone => "zone",
            Tab::Level => "level",
            Tab::Name => "name",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Open(Tab),
    Search,
    Details(u32),
}

#[derive(Resource, Debug, Default)]
pub struct HuntsUi {
    open: bool,
    tab: Tab,
    search: String,
    ask_at: f64,
}

/// What the player can do about the monster now, and the colour of the words.
fn state_words(row: &Row, passed: i64) -> (String, Color) {
    let (dead_for, back_in, way) = (row.whole(6), row.whole(7), row.whole(8));
    if row.whole(5) == UP {
        return ("It is there now".to_string(), palette::NPC);
    }
    let holder = row.text(11);
    if row.whole(5) == DOWN {
        let left = back_in - passed;
        let dead = if dead_for >= 0 {
            format!("dead for {}", time_words(dead_for + passed))
        } else {
            "dead".to_string()
        };
        return match (way, back_in) {
            (WAY_LOTTERY, _) if left > 0 => (
                format!("{dead}, can come in {}", time_words(left)),
                palette::ENEMY,
            ),
            (WAY_LOTTERY, _) => (format!("Can come: defeat {holder}"), palette::NOTICE),
            (_, back) if back >= 0 && left > 0 => (
                format!("{dead}, back in {}", time_words(left)),
                palette::ENEMY,
            ),
            (_, back) if back >= 0 => ("Comes at any moment".to_string(), palette::NOTICE),
            _ => (dead, palette::ENEMY),
        };
    }
    let words = match way {
        WAY_LOTTERY if holder.is_empty() => "Comes in the place of a normal enemy".to_string(),
        WAY_LOTTERY => format!("Can come: defeat {holder}"),
        WAY_FORCED => "Something must call it".to_string(),
        WAY_NIGHT => "Comes at night".to_string(),
        WAY_WEATHER => "Comes in some weather".to_string(),
        _ => "Not there".to_string(),
    };
    (words, palette::MUTED)
}

fn hunt_line(game: &Game, row: &Row, zone_shown: bool, passed: i64) -> Line<Act> {
    let (words, tint) = state_words(row, passed);
    let zone = row.id(2) as u16;
    let levels = match (row.whole(3), row.whole(4)) {
        (low, high) if low == high => low.to_string(),
        (low, high) => format!("{low}-{high}"),
    };
    let line = Line::new()
        .wide(row.text(1), palette::TEXT, Width::Chars(NAME_CHARS))
        .number(levels, palette::MUTED, LEVEL_CHARS);
    let line = if zone_shown {
        line.wide(
            area_name(Some(zone)),
            palette::MUTED,
            Width::Chars(ZONE_CHARS),
        )
    } else {
        line
    };
    let place = game
        .grid_place(zone, row.number(9), row.number(10))
        .unwrap_or_default();
    line.wide(place, palette::NOTICE, Width::Chars(PLACE_CHARS))
        .wide(words, tint, Width::Rest)
        .on_click(Act::Details(row.id(0)))
        .tip("Click for the details and the drops.")
}

impl HuntsUi {
    fn ask(&mut self, now: f64, asks: &mut Asks) {
        self.ask_at = now + AGAIN_SECS;
        let text = match self.tab {
            Tab::Name if self.search.trim().is_empty() => return,
            Tab::Name => format!("hunts name {}", self.search.trim()),
            tab => format!("hunts {}", tab.word()),
        };
        asks.server(CompanionRequest::Line { text });
    }

    fn answer<'a>(&self, game: &'a Game) -> Option<&'a Document> {
        game.library
            .get("hunts")
            .filter(|document| document.head.text(1) == self.tab.word())
    }
}

impl Panel for HuntsUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Hunts;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.ask_at = 0.0;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let mut view = View::new("Notorious monsters");
        view.tabs = Tab::EACH
            .iter()
            .map(|(tab, label)| (label.to_string(), Act::Open(*tab), *tab == self.tab))
            .collect();
        if self.tab == Tab::Name {
            view.top = vec![Line::new().field(
                Act::Search,
                &self.search,
                "Type a name",
                Width::Chars(FIELD_WIDTH),
            )];
        }
        let mut lines = Vec::new();
        if let Some(document) = self.answer(game) {
            let passed = (game.now() - document.came_at) as i64;
            lines = document
                .rows
                .iter()
                .map(|row| hunt_line(game, row, self.tab != Tab::Zone, passed))
                .collect();
            let more = document.head.whole(2) - document.rows.len() as i64;
            if more > 0 {
                lines.push(Line::note(format!("And {more} more. Search for a name.")));
            }
            if lines.is_empty() {
                lines.push(Line::note("There is none."));
            }
        } else if self.tab != Tab::Name {
            lines.push(Line::note(if game.library.known {
                "The server looks for them."
            } else {
                "This server does not give this list."
            }));
        }
        view.panes = vec![Pane::new(LIST_WIDTH_PX, LINES, lines).about(self.tab as u64)];
        view.hint = "The world remembers when a notorious monster was defeated.".to_string();
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        match act {
            Act::Open(tab) => {
                self.tab = tab;
                self.ask(game.now(), asks);
            }
            Act::Details(id) => asks.look = Some(id),
            Act::Search => {}
        }
    }

    fn typed(&mut self, _field: Act, text: String, game: &Game, _asks: &mut Asks) {
        self.search = text;
        self.ask_at = game.now() + TYPING_SECS;
    }

    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        if self.open && game.now() >= self.ask_at {
            self.ask(game.now(), asks);
        }
    }
}
