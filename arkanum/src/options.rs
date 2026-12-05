//! What the player chose for this program: the options of the settings window and the key of each
//! window. Tier: client-only.
//!
//! The options are in a file of lines, each with a name and a value. A name that the program does
//! not know is ignored, so a file of a newer program does no harm.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::ui::TextFocus;

const OPTIONS_FILE: &str = "arkanum-options.txt";
const NO_KEY: &str = "none";
/// The name of a key option starts with this.
const KEY_PREFIX: &str = "key-";
const HIDDEN_QUEST: &str = "hidden-quest";

/// A window that has a key or a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowKey {
    Bag,
    Spells,
    Character,
    Companions,
    Map,
    /// The bags of all the characters of the account.
    Storage,
    /// The places that the player can go to.
    Travel,
    /// The jobs and the merits of the player and the companions.
    Jobs,
    /// The recipe book.
    Crafts,
    /// The key items.
    KeyItems,
    /// The delivery box.
    Mail,
    /// The auction house.
    Market,
    /// The macros and the gear sets.
    Sets,
    /// The signs for enemies and places.
    Marks,
    /// The quests and the missions.
    Quests,
    /// The friends of the player.
    Friends,
    /// The notorious monsters.
    Hunts,
    /// The level sync of the party.
    Sync,
    /// The details of an enemy.
    Enemy,
    /// The list of all the windows.
    Windows,
    Settings,
}

impl WindowKey {
    pub const EACH: [WindowKey; 21] = [
        WindowKey::Bag,
        WindowKey::Spells,
        WindowKey::Character,
        WindowKey::Companions,
        WindowKey::Map,
        WindowKey::Storage,
        WindowKey::Travel,
        WindowKey::Jobs,
        WindowKey::Crafts,
        WindowKey::KeyItems,
        WindowKey::Mail,
        WindowKey::Market,
        WindowKey::Sets,
        WindowKey::Marks,
        WindowKey::Quests,
        WindowKey::Friends,
        WindowKey::Hunts,
        WindowKey::Sync,
        WindowKey::Enemy,
        WindowKey::Windows,
        WindowKey::Settings,
    ];

    /// The name of the window in the files of the program.
    pub fn name(self) -> &'static str {
        match self {
            WindowKey::Bag => "bag",
            WindowKey::Spells => "spells",
            WindowKey::Character => "character",
            WindowKey::Companions => "companions",
            WindowKey::Map => "map",
            WindowKey::Storage => "storage",
            WindowKey::Travel => "travel",
            WindowKey::Jobs => "jobs",
            WindowKey::Crafts => "crafts",
            WindowKey::KeyItems => "key-items",
            WindowKey::Mail => "mail",
            WindowKey::Market => "market",
            WindowKey::Sets => "sets",
            WindowKey::Marks => "marks",
            WindowKey::Quests => "quests",
            WindowKey::Friends => "friends",
            WindowKey::Hunts => "hunts",
            WindowKey::Sync => "level-sync",
            WindowKey::Enemy => "enemy",
            WindowKey::Windows => "windows",
            WindowKey::Settings => "settings",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WindowKey::Bag => "Bag",
            WindowKey::Spells => "Spells",
            WindowKey::Character => "Character",
            WindowKey::Companions => "Companions",
            WindowKey::Map => "Map",
            WindowKey::Storage => "All bags",
            WindowKey::Travel => "Travel",
            WindowKey::Jobs => "Jobs and merits",
            WindowKey::Crafts => "Recipe book",
            WindowKey::KeyItems => "Key items",
            WindowKey::Mail => "Delivery box",
            WindowKey::Market => "Auction house",
            WindowKey::Sets => "Macros and gear sets",
            WindowKey::Marks => "Marks",
            WindowKey::Quests => "Quests and missions",
            WindowKey::Friends => "Friends",
            WindowKey::Hunts => "Notorious monsters",
            WindowKey::Sync => "Level sync",
            WindowKey::Enemy => "Enemy details",
            WindowKey::Windows => "More",
            WindowKey::Settings => "Settings",
        }
    }

    fn usual_key(self) -> Option<KeyCode> {
        match self {
            WindowKey::Bag => Some(KeyCode::KeyB),
            WindowKey::Spells => Some(KeyCode::KeyP),
            WindowKey::Character => Some(KeyCode::KeyC),
            WindowKey::Companions => Some(KeyCode::KeyN),
            WindowKey::Map => Some(KeyCode::KeyM),
            WindowKey::Storage => Some(KeyCode::KeyK),
            WindowKey::Travel => Some(KeyCode::KeyT),
            WindowKey::Jobs => Some(KeyCode::KeyJ),
            WindowKey::Crafts => Some(KeyCode::KeyR),
            WindowKey::KeyItems => Some(KeyCode::KeyL),
            WindowKey::Mail => Some(KeyCode::KeyG),
            WindowKey::Market => Some(KeyCode::KeyU),
            WindowKey::Sets => Some(KeyCode::KeyY),
            WindowKey::Marks => Some(KeyCode::KeyX),
            WindowKey::Quests => Some(KeyCode::KeyQ),
            WindowKey::Friends => Some(KeyCode::KeyF),
            WindowKey::Hunts => Some(KeyCode::KeyH),
            WindowKey::Sync => None,
            WindowKey::Enemy => Some(KeyCode::KeyV),
            WindowKey::Windows => Some(KeyCode::KeyO),
            WindowKey::Settings => None,
        }
    }

    /// The top edge of the window at its first place, from the middle of the screen.
    pub fn home_top(self) -> f32 {
        -290.0
    }
}

/// A choice that is on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Switch {
    /// After the enemy is defeated, the character turns to the next enemy of the party.
    NextEnemy,
    /// The level of an enemy is before its name.
    EnemyLevels,
    /// The quests of the character are below the small map.
    QuestList,
    /// The people with a quest have a sign.
    QuestSigns,
}

impl Switch {
    pub const EACH: [Switch; 4] = [
        Switch::NextEnemy,
        Switch::EnemyLevels,
        Switch::QuestList,
        Switch::QuestSigns,
    ];

    fn name(self) -> &'static str {
        match self {
            Switch::NextEnemy => "next-enemy",
            Switch::EnemyLevels => "enemy-levels",
            Switch::QuestList => "quest-list",
            Switch::QuestSigns => "quest-signs",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Switch::NextEnemy => "Turn to the next enemy after a kill",
            Switch::EnemyLevels => "Show the level by the name of an enemy",
            Switch::QuestList => "Show your quests below the small map",
            Switch::QuestSigns => "Show signs for quests in the world and on the map",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Switch::NextEnemy => {
                "When the enemy that you attack is defeated, you attack the nearest enemy that \
                 already fights your party. It never attacks an enemy that is at peace."
            }
            Switch::EnemyLevels => {
                "The colour of the level shows how difficult the enemy is for you. An enemy with ! \
                 attacks when it notices you."
            }
            Switch::QuestList => {
                "The list has the next step of each quest and mission. You can hide one of them in \
                 the window for the quests."
            }
            Switch::QuestSigns => {
                "! is a person with a new quest. ? is the next step of a quest that you have. A \
                 grey ? needs an item that you do not have."
            }
        }
    }

    fn usual(self) -> bool {
        match self {
            Switch::NextEnemy | Switch::EnemyLevels | Switch::QuestList | Switch::QuestSigns => {
                true
            }
        }
    }
}

#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Options {
    switches: Vec<bool>,
    keys: Vec<Option<KeyCode>>,
    /// The quests that are not on the screen, by their name in [`crate::quests::QuestKey::code`].
    hidden_quests: Vec<String>,
    /// The settings window waits for the new key of a window. No key opens a window in this time.
    pub rebinding: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            switches: Switch::EACH.map(Switch::usual).to_vec(),
            keys: WindowKey::EACH.map(WindowKey::usual_key).to_vec(),
            hidden_quests: Vec::new(),
            rebinding: false,
        }
    }
}

fn place<T: PartialEq>(list: &[T], wanted: T) -> usize {
    list.iter()
        .position(|one| *one == wanted)
        .unwrap_or_default()
}

/// The keys that a window can have.
const KEYS: [(&str, KeyCode); 44] = [
    ("A", KeyCode::KeyA),
    ("B", KeyCode::KeyB),
    ("C", KeyCode::KeyC),
    ("D", KeyCode::KeyD),
    ("E", KeyCode::KeyE),
    ("F", KeyCode::KeyF),
    ("G", KeyCode::KeyG),
    ("H", KeyCode::KeyH),
    ("I", KeyCode::KeyI),
    ("J", KeyCode::KeyJ),
    ("K", KeyCode::KeyK),
    ("L", KeyCode::KeyL),
    ("M", KeyCode::KeyM),
    ("N", KeyCode::KeyN),
    ("O", KeyCode::KeyO),
    ("P", KeyCode::KeyP),
    ("Q", KeyCode::KeyQ),
    ("R", KeyCode::KeyR),
    ("S", KeyCode::KeyS),
    ("T", KeyCode::KeyT),
    ("U", KeyCode::KeyU),
    ("V", KeyCode::KeyV),
    ("W", KeyCode::KeyW),
    ("X", KeyCode::KeyX),
    ("Y", KeyCode::KeyY),
    ("Z", KeyCode::KeyZ),
    ("F7", KeyCode::F7),
    ("F8", KeyCode::F8),
    ("F9", KeyCode::F9),
    ("F11", KeyCode::F11),
    ("F12", KeyCode::F12),
    ("Home", KeyCode::Home),
    ("End", KeyCode::End),
    ("Insert", KeyCode::Insert),
    ("Delete", KeyCode::Delete),
    ("PageUp", KeyCode::PageUp),
    ("PageDown", KeyCode::PageDown),
    (",", KeyCode::Comma),
    (".", KeyCode::Period),
    (";", KeyCode::Semicolon),
    ("'", KeyCode::Quote),
    ("[", KeyCode::BracketLeft),
    ("]", KeyCode::BracketRight),
    ("\\", KeyCode::Backslash),
];

/// The keys that move the character and use a thing next to it.
const TAKEN: [KeyCode; 5] = [
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::KeyE,
];

pub fn key_label(key: Option<KeyCode>) -> &'static str {
    key.and_then(|key| KEYS.iter().find(|(_, code)| *code == key))
        .map_or(NO_KEY, |(label, _)| label)
}

/// The key of this frame that a window can have.
pub fn new_key(keys: &ButtonInput<KeyCode>) -> Option<KeyCode> {
    KEYS.iter()
        .map(|(_, code)| *code)
        .filter(|code| !TAKEN.contains(code))
        .find(|code| keys.just_pressed(*code))
}

fn parse_key(text: &str) -> Option<KeyCode> {
    KEYS.iter()
        .find(|(label, _)| *label == text)
        .map(|(_, code)| *code)
}

fn path() -> Option<std::path::PathBuf> {
    kuluu_session::config_dir::config_file(OPTIONS_FILE).ok()
}

impl Options {
    pub fn load() -> Self {
        let text = path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        Self::parse(&text)
    }

    fn parse(text: &str) -> Self {
        let mut options = Self::default();
        for line in text.lines() {
            let Some((name, value)) = line.split_once(' ') else {
                continue;
            };
            if let Some(switch) = Switch::EACH.iter().find(|one| one.name() == name) {
                options.set(*switch, value == "on");
            }
            if name == HIDDEN_QUEST {
                options.hide(value.to_string(), true);
            }
            let window = name
                .strip_prefix(KEY_PREFIX)
                .and_then(|name| WindowKey::EACH.iter().find(|one| one.name() == name));
            if let Some(window) = window {
                options.keys[place(&WindowKey::EACH, *window)] = parse_key(value);
            }
        }
        options
    }

    fn format(&self) -> String {
        let switches = Switch::EACH.iter().map(|one| {
            format!(
                "{} {}\n",
                one.name(),
                if self.on(*one) { "on" } else { "off" }
            )
        });
        let keys = WindowKey::EACH
            .iter()
            .map(|one| format!("{KEY_PREFIX}{} {}\n", one.name(), key_label(self.key(*one))));
        let quests = self
            .hidden_quests
            .iter()
            .map(|quest| format!("{HIDDEN_QUEST} {quest}\n"));
        switches.chain(keys).chain(quests).collect()
    }

    pub fn save(&self) {
        let Some(path) = path() else {
            return;
        };
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Err(error) = std::fs::write(&path, self.format()) {
            tracing::warn!(%error, "the options were not saved");
        }
    }

    pub fn on(&self, switch: Switch) -> bool {
        self.switches[place(&Switch::EACH, switch)]
    }

    pub fn set(&mut self, switch: Switch, on: bool) {
        self.switches[place(&Switch::EACH, switch)] = on;
    }

    pub fn hides(&self, quest: &str) -> bool {
        self.hidden_quests.iter().any(|one| one == quest)
    }

    pub fn hide(&mut self, quest: String, hidden: bool) {
        self.hidden_quests.retain(|one| *one != quest);
        if hidden {
            self.hidden_quests.push(quest);
        }
    }

    pub fn key(&self, window: WindowKey) -> Option<KeyCode> {
        self.keys[place(&WindowKey::EACH, window)]
    }

    /// Gives the window a key. A different window that had the key then has none.
    pub fn set_key(&mut self, window: WindowKey, key: Option<KeyCode>) {
        for old in &mut self.keys {
            if key.is_some() && *old == key {
                *old = None;
            }
        }
        self.keys[place(&WindowKey::EACH, window)] = key;
    }

    /// The label of a window with its key.
    pub fn label(&self, window: WindowKey) -> String {
        match self.key(window) {
            Some(key) => format!("{} ({})", window.label(), key_label(Some(key))),
            None => window.label().to_string(),
        }
    }
}

/// The windows that a button asked for. A window that is open closes.
#[derive(Resource, Debug, Default)]
pub struct WindowAsks(Vec<WindowKey>);

impl WindowAsks {
    pub fn ask(&mut self, window: WindowKey) {
        self.0.push(window);
    }
}

/// How a window knows that the player asked for it.
#[derive(SystemParam)]
pub struct WindowInput<'w> {
    pub keys: Res<'w, ButtonInput<KeyCode>>,
    pub options: Res<'w, Options>,
    asks: ResMut<'w, WindowAsks>,
}

impl WindowInput<'_> {
    /// The player pushed the key of the window, or clicked on a button for it.
    pub fn wants(&mut self, window: WindowKey, focus: &TextFocus) -> bool {
        let asked = self.asks.0.contains(&window);
        if asked {
            self.asks.0.retain(|one| *one != window);
        }
        let pushed = focus.world_has_keys()
            && !self.options.rebinding
            && self
                .options
                .key(window)
                .is_some_and(|key| self.keys.just_pressed(key));
        asked || pushed
    }

    /// The player pushed Escape to close a window.
    pub fn escapes(&self, focus: &TextFocus) -> bool {
        focus.world_has_keys() && !self.options.rebinding && self.keys.just_pressed(KeyCode::Escape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_are_the_same_after_the_file() {
        let mut options = Options::default();
        options.set(Switch::NextEnemy, false);
        options.set_key(WindowKey::Spells, Some(KeyCode::KeyK));
        options.set_key(WindowKey::Map, None);
        options.hide("quest 3 5".to_string(), true);
        assert_eq!(Options::parse(&options.format()), options);
        assert_eq!(Options::parse("a line\nkey-none K\n"), Options::default());
    }

    #[test]
    fn a_key_belongs_to_one_window() {
        let mut options = Options::default();
        options.set_key(WindowKey::Settings, Some(KeyCode::KeyM));
        assert_eq!(options.key(WindowKey::Settings), Some(KeyCode::KeyM));
        assert_eq!(options.key(WindowKey::Map), None);
        assert_eq!(options.label(WindowKey::Settings), "Settings (M)");
        assert_eq!(options.label(WindowKey::Map), "Map");
    }

    #[test]
    fn each_key_has_a_name_of_its_own() {
        for (label, code) in KEYS {
            assert_eq!(parse_key(label), Some(code));
        }
    }
}
