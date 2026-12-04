//! What the player knows about an enemy: the level and the difficulty before the name, and the
//! window with the details. Tier: enhanced.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::nameplate_billboard::{NameplateTag, NameplateTags};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::AgentCommand;

use crate::library::{Document, Foe, Library, Row};
use crate::options::{Options, Switch, WindowKey};
use crate::panel::{Asks, Game, Line, LookAsk, Pane, Panel, View, Width};
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 700.0;
const LEFT_WIDTH_PX: f32 = 330.0;
const RIGHT_WIDTH_PX: f32 = 334.0;
const LINES: usize = 17;
const RATE_CHARS: usize = 7;
const NAME_CHARS: usize = 13;
const PERCENT: f64 = 100.0;
const BYTE_MAX: f32 = 255.0;

/// The words and the colour of each difficulty of the server, from 0.
const DIFFICULTIES: [(&str, [u8; 3]); 8] = [
    ("Too weak to be worthwhile", [160, 160, 160]),
    ("Incredibly easy prey", [150, 200, 150]),
    ("Easy prey", [110, 220, 110]),
    ("Decent challenge", [120, 190, 255]),
    ("Even match", [255, 236, 110]),
    ("Tough", [255, 170, 70]),
    ("Very tough", [255, 100, 80]),
    ("Incredibly tough", [230, 90, 240]),
];

fn difficulty(number: u8) -> (&'static str, [u8; 3]) {
    DIFFICULTIES[usize::from(number).min(DIFFICULTIES.len() - 1)]
}

/// The words for the difficulty of an enemy, and their colour.
pub fn difficulty_words(number: u8) -> (&'static str, Color) {
    let (words, rgb) = difficulty(number);
    (words, Color::srgb_u8(rgb[0], rgb[1], rgb[2]))
}

/// "75! " is an enemy of level 75 that attacks first.
fn tag(foe: Foe) -> NameplateTag {
    let (_, rgb) = difficulty(foe.difficulty);
    NameplateTag {
        text: format!("{}{} ", foe.level, if foe.attacks() { "!" } else { "" }),
        color: [rgb[0], rgb[1], rgb[2], BYTE_MAX as u8],
    }
}

/// Puts the level before the name of each enemy.
pub fn level_tags_system(
    library: Res<Library>,
    options: Res<Options>,
    mut tags: ResMut<NameplateTags>,
) {
    if !library.is_changed() && !options.is_changed() {
        return;
    }
    tags.0 = if options.on(Switch::EnemyLevels) {
        library
            .foes
            .iter()
            .map(|(id, foe)| (*id, tag(*foe)))
            .collect()
    } else {
        default()
    };
}

#[derive(Resource, Debug, Default)]
pub struct FoeUi {
    open: bool,
    id: u32,
    /// The target in the last frame. The window follows a target that changes.
    target: Option<u32>,
}

impl FoeUi {
    fn show(&mut self, id: u32) -> CompanionRequest {
        self.open = true;
        self.id = id;
        CompanionRequest::Line {
            text: format!("foe {id}"),
        }
    }
}

/// Opens the window for an enemy that a different part of the interface asked for.
pub fn look_system(mut ask: ResMut<LookAsk>, mut ui: ResMut<FoeUi>, cmd_tx: Res<CommandTx>) {
    if let Some(id) = ask.bypass_change_detection().0.take() {
        let request = ui.show(id);
        let _ = cmd_tx.0.try_send(AgentCommand::Companion { request });
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Target,
}

/// A chance in percent, with the decimals that it needs.
fn percent(rate: f64) -> String {
    if rate >= 10.0 || rate.fract() == 0.0 {
        format!("{rate:.0}%")
    } else {
        format!("{rate:.1}%")
    }
}

/// "1 h 5 min".
pub fn time_words(seconds: i64) -> String {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    match seconds {
        s if s >= DAY => format!("{} d {} h", s / DAY, s % DAY / HOUR),
        s if s >= HOUR => format!("{} h {} min", s / HOUR, s % HOUR / MINUTE),
        s if s >= MINUTE => format!("{} min", s / MINUTE),
        s => format!("{s} s"),
    }
}

fn about(head: &Row) -> Vec<Line<Act>> {
    let (low, high) = (head.whole(4), head.whole(5));
    // A monster that is not in the world has no level and no health.
    let is_there = head.whole(3) > 0;
    let levels = match (is_there, low == high) {
        (true, true) => format!("Level {}", head.text(3)),
        (true, false) => format!("Level {}  ({low} to {high})", head.text(3)),
        (false, true) => format!("Level {low}"),
        (false, false) => format!("Level {low} to {high}"),
    };
    let jobs = [head.text(9), head.text(10)]
        .iter()
        .filter(|job| !job.is_empty() && **job != "None")
        .map(|job| job.to_uppercase())
        .collect::<Vec<_>>()
        .join("/");
    let kind = [head.text(7), head.text(8)]
        .iter()
        .filter(|word| !word.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    let mut lines = vec![Line::new().text(levels)];
    if is_there {
        let (words, tint) = difficulty_words(head.whole(6) as u8);
        lines.push(Line::new().tinted(words, tint));
    }
    lines.push(Line::note([kind, jobs].join("  ")));
    if is_there {
        lines.push(Line::note(format!("{} HP", head.text(11))));
    }
    if head.whole(12) > 0 {
        lines.push(Line::note(format!(
            "Comes back {} after its death",
            time_words(head.whole(12))
        )));
    }
    if head.yes(13) {
        lines.push(Line::new().tinted("Notorious monster", palette::NOTICE));
    }
    lines
}

fn rows<'a>(document: &'a Document, kind: &'a str) -> impl Iterator<Item = &'a Row> {
    document.rows.iter().filter(move |row| row.text(0) == kind)
}

/// More damage than usual is good for the player.
fn change_line(name: &str, change: f64) -> Line<Act> {
    let tint = if change > 0.0 {
        palette::NPC
    } else {
        palette::ENEMY
    };
    Line::new()
        .wide(name, palette::TEXT, Width::Chars(NAME_CHARS))
        .tinted(format!("{change:+.0}% damage"), tint)
}

/// A resistance rank is from -3, which is weak, to 11, which resists nearly all.
fn element_line(row: &Row) -> Option<Line<Act>> {
    let (change, rank) = (row.number(2), row.whole(3));
    let words = match rank {
        r if r <= -2 => Some(("is hit very easily", palette::NPC)),
        r if r < 0 => Some(("is hit easily", palette::NPC)),
        0 => None,
        r if r >= 8 => Some(("resists nearly all", palette::ENEMY)),
        r if r >= 4 => Some(("resists much", palette::ENEMY)),
        _ => Some(("resists some", palette::ENEMY)),
    };
    if change == 0.0 && words.is_none() {
        return None;
    }
    let mut line = Line::new().wide(row.text(1), palette::TEXT, Width::Chars(NAME_CHARS));
    if change != 0.0 {
        let tint = if change > 0.0 {
            palette::NPC
        } else {
            palette::ENEMY
        };
        line = line.tinted(format!("{change:+.0}%"), tint);
    }
    if let Some((words, tint)) = words {
        line = line.tinted(words, tint);
    }
    Some(line)
}

fn drop_lines(document: &Document, heading: &str, kind: &str, rates: bool) -> Vec<Line<Act>> {
    let mut drops: Vec<&Row> = rows(document, kind).collect();
    drops.sort_by(|a, b| b.number(2).total_cmp(&a.number(2)));
    if drops.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![Line::heading(heading)];
    lines.extend(drops.into_iter().map(|row| {
        let item = row.id(1) as u16;
        let name = ffxi_vocab::item_names::lookup(item).unwrap_or("Unknown item");
        let line = Line::new()
            .item(item)
            .wide(name, palette::TEXT, Width::Rest);
        if rates {
            line.number(
                percent(row.number(2).min(PERCENT)),
                palette::MUTED,
                RATE_CHARS,
            )
        } else {
            line
        }
    }));
    lines
}

impl Panel for FoeUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Enemy;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let Some(document) = game
            .library
            .get("foe")
            .filter(|document| document.head.id(1) == self.id)
        else {
            let mut view = View::new("Enemy");
            view.top = vec![Line::note("Select an enemy to see its details.")];
            return view;
        };
        let head = &document.head;
        let mut left = about(head);
        left.push(Line::heading("What it notices"));
        left.extend(rows(document, "sense").map(|row| Line::new().text(row.text(1))));
        let hits: Vec<_> = rows(document, "weapon")
            .map(|row| change_line(row.text(1), row.number(2)))
            .chain(rows(document, "element").filter_map(element_line))
            .collect();
        left.push(Line::heading("What works on it"));
        if hits.is_empty() {
            left.push(Line::note("All weapons and elements work as usual."));
        }
        left.extend(hits);
        let safe: Vec<&str> = rows(document, "immune").map(|row| row.text(1)).collect();
        if !safe.is_empty() {
            left.push(Line::heading("No effect on it"));
            left.extend(safe.into_iter().map(|name| Line::new().text(name)));
        }
        let mut right = drop_lines(document, "Drops", "drop", true);
        right.extend(drop_lines(document, "Steal", "steal", false));
        right.extend(drop_lines(document, "Despoil", "despoil", false));
        if right.is_empty() {
            right.push(Line::note("It drops nothing."));
        }
        let skills: Vec<&Row> = rows(document, "skill").collect();
        if !skills.is_empty() {
            right.push(Line::heading("Special attacks"));
            right.extend(skills.into_iter().map(|row| {
                let line = Line::new().wide(row.text(1), palette::TEXT, Width::Rest);
                if row.yes(2) {
                    line.tinted("area", palette::MUTED)
                } else {
                    line
                }
            }));
        }
        let subject = u64::from(self.id);
        let mut view = View::new(head.text(2));
        view.panes = vec![
            Pane::new(LEFT_WIDTH_PX, LINES, left).about(subject),
            Pane::new(RIGHT_WIDTH_PX, LINES, right).about(subject),
        ];
        if game.snap().entities.iter().any(|one| one.id == self.id) {
            view.foot = vec![Line::new().button("Target it", Act::Target)];
        }
        view
    }

    fn act(&mut self, act: Act, _game: &Game, asks: &mut Asks) {
        match act {
            Act::Target => asks.target = Some(self.id),
        }
    }

    /// The window follows the target while it is open.
    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        if !self.open {
            self.target = None;
            return;
        }
        let target = game.target.id;
        if std::mem::replace(&mut self.target, target) == target {
            return;
        }
        if let Some(id) = target.filter(|id| game.library.foes.contains_key(id)) {
            let request = self.show(id);
            asks.server(request);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tag_shows_an_enemy_that_attacks() {
        let quiet = Foe {
            level: 60,
            difficulty: 0,
            flags: 0,
        };
        assert_eq!(tag(quiet).text, "60 ");
        assert_eq!(tag(Foe { flags: 1, ..quiet }).text, "60! ");
    }

    #[test]
    fn the_times_are_short() {
        assert_eq!(time_words(45), "45 s");
        assert_eq!(time_words(3900), "1 h 5 min");
        assert_eq!(time_words(93_600), "1 d 2 h");
        assert_eq!(percent(2.5), "2.5%");
        assert_eq!(percent(24.0), "24%");
    }
}
