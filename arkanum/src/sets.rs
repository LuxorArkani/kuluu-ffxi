//! Macros and gear sets. Tier: client-only.
//!
//! A macro is some command lines that run one after the other, and a line "/wait 2" waits. A gear
//! set is what a character wears. "/macro name" and "/gear name" use them, so that both can be on
//! the action bar and in a macro. They are in a file of the program, and each character has its own
//! gear sets.

use std::collections::{BTreeMap, VecDeque};

use bevy::prelude::*;
use ffxi_proto::map::container::{is_wardrobe, LOC_INVENTORY};
use kuluu_render::hud::action_bar::{SLOT_COUNT, SLOT_KEYS};
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{InventoryItem, SceneSnapshot};
use serde::{Deserialize, Serialize};

use crate::chat::Commander;
use crate::options::WindowKey;
use crate::panel::{Asks, Game, Line, Pane, Panel, View, Width};
use crate::texts::item_name;
use crate::ui::palette;

const FILE: &str = "arkanum-sets.json";
pub const MACRO_PREFIX: &str = "/macro ";
pub const GEAR_PREFIX: &str = "/gear ";
const WAIT_PREFIX: &str = "/wait";
const USUAL_WAIT_SECS: f64 = 1.0;
const MACRO_LINES: usize = 8;
const GEAR_SLOTS: usize = 16;
const SLOT_NAMES: [&str; GEAR_SLOTS] = [
    "Main",
    "Sub",
    "Ranged",
    "Ammo",
    "Head",
    "Body",
    "Hands",
    "Legs",
    "Feet",
    "Neck",
    "Waist",
    "Left ear",
    "Right ear",
    "Left ring",
    "Right ring",
    "Back",
];

const WINDOW_WIDTH_PX: f32 = 700.0;
const LIST_WIDTH_PX: f32 = 210.0;
const DETAIL_WIDTH_PX: f32 = 452.0;
const LINES: usize = 16;
const SLOT_CHARS: usize = 11;
const NAME_FIELD_CHARS: usize = 24;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Macro {
    name: String,
    lines: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct GearSet {
    name: String,
    /// The item of each slot, or nothing.
    items: [Option<u16>; GEAR_SLOTS],
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Store {
    macros: Vec<Macro>,
    /// The gear sets by the name of the character.
    gear: BTreeMap<String, Vec<GearSet>>,
}

impl Store {
    fn path() -> Option<std::path::PathBuf> {
        kuluu_session::config_dir::config_file(FILE).ok()
    }

    fn load() -> Self {
        Self::path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        let done = serde_json::to_vec_pretty(self)
            .map_err(std::io::Error::other)
            .and_then(|bytes| std::fs::write(path, bytes));
        if let Err(error) = done {
            tracing::warn!(%error, "the macros were not saved");
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Tab {
    #[default]
    Macros,
    Gear,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Open(Tab),
    Pick(usize),
    New,
    Name,
    Line(usize),
    Use,
    /// Puts what the character wears now in the set.
    Keep,
    Delete,
    /// Shows the slots of the action bar.
    Bar,
    Slot(usize),
}

#[derive(Resource, Debug)]
pub struct SetsUi {
    open: bool,
    tab: Tab,
    picked: usize,
    choose_slot: bool,
    store: Store,
}

impl Default for SetsUi {
    fn default() -> Self {
        Self {
            open: false,
            tab: Tab::default(),
            picked: 0,
            choose_slot: false,
            store: Store::load(),
        }
    }
}

/// The lines that still have to run.
#[derive(Resource, Debug, Default)]
pub struct MacroRun {
    /// What a command line asked for.
    pub ask: Option<String>,
    lines: VecDeque<String>,
    next_at: f64,
}

fn character(snap: &SceneSnapshot) -> String {
    snap.char_name.clone().unwrap_or_default()
}

/// A name that no other set has.
fn new_name<'a>(word: &str, taken: impl Iterator<Item = &'a str> + Clone) -> String {
    (1..)
        .map(|number| format!("{word} {number}"))
        .find(|name| !taken.clone().any(|other| other == name))
        .unwrap_or_default()
}

/// The seconds of a line such as "/wait 2".
fn wait_of(line: &str) -> Option<f64> {
    let rest = line.trim().strip_prefix(WAIT_PREFIX)?;
    Some(rest.trim().parse().unwrap_or(USUAL_WAIT_SECS))
}

/// The commands that put a gear set on. The second part is the items that the character does not
/// have.
fn wear(snap: &SceneSnapshot, set: &GearSet) -> (Vec<AgentCommand>, Vec<u16>) {
    let bags: Vec<&InventoryItem> = snap
        .containers
        .iter()
        .flat_map(|bag| bag.items.iter())
        .filter(|item| item.container == LOC_INVENTORY || is_wardrobe(item.container))
        .collect();
    let mut commands = Vec::new();
    let mut missing = Vec::new();
    let mut used: Vec<(u8, u8)> = Vec::new();
    for (slot, wanted) in set.items.iter().enumerate() {
        if snap.equipped[slot] == *wanted {
            continue;
        }
        let equip_slot = slot as u8;
        let Some(wanted) = *wanted else {
            // The server takes the equipment off when the bag slot is zero.
            commands.push(AgentCommand::Equip {
                container: LOC_INVENTORY,
                container_index: 0,
                equip_slot,
            });
            continue;
        };
        let item = bags
            .iter()
            .filter(|item| item.item_no == wanted)
            .filter(|item| !used.contains(&(item.container, item.index)))
            .min_by_key(|item| item.locked);
        match item {
            Some(item) => {
                used.push((item.container, item.index));
                commands.push(AgentCommand::Equip {
                    container: item.container,
                    container_index: item.index,
                    equip_slot,
                });
            }
            None => missing.push(wanted),
        }
    }
    (commands, missing)
}

impl SetsUi {
    fn gear(&self, snap: &SceneSnapshot) -> &[GearSet] {
        self.store
            .gear
            .get(&character(snap))
            .map_or(&[], Vec::as_slice)
    }

    fn names(&self, snap: &SceneSnapshot) -> Vec<String> {
        match self.tab {
            Tab::Macros => self
                .store
                .macros
                .iter()
                .map(|one| one.name.clone())
                .collect(),
            Tab::Gear => self.gear(snap).iter().map(|one| one.name.clone()).collect(),
        }
    }

    /// The command line of the picked one.
    fn line(&self, snap: &SceneSnapshot) -> Option<String> {
        let name = self.names(snap).get(self.picked)?.clone();
        Some(match self.tab {
            Tab::Macros => format!("{MACRO_PREFIX}{name}"),
            Tab::Gear => format!("{GEAR_PREFIX}{name}"),
        })
    }

    fn detail(&self, snap: &SceneSnapshot) -> Vec<Line<Act>> {
        let Some(name) = self.names(snap).get(self.picked).cloned() else {
            return vec![Line::note(match self.tab {
                Tab::Macros => "A macro runs some commands with one click.",
                Tab::Gear => "A gear set keeps what you wear, to put it on with one click.",
            })];
        };
        let mut lines = vec![Line::new().tinted("Name", palette::MUTED).field(
            Act::Name,
            &name,
            "Name",
            Width::Chars(NAME_FIELD_CHARS),
        )];
        if self.tab == Tab::Macros {
            let own = &self.store.macros[self.picked].lines;
            for line in 0..MACRO_LINES {
                lines.push(Line::new().field(
                    Act::Line(line),
                    own.get(line).map_or("", String::as_str),
                    "",
                    Width::Rest,
                ));
            }
            return lines;
        }
        let set = &self.gear(snap)[self.picked];
        for (slot, item) in set.items.iter().enumerate() {
            let line = Line::new().wide(SLOT_NAMES[slot], palette::MUTED, Width::Chars(SLOT_CHARS));
            lines.push(match item {
                Some(item) => line.item(*item).text(item_name(*item)),
                None => line,
            });
        }
        lines
    }

    fn rename(&mut self, snap: &SceneSnapshot, name: String) {
        let picked = self.picked;
        match self.tab {
            Tab::Macros => {
                if let Some(one) = self.store.macros.get_mut(picked) {
                    one.name = name;
                }
            }
            Tab::Gear => {
                let sets = self.store.gear.entry(character(snap)).or_default();
                if let Some(one) = sets.get_mut(picked) {
                    one.name = name;
                }
            }
        }
    }
}

impl Panel for SetsUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Sets;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.choose_slot = false;
        if !open {
            self.store.save();
        }
    }

    fn view(&self, game: &Game) -> View<Act> {
        let snap = game.snap();
        let mut view = View::new("Macros and gear sets");
        view.tabs = [(Tab::Macros, "Macros"), (Tab::Gear, "Gear sets")]
            .map(|(tab, name)| (name.to_string(), Act::Open(tab), tab == self.tab))
            .to_vec();
        let names = self.names(snap);
        let mut list: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(place, name)| {
                Line::new()
                    .text(name)
                    .on_click(Act::Pick(place))
                    .picked(place == self.picked)
            })
            .collect();
        list.push(Line::new().button("New", Act::New));
        view.panes = vec![
            Pane::new(LIST_WIDTH_PX, LINES, list),
            Pane::new(DETAIL_WIDTH_PX, LINES, self.detail(snap)).about(self.picked as u64),
        ];
        if self.picked < names.len() {
            view.foot = vec![if self.choose_slot {
                (0..SLOT_COUNT).fold(Line::new().tinted("Slot", palette::MUTED), |line, slot| {
                    line.button(SLOT_KEYS[slot].1, Act::Slot(slot))
                })
            } else {
                let is_gear = self.tab == Tab::Gear;
                Line::new()
                    .button(if is_gear { "Wear it" } else { "Run it" }, Act::Use)
                    .button_if(is_gear, "Keep what I wear now", Act::Keep)
                    .button("Put it on the bar", Act::Bar)
                    .button("Delete", Act::Delete)
            }];
        }
        view.hint = match self.tab {
            Tab::Macros => {
                "Each line is a command, as in the chat. /wait 2 waits for 2 seconds, and /gear \
                 with a name puts a gear set on."
            }
            Tab::Gear => "The equipment must be in your inventory or in a wardrobe.",
        }
        .to_string();
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        let snap = game.snap();
        let sets = self.store.gear.entry(character(snap)).or_default();
        match act {
            Act::Open(tab) => {
                self.tab = tab;
                self.picked = 0;
                self.choose_slot = false;
            }
            Act::Pick(place) => {
                self.picked = place;
                self.choose_slot = false;
            }
            Act::New if self.tab == Tab::Macros => {
                let name = new_name(
                    "Macro",
                    self.store.macros.iter().map(|one| one.name.as_str()),
                );
                self.picked = self.store.macros.len();
                self.store.macros.push(Macro {
                    name,
                    lines: Vec::new(),
                });
            }
            Act::New => {
                let name = new_name("Set", sets.iter().map(|one| one.name.as_str()));
                self.picked = sets.len();
                sets.push(GearSet {
                    name,
                    items: snap.equipped,
                });
            }
            Act::Name | Act::Line(_) => {}
            Act::Use => asks.run.extend(self.line(snap)),
            Act::Keep => {
                if let Some(set) = sets.get_mut(self.picked) {
                    set.items = snap.equipped;
                }
            }
            Act::Delete => {
                if self.tab == Tab::Macros {
                    self.store.macros.remove(self.picked);
                } else {
                    sets.remove(self.picked);
                }
                self.picked = self.picked.saturating_sub(1);
            }
            Act::Bar => self.choose_slot = true,
            Act::Slot(slot) => {
                asks.bar = self.line(snap).map(|line| (slot, line));
                self.choose_slot = false;
            }
        }
        self.store.save();
    }

    fn typed(&mut self, field: Act, text: String, game: &Game, _asks: &mut Asks) {
        match field {
            Act::Line(line) => {
                if let Some(one) = self.store.macros.get_mut(self.picked) {
                    one.lines.resize(MACRO_LINES, String::new());
                    one.lines[line] = text;
                }
            }
            _ => self.rename(game.snap(), text),
        }
    }
}

/// Runs the macros and puts the gear sets on.
pub fn run_sets_system(time: Res<Time<Real>>, sets: Res<SetsUi>, mut commander: Commander) {
    let now = time.elapsed_secs_f64();
    if let Some(ask) = commander.macros.ask.take() {
        if let Some(name) = ask.strip_prefix(GEAR_PREFIX) {
            let snap = &commander.scene.snapshot;
            let set = sets
                .gear(snap)
                .iter()
                .find(|set| set.name.eq_ignore_ascii_case(name.trim()));
            let (commands, missing) = set.map(|set| wear(snap, set)).unwrap_or_default();
            if set.is_none() {
                commander.system_line(format!("There is no gear set {name}."));
            }
            for command in commands {
                commander.command(command);
            }
            if !missing.is_empty() {
                let names: Vec<_> = missing.into_iter().map(item_name).collect();
                commander.system_line(format!("You do not have: {}.", names.join(", ")));
            }
        } else if let Some(name) = ask.strip_prefix(MACRO_PREFIX) {
            let found = sets
                .store
                .macros
                .iter()
                .find(|one| one.name.eq_ignore_ascii_case(name.trim()));
            match found {
                Some(one) => {
                    commander.macros.lines = one
                        .lines
                        .iter()
                        .map(|line| line.trim().to_string())
                        .filter(|line| !line.is_empty() && !line.starts_with(MACRO_PREFIX))
                        .collect();
                    commander.macros.next_at = now;
                }
                None => commander.system_line(format!("There is no macro {name}.")),
            }
        }
    }
    while now >= commander.macros.next_at && commander.macros.ask.is_none() {
        let Some(line) = commander.macros.lines.pop_front() else {
            return;
        };
        match wait_of(&line) {
            Some(seconds) => commander.macros.next_at = now + seconds,
            None => commander.run(&line),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_line_has_its_seconds() {
        assert_eq!(wait_of("/wait 2"), Some(2.0));
        assert_eq!(wait_of("/wait"), Some(USUAL_WAIT_SECS));
        assert_eq!(wait_of("/magic Cure <me>"), None);
    }

    #[test]
    fn a_new_set_has_a_name_that_no_other_set_has() {
        let taken = ["Set 1", "Set 2"];
        assert_eq!(new_name("Set", taken.iter().copied()), "Set 3");
        assert_eq!(new_name("Set", taken[1..].iter().copied()), "Set 1");
    }

    fn held(index: u8, item_no: u16) -> InventoryItem {
        InventoryItem {
            container: LOC_INVENTORY,
            index,
            item_no,
            quantity: 1,
            locked: false,
            unselectable: false,
            charges_remaining: None,
            next_use_vana_ts: None,
            use_delay_end_vana_ts: None,
            ready: None,
        }
    }

    #[test]
    fn a_set_puts_two_equal_rings_on_and_takes_the_rest_off() {
        let mut snap = SceneSnapshot::default();
        snap.containers = vec![kuluu_snapshot::ContainerView {
            id: LOC_INVENTORY,
            capacity: 30,
            items: vec![held(3, 500), held(4, 500)],
        }];
        snap.equipped[0] = Some(77);
        let mut set = GearSet::default();
        set.items[13] = Some(500);
        set.items[14] = Some(500);
        set.items[15] = Some(9);
        let (commands, missing) = wear(&snap, &set);
        assert_eq!(missing, [9]);
        let places: Vec<_> = commands
            .iter()
            .map(|command| match command {
                AgentCommand::Equip {
                    container_index,
                    equip_slot,
                    ..
                } => (*equip_slot, *container_index),
                _ => unreachable!("only equipment commands"),
            })
            .collect();
        assert_eq!(places, [(0, 0), (13, 3), (14, 4)]);
    }
}
