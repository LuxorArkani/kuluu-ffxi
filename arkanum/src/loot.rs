//! The treasure pool: the items that the party can cast lots for. Tier: client-only.
//!
//! The window shows while the pool has an item. Each row has the item, the
//! best lot, and the two buttons Lot and Pass. After the player answers, the
//! row shows the answer in the place of the buttons. Each command that this
//! module sends is one that the engine already sends.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::action_bar::{SlotIcon, SlotIconLoader};
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{TreasureEntry, TreasurePoolSlot};

use crate::ui::{palette, Movable, UiBlock, UnderPointer};

/// The pool of the server has this many slots.
const POOL_ROWS: usize = 10;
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

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootButton {
    Lot(usize),
    Pass(usize),
}

impl LootButton {
    fn row(self) -> usize {
        match self {
            LootButton::Lot(row) | LootButton::Pass(row) => row,
        }
    }
}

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
                        });
                        for (kind, label) in [
                            (LootButton::Lot(row), "Lot"),
                            (LootButton::Pass(row), "Pass"),
                        ] {
                            line.spawn((
                                kind,
                                Node {
                                    padding: UiRect::axes(
                                        Val::Px(BUTTON_PAD_X_PX),
                                        Val::Px(BUTTON_PAD_Y_PX),
                                    ),
                                    border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                                BackgroundColor(BUTTON_IDLE),
                            ))
                            .with_children(|button| {
                                button.spawn((
                                    Text::new(label),
                                    text_font(NAME_FONT_PX),
                                    TextColor(palette::TEXT),
                                    Pickable::IGNORE,
                                ));
                            });
                        }
                    });
            }
        });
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

/// The small line of a row: the answer of the player, then the best lot.
fn note_line(slot: &TreasurePoolSlot) -> String {
    let own = match (slot.own_entry, slot.own_lot) {
        (TreasureEntry::Lotted, Some(lot)) => format!("Your lot: {lot}"),
        (TreasureEntry::Lotted, None) => "You cast a lot".to_string(),
        (TreasureEntry::Passed, _) => "You passed".to_string(),
        (TreasureEntry::None, _) => String::new(),
    };
    let best = match &slot.winner {
        Some(name) if !name.is_empty() => format!("Best: {name} {}", slot.winner_lot),
        _ => String::new(),
    };
    match (own.is_empty(), best.is_empty()) {
        (false, false) => format!("{own}   {best}"),
        (false, true) => own,
        (true, false) => best,
        (true, true) => format!("From {}", slot.dropper),
    }
}

/// The slots that the player answered. The server does not always say that the answer of the
/// player is in, so the window keeps its own list.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Answered(Vec<(u8, u16)>);

impl Answered {
    fn has(&self, slot: &TreasurePoolSlot) -> bool {
        self.0.contains(&(slot.slot, slot.item_id))
    }
}

fn can_answer(slot: &TreasurePoolSlot, answered: &Answered) -> bool {
    slot.own_entry == TreasureEntry::None && !answered.has(slot)
}

pub fn loot_input_system(
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    cmd_tx: Option<Res<CommandTx>>,
    buttons: Query<&LootButton>,
    mut answered: ResMut<Answered>,
) {
    // An answer is for one item in one slot. It goes when the item goes.
    let pool = &scene.snapshot.treasure_pool;
    let kept: Vec<(u8, u16)> = answered
        .0
        .iter()
        .copied()
        .filter(|key| pool.iter().any(|slot| (slot.slot, slot.item_id) == *key))
        .collect();
    if kept != answered.0 {
        answered.0 = kept;
    }
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let (true, Some(cmd_tx)) = (clicked, cmd_tx) else {
        return;
    };
    let Some(button) = under.0.iter().find_map(|entity| buttons.get(*entity).ok()) else {
        return;
    };
    let Some(slot) = scene.snapshot.treasure_pool.get(button.row()) else {
        return;
    };
    if !can_answer(slot, &answered) {
        return;
    }
    answered.0.push((slot.slot, slot.item_id));
    let command = match button {
        LootButton::Lot(_) => AgentCommand::TreasureLot { slot: slot.slot },
        LootButton::Pass(_) => AgentCommand::TreasurePass { slot: slot.slot },
    };
    let _ = cmd_tx.0.try_send(command);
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
    answered: Res<Answered>,
    mut loader: SlotIconLoader,
    mut nodes: ParamSet<(
        Query<&mut Node, With<LootWindow>>,
        Query<(&LootRow, &mut Node)>,
        Query<(Entity, &LootButton, &mut Node, &mut BackgroundColor)>,
    )>,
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
    for (entity, button, mut node, mut fill) in &mut nodes.p2() {
        let open = pool
            .get(button.row())
            .is_some_and(|slot| can_answer(slot, &answered));
        set_display(&mut node, open);
        let wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        if fill.0 != wanted {
            fill.0 = wanted;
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

    #[test]
    fn a_row_shows_the_item_and_then_the_answer_and_the_best_lot() {
        let mut slot = drop();
        assert_eq!(item_line(&slot), "Fire Crystal x2");
        assert_eq!(note_line(&slot), "From Wild Rabbit");
        let mut answered = Answered::default();
        assert!(can_answer(&slot, &answered));
        answered.0.push((slot.slot, slot.item_id));
        assert!(
            !can_answer(&slot, &answered),
            "the window knows the answer of the player"
        );
        answered.0.clear();
        slot.own_entry = TreasureEntry::Lotted;
        slot.own_lot = Some(512);
        slot.winner = Some("Smokey".to_string());
        slot.winner_lot = 700;
        assert_eq!(note_line(&slot), "Your lot: 512   Best: Smokey 700");
        assert!(!can_answer(&slot, &answered));
        slot.own_entry = TreasureEntry::Passed;
        assert!(note_line(&slot).starts_with("You passed"));
    }
}
