//! The window with the quests and the missions. Tier: enhanced.
//!
//! The texts come from the game files. The server says what the character does now, what it did,
//! which quests it can start, and the next step of each one. It reads the step from the script of
//! the quest, so the step is always the real one. A quest whose script it can not read has only the
//! official text.

use bevy::prelude::*;
use ffxi_dat::menu_text::Log;
use kuluu_session::companion::CompanionRequest;

use crate::library::{Document, Library, Row};
use crate::map::area_name;
use crate::options::WindowKey;
use crate::panel::{chars_in, paragraph, Asks, Game, Line, Pane, Panel, View, Width};
use crate::texts::item_name;
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 900.0;
const LIST_WIDTH_PX: f32 = 430.0;
const DETAIL_WIDTH_PX: f32 = 434.0;
const LINES: usize = 19;
const FIELD_CHARS: usize = 30;
const PERSON_CHARS: usize = 18;
const SQUARE_CHARS: usize = 6;
const GIL_ITEM: u16 = u16::MAX;
const MISSION: &str = "mission";
const QUEST: &str = "quest";
/// The log of the game does not show some quests, so they have no official name.
const NO_NAME: &str = "Unlisted quest";
/// The missions of the player's own nation have the number of the nation.
const NATIONS: u8 = 3;

/// One quest or one mission, as the server names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct QuestKey {
    quest: bool,
    log: u8,
    id: u16,
}

impl QuestKey {
    fn read(row: &Row, from: usize) -> Self {
        Self {
            quest: row.text(from) == QUEST,
            log: row.id(from + 1) as u8,
            id: row.id(from + 2) as u16,
        }
    }

    /// The name that the server and the file of the options use.
    pub fn code(self) -> String {
        let kind = if self.quest { QUEST } else { MISSION };
        format!("{kind} {} {}", self.log, self.id)
    }

    fn texts(self) -> Option<Log> {
        match (self.quest, self.log) {
            (true, 0) => Some(Log::SandoriaQuests),
            (true, 1) => Some(Log::BastokQuests),
            (true, 2) => Some(Log::WindurstQuests),
            (true, 3) => Some(Log::JeunoQuests),
            (true, 4) => Some(Log::OtherQuests),
            (true, 5) => Some(Log::OutlandsQuests),
            (true, 6) => Some(Log::AhtUrhganQuests),
            (false, 0) => Some(Log::SandoriaMissions),
            (false, 1) => Some(Log::BastokMissions),
            (false, 2) => Some(Log::WindurstMissions),
            (false, 3) => Some(Log::ZilartMissions),
            (false, 4) => Some(Log::AhtUrhganMissions),
            (false, 6) => Some(Log::PromathiaMissions),
            _ => None,
        }
    }

    fn log_name(self) -> &'static str {
        match (self.quest, self.log) {
            (true, 0) => "Quests of San d'Oria",
            (true, 1) => "Quests of Bastok",
            (true, 2) => "Quests of Windurst",
            (true, 3) => "Quests of Jeuno",
            (true, 4) => "Quests of other areas",
            (true, 5) => "Quests of the Outlands",
            (true, 6) => "Quests of Aht Urhgan",
            (false, 0) => "Missions of San d'Oria",
            (false, 1) => "Missions of Bastok",
            (false, 2) => "Missions of Windurst",
            (false, 3) => "Rise of the Zilart",
            (false, 4) => "Treasures of Aht Urhgan",
            (false, 6) => "Chains of Promathia",
            _ => "Other",
        }
    }

    /// The official name.
    pub fn name(self, game: &Game) -> String {
        self.texts()
            .and_then(|log| game.texts.entry(log, self.id))
            .map(|entry| entry.name.trim_start_matches('_').trim().to_string())
            .unwrap_or_else(|| NO_NAME.to_string())
    }

    fn subject(self) -> u64 {
        let kind = if self.quest { 2 } else { 1 };
        (kind << 32) | (u64::from(self.log) << 16) | u64::from(self.id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Talk,
    Give,
    Defeat,
    Go,
    Battle,
}

impl What {
    fn read(number: i64) -> Self {
        match number {
            2 => What::Give,
            3 => What::Defeat,
            4 => What::Go,
            5 => What::Battle,
            _ => What::Talk,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Need {
    item: u16,
    count: u32,
    has: u32,
}

/// What the character can do next for a quest, or the person who has a new quest.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub key: QuestKey,
    /// The character does not have the quest at this time.
    pub new: bool,
    pub what: What,
    pub zone: u16,
    /// 0 when the step is not at a person or a thing.
    pub entity: u32,
    pub x: f64,
    pub z: f64,
    pub name: String,
    needs: Vec<Need>,
    /// The step moves the quest forward. If not, the person only says more about the quest.
    pub strong: bool,
}

impl Step {
    pub fn read(row: &Row) -> Self {
        Self {
            key: QuestKey::read(row, 1),
            new: row.text(0) == "new",
            what: What::read(row.whole(4)),
            zone: row.id(5) as u16,
            entity: row.id(6),
            x: row.number(7),
            z: row.number(8),
            name: row.text(9).to_string(),
            needs: row.text(10).split(',').filter_map(read_need).collect(),
            strong: row.yes(11),
        }
    }

    /// The character has all that the step needs.
    pub fn is_ready(&self) -> bool {
        self.needs.iter().all(|need| need.has >= need.count)
    }

    /// The step in words, without its place.
    fn words(&self) -> String {
        let name = if self.name.is_empty() {
            "the marked place"
        } else {
            &self.name
        };
        match self.what {
            What::Talk if !self.strong => format!("{name} can tell you more"),
            What::Talk if name.starts_with('?') => format!("Look at the {name}"),
            What::Talk => format!("Go to {name}"),
            What::Give => {
                let things: Vec<_> = self.needs.iter().map(need_words).collect();
                format!("Give {} to {name}", things.join(" and "))
            }
            What::Defeat => format!("Defeat {name}"),
            What::Go => format!("Go to {}", area_name(Some(self.zone))),
            What::Battle => format!("Win the battle in {}", area_name(Some(self.zone))),
        }
    }

    /// The step and its place in words.
    pub fn line(&self, game: &Game) -> String {
        with_place(&self.words(), &self.place(game))
    }

    /// The place of the step, or nothing when the words already have it.
    fn place(&self, game: &Game) -> String {
        if self.entity == 0 {
            return String::new();
        }
        let square = game.grid_place(self.zone, self.x, self.z);
        place_words(game, self.zone, square)
    }

    /// The best step comes first: one that the character can do now, in the area it is in.
    fn rank(&self, zone: Option<u16>) -> (bool, bool, bool, u32) {
        (
            !self.strong,
            !self.is_ready(),
            Some(self.zone) != zone,
            self.entity,
        )
    }
}

fn read_need(text: &str) -> Option<Need> {
    let mut parts = text.split(':');
    Some(Need {
        item: parts.next()?.parse().ok()?,
        count: parts.next()?.parse().ok()?,
        has: parts.next()?.parse().ok()?,
    })
}

fn need_words(need: &Need) -> String {
    if need.item == GIL_ITEM {
        return format!("{} gil", need.count);
    }
    let name = item_name(need.item);
    let count = if need.count > 1 {
        format!("{} ", need.count)
    } else {
        String::new()
    };
    let has = if need.has >= need.count {
        "ready".to_string()
    } else {
        format!("you have {}", need.has)
    };
    format!("{count}{name} ({has})")
}

fn with_place(words: &str, place: &str) -> String {
    if place.is_empty() {
        words.to_string()
    } else if place.starts_with('(') {
        format!("{words} {place}")
    } else {
        format!("{words}, {place}")
    }
}

fn place_words(game: &Game, zone: u16, square: Option<String>) -> String {
    let square = square.unwrap_or_default();
    if game.snap().zone_id == Some(zone) {
        return square;
    }
    format!("{} {square}", area_name(Some(zone)))
        .trim_end()
        .to_string()
}

/// The steps that the server sent last.
pub fn read_steps(library: &Library) -> Vec<Step> {
    library
        .get("queststeps")
        .map(|document| document.rows.iter().map(Step::read).collect())
        .unwrap_or_default()
}

/// The steps of one quest, the best one first.
pub fn steps_of(steps: &[Step], key: QuestKey, zone: Option<u16>) -> Vec<&Step> {
    let mut own: Vec<_> = steps
        .iter()
        .filter(|step| step.key == key && !step.new)
        .collect();
    own.sort_by_key(|step| step.rank(zone));
    own
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Now,
    Can,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Open(Tab),
    Search,
    Pick(QuestKey),
    /// Shows the quest on the screen, or hides it.
    Show(QuestKey),
    /// The person, the area and the place of a step.
    Find(u32, u16, String),
}

/// What the window asked the server last.
#[derive(Debug, Default, PartialEq, Clone, Copy)]
struct Asked {
    tab: Option<Tab>,
    steps: u32,
    zone: Option<u16>,
}

#[derive(Resource, Debug, Default)]
pub struct QuestsUi {
    open: bool,
    tab: Tab,
    search: String,
    picked: Option<QuestKey>,
    asked: Asked,
}

impl QuestsUi {
    /// The player clicked a quest that is on the screen.
    pub fn show(&mut self, key: QuestKey) {
        self.tab = Tab::Now;
        self.search.clear();
        self.picked = Some(key);
        self.asked = Asked::default();
    }

    fn matches(&self, name: &str) -> bool {
        let wanted = self.search.trim().to_lowercase();
        name.to_lowercase().contains(&wanted)
    }

    fn line(&self, key: QuestKey, name: &str) -> Line<Act> {
        Line::new()
            .wide(name, palette::TEXT, Width::Rest)
            .on_click(Act::Pick(key))
            .picked(self.picked == Some(key))
    }

    fn now_lines(&self, game: &Game, log: &Document) -> Vec<Line<Act>> {
        let zone = game.snap().zone_id;
        let steps = read_steps(&game.library);
        let now: Vec<_> = log.rows.iter().filter(|row| row.text(0) == "now").collect();
        let nation = log.head.id(1) as u8;
        let mut lines = Vec::new();
        let has_mission = now.iter().any(|row| {
            let key = QuestKey::read(row, 1);
            !key.quest && key.log < NATIONS
        });
        if !has_mission && self.search.is_empty() {
            let own = QuestKey {
                quest: false,
                log: nation,
                id: 0,
            };
            lines.push(Line::heading(own.log_name()));
            lines.push(Line::note("None now. A gate guard can give you one."));
        }
        let mut last = "";
        for row in now {
            let key = QuestKey::read(row, 1);
            let name = key.name(game);
            if !self.matches(&name) {
                continue;
            }
            if last != key.log_name() {
                last = key.log_name();
                lines.push(Line::heading(last));
            }
            let own = steps_of(&steps, key, zone);
            let (words, tint) = match own.first() {
                _ if game.options.hides(&key.code()) => ("hidden", palette::MUTED),
                Some(step) if step.strong && step.is_ready() && Some(step.zone) == zone => {
                    ("in this area", palette::NPC)
                }
                Some(step) if step.strong && !step.is_ready() => ("needs an item", palette::NOTICE),
                Some(_) => ("", palette::MUTED),
                None => ("no guide", palette::MUTED),
            };
            lines.push(self.line(key, &name).tinted(words, tint));
        }
        lines
    }

    fn can_lines(&self, game: &Game, list: &Document) -> Vec<Line<Act>> {
        let here = game.snap().zone_id;
        let mut quests: Vec<_> = list
            .rows
            .iter()
            .map(|row| {
                let key = QuestKey::read(row, 0);
                (row.id(3) as u16, key.name(game), key, row)
            })
            .filter(|(zone, name, _, _)| {
                self.matches(name) || self.matches(&area_name(Some(*zone)))
            })
            .collect();
        quests.sort_by_key(|(zone, name, _, _)| {
            (Some(*zone) != here, area_name(Some(*zone)), name.clone())
        });
        let mut lines = Vec::new();
        let mut last = None;
        for (zone, name, key, row) in quests {
            if last != Some(zone) {
                last = Some(zone);
                lines.push(Line::heading(area_name(Some(zone))));
            }
            let square = game.grid_place(zone, row.number(5), row.number(6));
            lines.push(
                self.line(key, &name)
                    .wide(row.text(7), palette::MUTED, Width::Chars(PERSON_CHARS))
                    .number(square.unwrap_or_default(), palette::NOTICE, SQUARE_CHARS),
            );
        }
        if list.head.whole(1) == 0 {
            lines.push(Line::note(
                "The server still reads the quests. Wait a moment.",
            ));
        }
        lines
    }

    fn done_lines(&self, game: &Game, log: &Document) -> Vec<Line<Act>> {
        let mut lines = Vec::new();
        for row in log.rows.iter().filter(|row| row.text(0) == "done") {
            let quests: Vec<_> = row
                .text(3)
                .split(',')
                .filter_map(|id| {
                    let key = QuestKey {
                        quest: row.text(1) == QUEST,
                        log: row.id(2) as u8,
                        id: id.parse().ok()?,
                    };
                    Some((key, key.name(game)))
                })
                .filter(|(_, name)| self.matches(name))
                .collect();
            if let Some((key, _)) = quests.first() {
                lines.push(Line::heading(format!(
                    "{} ({})",
                    key.log_name(),
                    quests.len()
                )));
            }
            lines.extend(quests.iter().map(|(key, name)| self.line(*key, name)));
        }
        lines
    }

    fn step_lines(&self, game: &Game, key: QuestKey) -> Vec<Line<Act>> {
        let steps = read_steps(&game.library);
        let own = steps_of(&steps, key, game.snap().zone_id);
        let mut lines = vec![Line::heading("What to do now")];
        if own.is_empty() {
            let chars = chars_in(DETAIL_WIDTH_PX);
            let text = "There is no guide for this part yet. The text above is from the game.";
            lines.extend(paragraph(text, chars, palette::MUTED));
        } else if own.len() > 1 && own[0].strong {
            lines.push(Line::note("Each of these helps:"));
        }
        for step in own {
            let place = step.place(game);
            let tint = match (step.strong, step.is_ready()) {
                (true, true) => palette::NPC,
                (true, false) => palette::NOTICE,
                _ => palette::TEXT,
            };
            let find = Act::Find(step.entity, step.zone, place.clone());
            let words = step.line(game);
            for line in paragraph(&words, chars_in(DETAIL_WIDTH_PX), tint) {
                lines.push(
                    line.on_click(find.clone())
                        .tip("Click to select it when it is near."),
                );
            }
        }
        lines
    }

    fn start_lines(&self, game: &Game, key: QuestKey) -> Vec<Line<Act>> {
        let row = game.library.get("questscan").and_then(|list| {
            let mut rows = list.rows.iter();
            rows.find(|row| QuestKey::read(row, 0) == key)
        });
        let Some(row) = row else {
            return Vec::new();
        };
        let zone = row.id(3) as u16;
        let square = game.grid_place(zone, row.number(5), row.number(6));
        let place = place_words(game, zone, square);
        let words = with_place(&format!("Go to {}", row.text(7)), &place);
        let find = Act::Find(row.id(4), zone, place);
        let mut lines = vec![Line::heading("How to start")];
        for line in paragraph(&words, chars_in(DETAIL_WIDTH_PX), palette::NPC) {
            lines.push(line.on_click(find.clone()));
        }
        lines
    }

    fn detail(&self, game: &Game) -> Vec<Line<Act>> {
        let Some(key) = self.picked else {
            return vec![Line::note("Click a quest or a mission.")];
        };
        let chars = chars_in(DETAIL_WIDTH_PX);
        let mut lines = vec![Line::heading(key.name(game))];
        let entry = key.texts().and_then(|log| game.texts.entry(log, key.id));
        if let Some(entry) = entry {
            let text = entry.lines.join("\n");
            lines.extend(paragraph(text.trim(), chars, palette::TEXT));
        }
        match self.tab {
            Tab::Now => {
                lines.extend(self.step_lines(game, key));
                let hidden = game.options.hides(&key.code());
                let label = if hidden {
                    "Show it on the screen"
                } else {
                    "Hide it on the screen"
                };
                lines.push(Line::new().button(label, Act::Show(key)));
            }
            Tab::Can => lines.extend(self.start_lines(game, key)),
            Tab::Done => {}
        }
        let reward = game
            .library
            .get("quest")
            .filter(|document| QuestKey::read(&document.head, 1) == key)
            .map(reward_lines)
            .unwrap_or_default();
        if !reward.is_empty() {
            lines.push(Line::heading("What you get"));
            lines.extend(reward);
        }
        lines
    }
}

fn reward_lines(document: &Document) -> Vec<Line<Act>> {
    let mut rows: Vec<_> = document
        .rows
        .iter()
        .filter_map(|row| {
            let id = row.id(1) as u16;
            let line = match row.text(0) {
                "gil" => Line::new().text(format!("{} gil", row.whole(1))),
                "exp" => Line::new().text(format!("{} experience points", row.whole(1))),
                "item" => Line::new().item(id).text(item_name(id)),
                "key" => {
                    let name = ffxi_vocab::key_item_names::lookup(id)?;
                    Line::new().text(format!("Key item: {name}"))
                }
                "title" => Line::new().text("A title"),
                "fame" => Line::new().text("Fame"),
                _ => return None,
            };
            Some((row.text(0), line))
        })
        .collect();
    rows.sort_by_key(|(word, _)| matches!(*word, "title" | "fame"));
    rows.into_iter().map(|(_, line)| line).collect()
}

impl Panel for QuestsUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Quests;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.asked = Asked::default();
    }

    fn view(&self, game: &Game) -> View<Act> {
        let mut view = View::new("Quests and missions");
        view.tabs = [
            (Tab::Now, "You do now"),
            (Tab::Can, "You can start"),
            (Tab::Done, "Done"),
        ]
        .map(|(tab, label)| (label.to_string(), Act::Open(tab), tab == self.tab))
        .to_vec();
        view.top = vec![Line::new().field(
            Act::Search,
            &self.search,
            "Type a name",
            Width::Chars(FIELD_CHARS),
        )];
        let topic = match self.tab {
            Tab::Can => "questscan",
            _ => "quests",
        };
        let mut lines = match game.library.get(topic) {
            Some(document) => match self.tab {
                Tab::Now => self.now_lines(game, document),
                Tab::Can => self.can_lines(game, document),
                Tab::Done => self.done_lines(game, document),
            },
            None if game.library.known => vec![Line::note("The server looks for them.")],
            None => vec![Line::note("This server does not give this list.")],
        };
        if lines.is_empty() {
            lines.push(Line::note("There is none."));
        }
        view.panes = vec![
            Pane::new(LIST_WIDTH_PX, LINES, lines).about(self.tab as u64),
            Pane::new(DETAIL_WIDTH_PX, LINES, self.detail(game))
                .about(self.picked.map_or(0, QuestKey::subject)),
        ];
        view.hint = match self.tab {
            Tab::Can => "You have the level and the fame for each of these quests.",
            _ => "! is a new quest. ? is the next step of one that you have.",
        }
        .to_string();
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        match act {
            Act::Open(tab) => {
                self.tab = tab;
                self.picked = None;
            }
            Act::Search => {}
            Act::Pick(key) => {
                self.picked = Some(key);
                asks.server(CompanionRequest::Line { text: key.code() });
            }
            Act::Show(key) => {
                let mut options = game.options.clone();
                let hidden = options.hides(&key.code());
                options.hide(key.code(), !hidden);
                asks.options = Some(options);
            }
            Act::Find(id, zone, place) => {
                let is_near = game.snap().entities.iter().any(|one| one.id == id);
                if is_near {
                    asks.target = Some(id);
                } else if game.snap().zone_id == Some(zone) {
                    asks.tell(format!("It is not near you. The map shows it. {place}"));
                } else {
                    asks.tell(format!("It is in {}.", area_name(Some(zone))));
                }
            }
        }
    }

    fn typed(&mut self, _field: Act, text: String, _game: &Game, _asks: &mut Asks) {
        self.search = text;
    }

    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        if !self.open {
            return;
        }
        let wanted = Asked {
            tab: Some(self.tab),
            steps: game.library.number("queststeps"),
            zone: game.snap().zone_id,
        };
        if self.asked == wanted {
            return;
        }
        if self.asked.tab.is_none() {
            if let Some(key) = self.picked {
                asks.server(CompanionRequest::Line { text: key.code() });
            }
        }
        self.asked = wanted;
        let text = match self.tab {
            Tab::Can => "quests can",
            _ => "quests",
        };
        asks.server(CompanionRequest::Line {
            text: text.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(text: &str) -> Step {
        Step::read(&Document::parse(&format!("queststeps\n{text}")).rows[0])
    }

    #[test]
    fn a_step_says_what_is_missing() {
        let give = step("step\tquest\t0\t0\t2\t100\t5\t1.5\t-2\tAaveleon\t65535:100:30\t1");
        assert_eq!(give.key.code(), "quest 0 0");
        assert!(!give.is_ready() && give.strong && !give.new);
        assert_eq!(give.words(), "Give 100 gil to Aaveleon");
        let look = step("step\tmission\t6\t110\t1\t100\t5\t0\t0\t???\t\t1");
        assert_eq!(look.key.code(), "mission 6 110");
        assert!(look.is_ready());
        assert_eq!(look.words(), "Look at the ???");
    }

    #[test]
    fn the_best_step_is_the_one_that_can_be_done_here() {
        let steps = [
            step("step\tquest\t0\t0\t1\t100\t1\t0\t0\tWeak\t\t0"),
            step("step\tquest\t0\t0\t2\t100\t2\t0\t0\tPoor\t600:1:0\t1"),
            step("step\tquest\t0\t0\t1\t230\t3\t0\t0\tFar\t\t1"),
            step("step\tquest\t0\t0\t1\t100\t4\t0\t0\tHere\t\t1"),
            step("new\tquest\t0\t0\t1\t100\t5\t0\t0\tNew\t\t1"),
        ];
        let names: Vec<_> = steps_of(&steps, steps[0].key, Some(100))
            .iter()
            .map(|step| step.name.as_str())
            .collect();
        assert_eq!(names, ["Here", "Far", "Poor", "Weak"]);
    }
}
