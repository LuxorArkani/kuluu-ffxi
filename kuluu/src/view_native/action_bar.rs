//! The client side of the action bar: one bar for each character and main job,
//! kept in `actionbars.json`, and the command line a used slot sends.
//! Tier: client-only.

use std::collections::BTreeMap;
use std::path::PathBuf;

use bevy::prelude::*;
use ffxi_vocab::valid_target::TargetFlags;
use kuluu_render::hud::action_bar::{held_item, ActionBar, ActionBarUse, SlotAction, SLOT_COUNT};
use kuluu_render::{SceneState, Target};
use kuluu_snapshot::EntityKind;

const FILE_NAME: &str = "actionbars.json";

const SELF_TOKEN: &str = "<me>";
const TARGET_TOKEN: &str = "<t>";

/// Command lines that wait for the chat system to run them, as if the player typed each one.
#[derive(Resource, Debug, Default)]
pub struct QueuedCommandLines(pub Vec<String>);

type Bars = BTreeMap<String, Vec<Option<SlotAction>>>;

fn default_path() -> Option<PathBuf> {
    kuluu_session::config_dir::config_file(FILE_NAME).ok()
}

/// A file that is absent or does not parse gives no bars: each bar then starts empty.
fn load() -> Bars {
    default_path()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<Bars>(&bytes).ok())
        .unwrap_or_default()
}

fn save(bars: &Bars) -> std::io::Result<()> {
    let Some(path) = default_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(bars).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, &path)
}

#[derive(Resource, Default)]
struct BarStore {
    bars: Bars,
    /// The character and job of the bar on screen.
    key: Option<String>,
}

fn bar_key(snap: &kuluu_snapshot::SceneSnapshot) -> Option<String> {
    let name = snap.char_name.as_deref()?;
    let me = kuluu_render::snapshot::resolve_self(&snap.party, snap.self_char_id)?;
    let job = ffxi_vocab::job_names::abbrev(u16::from(me.main_job))?;
    Some(format!("{name}/{job}"))
}

fn slots_from(stored: Option<&Vec<Option<SlotAction>>>) -> [Option<SlotAction>; SLOT_COUNT] {
    let mut slots: [Option<SlotAction>; SLOT_COUNT] = Default::default();
    for (slot, action) in slots.iter_mut().zip(stored.into_iter().flatten()) {
        slot.clone_from(action);
    }
    slots
}

/// Shows the bar of the character and job, and writes a bar to the file when the player changes it.
fn sync_action_bar(
    state: Res<SceneState>,
    mut store: ResMut<BarStore>,
    mut bar: ResMut<ActionBar>,
) {
    let key = bar_key(&state.snapshot);
    if key != store.key {
        let slots = slots_from(key.as_ref().and_then(|key| store.bars.get(key)));
        store.key = key;
        if bar.slots != slots {
            bar.slots = slots;
        }
        return;
    }
    if !bar.is_changed() {
        return;
    }
    let Some(key) = store.key.clone() else {
        return;
    };
    let now = bar.slots.to_vec();
    if store.bars.get(&key) == Some(&now) {
        return;
    }
    store.bars.insert(key, now);
    if let Err(e) = save(&store.bars) {
        tracing::warn!(error = %e, "action bar save failed");
    }
}

/// Where an action goes when the player gives no target. An action that can help a player goes to
/// the player that is the target, or to the character. Each other action goes to the target.
///
/// A spell such as Cure can also go to an enemy. From the bar it does not: with an enemy as the
/// target it goes to the character.
fn target_token(flags: Option<TargetFlags>, target: Option<EntityKind>) -> &'static str {
    let Some(flags) = flags else {
        return TARGET_TOKEN;
    };
    let on_player = matches!(target, Some(EntityKind::Pc));
    let on_self = flags.contains(TargetFlags::SELF);
    let helps_players = flags.contains(TargetFlags::PLAYER_PARTY)
        || flags.contains(TargetFlags::PLAYER_ALLIANCE)
        || flags.contains(TargetFlags::PLAYER);
    if helps_players {
        if on_player || !on_self {
            TARGET_TOKEN
        } else {
            SELF_TOKEN
        }
    } else if on_self && !flags.can_target_enemy() {
        SELF_TOKEN
    } else {
        TARGET_TOKEN
    }
}

/// The command line of a slot. The long command names work with and without the alias table of
/// the install.
pub fn command_line(
    action: &SlotAction,
    snap: &kuluu_snapshot::SceneSnapshot,
    target: Option<EntityKind>,
) -> Result<String, String> {
    match action {
        SlotAction::Spell(id) => {
            let token = target_token(ffxi_vocab::valid_target::spell(*id), target);
            Ok(format!("/magic {id} {token}"))
        }
        SlotAction::Ability(id) => {
            let token = target_token(ffxi_vocab::valid_target::ability(*id), target);
            Ok(format!("/jobability {id} {token}"))
        }
        SlotAction::WeaponSkill(id) => Ok(format!("/weaponskill {id} {TARGET_TOKEN}")),
        SlotAction::Item(id) => {
            let item = held_item(snap, *id)
                .ok_or_else(|| format!("{} is not in a bag.", action.label()))?;
            Ok(format!(
                "/item {} {} {id} {SELF_TOKEN}",
                item.container, item.index
            ))
        }
        SlotAction::Command(line) => Ok(line.clone()),
    }
}

/// The command line of a slot with the focus target as its target. The id of the entity goes in
/// the line: the command path takes an id where it takes a target token.
pub fn focus_command_line(action: &SlotAction, focus: u32) -> Result<String, String> {
    match action {
        SlotAction::Spell(id) => Ok(format!("/magic {id} {focus}")),
        SlotAction::Ability(id) => Ok(format!("/jobability {id} {focus}")),
        SlotAction::WeaponSkill(id) => Ok(format!("/weaponskill {id} {focus}")),
        SlotAction::Item(_) | SlotAction::Command(_) => {
            Err(format!("{} does not take a focus target.", action.label()))
        }
    }
}

fn action_bar_use_system(
    mut uses: MessageReader<ActionBarUse>,
    bar: Res<ActionBar>,
    target: Res<Target>,
    focus: Res<kuluu_render::hud::party_window::FocusTarget>,
    mut state: ResMut<SceneState>,
    mut queue: ResMut<QueuedCommandLines>,
) {
    for used in uses.read() {
        let Some(action) = bar.slots.get(used.slot).and_then(Option::as_ref) else {
            continue;
        };
        if used.focus {
            let line = match focus.id {
                Some(id) => focus_command_line(action, id),
                None => Err("No focus target.".to_string()),
            };
            match line {
                Ok(line) => queue.0.push(line),
                Err(notice) => super::text_input::push_system_chat_line(&mut state, notice),
            }
            continue;
        }
        let kind = target.id.and_then(|id| {
            state
                .snapshot
                .entities
                .iter()
                .find(|entity| entity.id == id)
                .map(|entity| entity.kind)
        });
        match command_line(action, &state.snapshot, kind) {
            Ok(line) => queue.0.push(line),
            Err(notice) => super::text_input::push_system_chat_line(&mut state, notice),
        }
    }
}

/// The bars of the file and their sync with `ActionBar`, for a host that has its own bar.
pub fn register_store(app: &mut App) {
    app.insert_resource(BarStore {
        bars: load(),
        key: None,
    })
    .add_systems(Update, sync_action_bar);
}

pub fn register(app: &mut App) {
    app.insert_resource(BarStore {
        bars: load(),
        key: None,
    })
    .init_resource::<QueuedCommandLines>()
    .add_systems(
        Update,
        (
            action_bar_use_system
                .after(kuluu_render::hud::action_bar::action_bar_pointer_system)
                .after(kuluu_render::hud::action_bar::action_bar_key_system),
            sync_action_bar.after(kuluu_render::hud::action_bar::action_bar_picker_pointer_system),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROVOKE: u16 = 35;
    const MIGHTY_STRIKES: u16 = 16;
    const CURE: u16 = 1;

    fn snap() -> kuluu_snapshot::SceneSnapshot {
        kuluu_snapshot::SceneSnapshot::default()
    }

    #[test]
    fn a_harmful_ability_goes_to_the_target() {
        let line = command_line(
            &SlotAction::Ability(PROVOKE),
            &snap(),
            Some(EntityKind::Mob),
        );
        assert_eq!(line.unwrap(), "/jobability 35 <t>");
    }

    #[test]
    fn a_self_ability_goes_to_the_character() {
        let line = command_line(
            &SlotAction::Ability(MIGHTY_STRIKES),
            &snap(),
            Some(EntityKind::Mob),
        );
        assert_eq!(line.unwrap(), "/jobability 16 <me>");
    }

    #[test]
    fn a_helpful_spell_goes_to_the_character_when_the_target_is_an_enemy() {
        let on_enemy = command_line(&SlotAction::Spell(CURE), &snap(), Some(EntityKind::Mob));
        assert_eq!(on_enemy.unwrap(), "/magic 1 <me>");
        let on_nothing = command_line(&SlotAction::Spell(CURE), &snap(), None);
        assert_eq!(on_nothing.unwrap(), "/magic 1 <me>");
    }

    #[test]
    fn a_helpful_spell_goes_to_a_player_that_is_the_target() {
        let line = command_line(&SlotAction::Spell(CURE), &snap(), Some(EntityKind::Pc));
        assert_eq!(line.unwrap(), "/magic 1 <t>");
    }

    #[test]
    fn a_focus_cast_names_the_focus_by_its_id() {
        let line = focus_command_line(&SlotAction::Spell(CURE), 16_777_300);
        assert_eq!(line.unwrap(), "/magic 1 16777300");
        assert!(focus_command_line(&SlotAction::Command("/heal".into()), 1).is_err());
    }

    #[test]
    fn an_item_that_is_not_in_a_bag_gives_a_notice() {
        assert!(command_line(&SlotAction::Item(4112), &snap(), None).is_err());
    }

    #[test]
    fn a_stored_bar_fills_the_slots_in_order() {
        let stored = vec![None, Some(SlotAction::Ability(PROVOKE))];
        let slots = slots_from(Some(&stored));
        assert_eq!(slots[1], Some(SlotAction::Ability(PROVOKE)));
        assert!(slots[0].is_none() && slots[2].is_none());
    }
}
