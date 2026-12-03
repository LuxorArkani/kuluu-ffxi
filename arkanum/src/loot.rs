//! The treasure pool: the items that the party can get. Tier: enhanced.
//!
//! The window shows while the pool has an item. The buttons of a row are for each character of
//! the player that is in the world:
//!
//! - With companions and no different player in the pool, there is one button for each character.
//!   The click gives the item to that character.
//! - With a different player, each character has a button for a lot and a button to pass. After
//!   the answer, the first button shows the answer.
//! - With no companion, the buttons send the packets of the game, so a server with no module
//!   does them.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::action_bar::{SlotIcon, SlotIconLoader};
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::companion::{CompanionRequest, LootAction};
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{SceneSnapshot, TreasurePoolSlot};

use crate::targeting::Notice;
use crate::ui::{palette, Movable, UiBlock, UnderPointer};

/// The pool of the server has this many slots.
const POOL_ROWS: usize = 10;
/// A party has six members, and each one can be a character of the player.
const MAX_OWN: usize = 6;
/// The ids of the characters are below this. A trust has a higher id, and gets no treasure.
const FIRST_WORLD_ID: u32 = 0x0100_0000;
const WINDOW_WIDTH_PX: f32 = 330.0;
const WINDOW_RIGHT_PX: f32 = 16.0;
const WINDOW_TOP_PX: f32 = 270.0;
const WINDOW_PAD_PX: f32 = 8.0;
const WINDOW_GAP_PX: f32 = 4.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 6.0;
const TITLE_FONT_PX: f32 = 14.0;
const NAME_FONT_PX: f32 = 13.0;
const NOTE_FONT_PX: f32 = 11.0;
const ICON_PX: f32 = 26.0;
const ROW_GAP_PX: f32 = 6.0;
const ROW_PAD_PX: f32 = 3.0;
const BUTTON_PAD_X_PX: f32 = 8.0;
const BUTTON_PAD_Y_PX: f32 = 3.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(0.71, 0.64, 0.48, 0.35);
const BUTTON_GAP_PX: f32 = 4.0;
const NOT_HERE: &str = "That character is not with you.";
const NO_ITEM: &str = "That item is gone.";
const NO_ROOM: &str = "The bag of that character is full.";
const HAS_ONE: &str = "The character has that item and can have only one.";
const SHARED: &str = "A different player shares this treasure. Cast a lot.";
const ANSWERED: &str = "The character answered before.";

#[derive(Component)]
pub struct LootWindow;

#[derive(Component)]
pub struct LootRow(usize);

#[derive(Component)]
pub struct LootIcon(usize);

#[derive(Component)]
pub struct LootName(usize);

#[derive(Component)]
pub struct LootNote(usize);

/// One button: the row, the place of the character in the list of the player, then true for the
/// button to pass.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LootButton {
    row: usize,
    place: usize,
    pass: bool,
}

#[derive(Component)]
pub struct LootLabel(LootButton);

/// The two buttons of one character: the row, then the place of the character. They stay together
/// when the buttons of the row go on a new line.
#[derive(Component)]
pub struct LootPair(usize, usize);

pub fn spawn_loot(mut commands: Commands) {
    let home = Vec2::new(-(WINDOW_WIDTH_PX + WINDOW_RIGHT_PX), WINDOW_TOP_PX);
    commands
        .spawn((
            LootWindow,
            UiBlock,
            Movable::at("loot", home),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(100.0),
                top: Val::Px(0.0),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                width: Val::Px(WINDOW_WIDTH_PX),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(WINDOW_GAP_PX),
                padding: UiRect::all(Val::Px(WINDOW_PAD_PX)),
                border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(WINDOW_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::PANEL),
            BorderColor::all(palette::EDGE),
        ))
        .with_children(|window| {
            window.spawn((
                Text::new("Treasure"),
                text_font(TITLE_FONT_PX),
                TextColor(palette::NOTICE),
                Pickable::IGNORE,
            ));
            for row in 0..POOL_ROWS {
                window
                    .spawn((
                        LootRow(row),
                        Node {
                            display: Display::None,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(ROW_GAP_PX),
                            padding: UiRect::all(Val::Px(ROW_PAD_PX)),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|line| {
                        line.spawn((
                            LootIcon(row),
                            ImageNode::default(),
                            Node {
                                width: Val::Px(ICON_PX),
                                height: Val::Px(ICON_PX),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                        line.spawn((
                            Node {
                                flex_direction: FlexDirection::Column,
                                flex_grow: 1.0,
                                flex_basis: Val::Px(0.0),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|texts| {
                            texts.spawn((
                                LootName(row),
                                Text::new(""),
                                text_font(NAME_FONT_PX),
                                TextColor(palette::TEXT),
                                Pickable::IGNORE,
                            ));
                            texts.spawn((
                                LootNote(row),
                                Text::new(""),
                                text_font(NOTE_FONT_PX),
                                TextColor(palette::MUTED),
                                Pickable::IGNORE,
                            ));
                            spawn_buttons(texts, row);
                        });
                    });
            }
        });
}

fn spawn_buttons(texts: &mut ChildSpawnerCommands, row: usize) {
    texts
        .spawn((
            Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(BUTTON_GAP_PX),
                row_gap: Val::Px(BUTTON_GAP_PX),
                margin: UiRect::top(Val::Px(BUTTON_GAP_PX)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|strip| {
            for place in 0..MAX_OWN {
                strip
                    .spawn((
                        LootPair(row, place),
                        Node {
                            display: Display::None,
                            column_gap: Val::Px(BUTTON_GAP_PX),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|pair| spawn_pair(pair, row, place));
            }
        });
}

fn spawn_pair(pair: &mut ChildSpawnerCommands, row: usize, place: usize) {
    for pass in [false, true] {
        let button = LootButton { row, place, pass };
        pair.spawn((
            button,
            Node {
                display: Display::None,
                padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(BUTTON_IDLE),
        ))
        .with_children(|body| {
            body.spawn((
                LootLabel(button),
                Text::new(""),
                text_font(NAME_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
        });
    }
}

fn item_line(slot: &TreasurePoolSlot) -> String {
    let name = if slot.item_name.is_empty() {
        format!("Item {}", slot.item_id)
    } else {
        slot.item_name.clone()
    };
    if slot.count > 1 {
        format!("{name} x{}", slot.count)
    } else {
        name
    }
}

/// The small line of a row: the best lot, or the enemy that had the item.
fn note_line(slot: &TreasurePoolSlot) -> String {
    match &slot.winner {
        Some(name) if !name.is_empty() && slot.winner_lot > 0 => {
            format!("Best: {name} {}", slot.winner_lot)
        }
        _ if slot.dropper.is_empty() => String::new(),
        _ => format!("From {}", slot.dropper),
    }
}

/// How the player gets an item of the pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// The character of the player only, with the packets of the game.
    Alone,
    /// The player gives the item to one of the characters.
    Assign,
    /// Each character casts a lot or passes.
    Lots,
}

/// The characters of the player that can answer, with their names. The order is that of the
/// account, so a button stays in its place at a change of control.
fn own_team(snap: &SceneSnapshot) -> Vec<(u32, String)> {
    let Some(own) = snap.self_char_id else {
        return Vec::new();
    };
    let team: Vec<(u32, String)> = snap
        .companions
        .roster
        .iter()
        .filter(|entry| entry.char_id == own || entry.with_you)
        .map(|entry| (entry.char_id, entry.name.clone()))
        .take(MAX_OWN)
        .collect();
    if team.iter().any(|(id, _)| *id == own) {
        team
    } else {
        vec![(own, String::new())]
    }
}

/// `shared` is true when the server said that a different player shares the pool.
fn way(snap: &SceneSnapshot, team: &[(u32, String)], shared: bool) -> Way {
    if team.len() < 2 {
        return Way::Alone;
    }
    let stranger = snap.party.iter().any(|member| {
        // The server gives area 0 for a member that is in the area of the character.
        let here = member.zone_no == 0 || Some(member.zone_no) == snap.zone_id;
        here && member.id < FIRST_WORLD_ID && !team.iter().any(|(id, _)| *id == member.id)
    });
    if shared || stranger {
        Way::Lots
    } else {
        Way::Assign
    }
}

/// What a button says, and what its click sends. A label with no command shows an answer.
fn press(
    way: Way,
    team: &[(u32, String)],
    slot: &TreasurePoolSlot,
    place: usize,
    pass: bool,
) -> Option<(String, Option<AgentCommand>)> {
    let (char_id, name) = team.get(place)?;
    let request = |action| {
        Some(AgentCommand::Companion {
            request: CompanionRequest::Loot {
                char_id: *char_id,
                action,
                slot: slot.slot,
            },
        })
    };
    if way == Way::Assign {
        return (!pass).then(|| (format!("To {name}"), request(LootAction::Assign)));
    }
    let answer = slot.answers.iter().find(|one| one.char_id == *char_id);
    let who = if way == Way::Alone { "You" } else { name };
    match answer {
        Some(_) if pass => None,
        Some(answer) if answer.lot == 0 => Some((format!("{who}: passed"), None)),
        Some(answer) => Some((format!("{who}: {}", answer.lot), None)),
        None => Some(match (way, pass) {
            (Way::Alone, false) => (
                "Lot".to_string(),
                Some(AgentCommand::TreasureLot { slot: slot.slot }),
            ),
            (Way::Alone, true) => (
                "Pass".to_string(),
                Some(AgentCommand::TreasurePass { slot: slot.slot }),
            ),
            (_, false) => (format!("{name}: lot"), request(LootAction::Lot)),
            (_, true) => ("Pass".to_string(), request(LootAction::Pass)),
        }),
    }
}

const CAUSE_SHARED: u8 = 5;

fn refusal(cause: u8) -> Option<&'static str> {
    match cause {
        0 => None,
        1 => Some(NOT_HERE),
        2 => Some(NO_ITEM),
        3 => Some(NO_ROOM),
        4 => Some(HAS_ONE),
        CAUSE_SHARED => Some(SHARED),
        _ => Some(ANSWERED),
    }
}

/// True when the server said that a different player, who is not in the party, shares the pool.
/// It is true until the pool is empty.
#[derive(Resource, Debug, Default)]
pub struct SharedPool(bool);

#[allow(clippy::too_many_arguments)]
pub fn loot_input_system(
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    time: Res<Time<Real>>,
    cmd_tx: Option<Res<CommandTx>>,
    buttons: Query<&LootButton>,
    mut shared: ResMut<SharedPool>,
    mut notice: ResMut<Notice>,
    mut answers: Local<u32>,
) {
    let snap = &scene.snapshot;
    if snap.treasure_pool.is_empty() && shared.0 {
        shared.0 = false;
    }
    if *answers != snap.companions.loots {
        *answers = snap.companions.loots;
        let cause = snap.companions.loot_cause;
        if cause == CAUSE_SHARED {
            shared.0 = true;
        }
        if let Some(reason) = refusal(cause) {
            notice.show(reason.to_string(), time.elapsed_secs_f64());
        }
    }
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let (true, Some(cmd_tx)) = (clicked, cmd_tx) else {
        return;
    };
    let Some(button) = under.0.iter().find_map(|entity| buttons.get(*entity).ok()) else {
        return;
    };
    let Some(slot) = snap.treasure_pool.get(button.row) else {
        return;
    };
    let team = own_team(snap);
    let now = way(snap, &team, shared.0);
    if let Some((_, Some(command))) = press(now, &team, slot, button.place, button.pass) {
        let _ = cmd_tx.0.try_send(command);
    }
}

fn set_display(node: &mut Node, visible: bool) {
    let display = if visible {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
}

#[allow(clippy::type_complexity)]
pub fn update_loot(
    scene: Res<SceneState>,
    under: Res<UnderPointer>,
    shared: Res<SharedPool>,
    mut loader: SlotIconLoader,
    mut nodes: ParamSet<(
        Query<&mut Node, With<LootWindow>>,
        Query<(&LootRow, &mut Node)>,
        Query<(Entity, &LootButton, &mut Node, &mut BackgroundColor)>,
        Query<(&LootPair, &mut Node)>,
    )>,
    mut labels: Query<
        (&LootLabel, &mut Text, &mut TextColor),
        (Without<LootName>, Without<LootNote>),
    >,
    mut icons: Query<(&LootIcon, &mut ImageNode)>,
    mut texts: ParamSet<(Query<(&LootName, &mut Text)>, Query<(&LootNote, &mut Text)>)>,
) {
    let pool = &scene.snapshot.treasure_pool;
    if let Ok(mut window) = nodes.p0().single_mut() {
        set_display(&mut window, !pool.is_empty());
    }
    if pool.is_empty() {
        return;
    }
    for (row, mut node) in &mut nodes.p1() {
        set_display(&mut node, row.0 < pool.len());
    }
    let snap = &scene.snapshot;
    let team = own_team(snap);
    let now = way(snap, &team, shared.0);
    let shows =
        |button: &LootButton| press(now, &team, pool.get(button.row)?, button.place, button.pass);
    for (pair, mut node) in &mut nodes.p3() {
        let first = LootButton {
            row: pair.0,
            place: pair.1,
            pass: false,
        };
        set_display(&mut node, shows(&first).is_some());
    }
    for (entity, button, mut node, mut fill) in &mut nodes.p2() {
        let shown = shows(button);
        set_display(&mut node, shown.is_some());
        let wanted = match shown {
            Some((_, None)) => Color::NONE,
            _ if under.0.contains(&entity) => BUTTON_HOVER,
            _ => BUTTON_IDLE,
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    for (label, mut text, mut colour) in &mut labels {
        let Some((value, command)) = shows(&label.0) else {
            continue;
        };
        let wanted = if command.is_some() {
            palette::TEXT
        } else {
            palette::MUTED
        };
        if text.0 != value {
            text.0 = value;
        }
        if colour.0 != wanted {
            colour.0 = wanted;
        }
    }
    for (icon, mut image) in &mut icons {
        let handle = pool
            .get(icon.0)
            .and_then(|slot| loader.image(SlotIcon::Item(slot.item_id)));
        let tint = if handle.is_some() {
            Color::WHITE
        } else {
            Color::NONE
        };
        if image.color != tint {
            image.color = tint;
        }
        if let Some(handle) = handle {
            if image.image != handle {
                image.image = handle;
            }
        }
    }
    for (name, mut text) in &mut texts.p0() {
        let value = pool.get(name.0).map(item_line).unwrap_or_default();
        if text.0 != value {
            text.0 = value;
        }
    }
    for (note, mut text) in &mut texts.p1() {
        let value = pool.get(note.0).map(note_line).unwrap_or_default();
        if text.0 != value {
            text.0 = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::{CompanionEntry, PartyMember, TreasureAnswer};

    fn drop() -> TreasurePoolSlot {
        TreasurePoolSlot {
            slot: 3,
            item_id: 4096,
            item_name: "Fire Crystal".to_string(),
            count: 2,
            dropper: "Wild Rabbit".to_string(),
            ..default()
        }
    }

    const OWN: u32 = 2;
    const FRIEND: u32 = 5;
    const STRANGER: u32 = 77;
    const TRUST: u32 = FIRST_WORLD_ID + 9;

    fn member(id: u32) -> PartyMember {
        PartyMember {
            id,
            act_index: 0,
            name: None,
            hp: 100,
            mp: 50,
            tp: 0,
            hp_pct: 100,
            mp_pct: 100,
            zone_no: 0,
            main_job: 1,
            main_job_lv: 20,
            sub_job: 0,
            sub_job_lv: 0,
            is_party_leader: false,
            is_alliance_leader: false,
            party_no: 0,
            in_mog_house: false,
        }
    }

    fn snapshot(party: &[u32]) -> SceneSnapshot {
        let entry = |char_id, name: &str, is_you| CompanionEntry {
            char_id,
            name: name.to_string(),
            is_you,
            with_you: !is_you,
            ..default()
        };
        let mut snap = SceneSnapshot {
            self_char_id: Some(OWN),
            party: party.iter().map(|id| member(*id)).collect(),
            ..default()
        };
        snap.companions.roster = vec![entry(OWN, "Smokey", true), entry(FRIEND, "Embers", false)];
        snap
    }

    #[test]
    fn a_team_with_no_stranger_gives_the_item_to_one_character() {
        let snap = snapshot(&[OWN, FRIEND, TRUST]);
        let team = own_team(&snap);
        assert_eq!(way(&snap, &team, false), Way::Assign);
        let (label, command) = press(Way::Assign, &team, &drop(), 1, false).unwrap();
        assert_eq!(label, "To Embers");
        let Some(AgentCommand::Companion { request }) = command else {
            panic!("the click asks the module");
        };
        assert_eq!(request.line(), "!!loot 5 0 3");
        assert!(press(Way::Assign, &team, &drop(), 1, true).is_none());
        assert!(press(Way::Assign, &team, &drop(), 2, false).is_none());
    }

    #[test]
    fn with_a_stranger_each_character_has_its_own_answer() {
        let mut snap = snapshot(&[OWN, FRIEND, STRANGER]);
        let team = own_team(&snap);
        assert_eq!(way(&snap, &team, false), Way::Lots);
        let mut slot = drop();
        slot.answers = vec![TreasureAnswer {
            char_id: OWN,
            lot: 512,
        }];
        let label = |slot: &TreasurePoolSlot, place, pass| {
            press(Way::Lots, &team, slot, place, pass)
                .map(|(text, command)| (text, command.is_some()))
        };
        assert_eq!(
            label(&slot, 0, false),
            Some(("Smokey: 512".to_string(), false))
        );
        assert_eq!(label(&slot, 0, true), None);
        assert_eq!(
            label(&slot, 1, false),
            Some(("Embers: lot".to_string(), true))
        );
        assert_eq!(label(&slot, 1, true), Some(("Pass".to_string(), true)));
        slot.answers[0].lot = 0;
        assert_eq!(
            label(&slot, 0, false),
            Some(("Smokey: passed".to_string(), false))
        );

        // A stranger in a different area does not share the pool.
        snap.party[2].zone_no = 230;
        snap.zone_id = Some(100);
        assert_eq!(way(&snap, &team, false), Way::Assign);
        assert_eq!(way(&snap, &team, true), Way::Lots);
    }

    #[test]
    fn with_no_companion_the_buttons_send_the_packets_of_the_game() {
        let mut snap = snapshot(&[OWN, STRANGER]);
        snap.companions.roster.clear();
        let team = own_team(&snap);
        assert_eq!(way(&snap, &team, false), Way::Alone);
        let (label, command) = press(Way::Alone, &team, &drop(), 0, false).unwrap();
        assert_eq!(label, "Lot");
        assert!(matches!(
            command,
            Some(AgentCommand::TreasureLot { slot: 3 })
        ));
    }

    #[test]
    fn a_row_shows_the_item_and_then_the_best_lot() {
        let mut slot = drop();
        assert_eq!(item_line(&slot), "Fire Crystal x2");
        assert_eq!(note_line(&slot), "From Wild Rabbit");
        slot.winner = Some("Smokey".to_string());
        slot.winner_lot = 700;
        assert_eq!(note_line(&slot), "Best: Smokey 700");
    }
}
