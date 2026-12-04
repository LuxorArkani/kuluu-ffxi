//! The bag window: the items of the player and the equipment. Tier: client-only.
//!
//! The equipment is on the left and the bag is on the right. The pointer on an
//! item shows its description. A right click on a bag item uses it or puts it
//! on, and a right click on a piece of equipment takes it off. A left click
//! selects, and the foot of the window then has the buttons. A click on an
//! equipment slot shows which bag items go in that slot. The temporary items
//! come after the items of the bag, with a bright edge. With companions in the
//! world, the foot has a button for each one that gives it the selected item.
//! When the target is an NPC that is near, the foot can put the selected item in the offer for that
//! NPC (see `trade`).

use bevy::prelude::*;
use ffxi_proto::map::container::{LOC_INVENTORY, LOC_TEMPITEMS};
use ffxi_proto::map::GIL_ITEM_NO;
use ffxi_vocab::equip_info::{self, EquipInfo};
use ffxi_vocab::gil::group_digits;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::action_bar::{SlotIcon, SlotIconLoader};
use kuluu_render::hud::auction::item_name;
use kuluu_render::hud::delivery::current_gil;
use kuluu_render::hud::item_dat_root::{ItemDatRoot, ItemIconCache};
use kuluu_render::hud::item_ui::focus_detail;
use kuluu_render::hud::menu::item_usable_now;
use kuluu_render::hud::style::text_font;
use kuluu_render::snapshot::resolve_self;
use kuluu_render::{MousePointer, SceneState, Target};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{InventoryItem, SceneSnapshot};

use crate::companions::give_targets;
use crate::targeting::Notice;
use crate::trade::{self, TradeUi};
use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const WINDOW_PAD_PX: f32 = 10.0;
const WINDOW_GAP_PX: f32 = 8.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 6.0;
const WINDOW_HOME: Vec2 = Vec2::new(-40.0, -200.0);
const HALF_PERCENT: f32 = 50.0;
const TITLE_FONT_PX: f32 = 15.0;
pub const TEXT_FONT_PX: f32 = 13.0;
const LABEL_FONT_PX: f32 = 10.0;
pub const COUNT_FONT_PX: f32 = 11.0;
pub const CELL_PX: f32 = 38.0;
pub const CELL_GAP_PX: f32 = 3.0;
pub const CELL_BORDER_PX: f32 = 1.0;
const CELL_RADIUS_PX: f32 = 4.0;
const ICON_PX: f32 = 32.0;
const BAG_COLUMNS: usize = 10;
/// The largest bag that the server gives.
const BAG_CELLS: usize = 80;
const GEAR_CELL_PX: f32 = 52.0;
const GEAR_COLUMNS: usize = 4;
const GEAR_SLOTS: usize = 16;
const PANE_GAP_PX: f32 = 12.0;
const DETAIL_HEIGHT_PX: f32 = 104.0;
const DETAIL_PAD_PX: f32 = 8.0;
const FOOT_HEIGHT_PX: f32 = 28.0;
pub const BUTTON_PAD_X_PX: f32 = 10.0;
pub const BUTTON_PAD_Y_PX: f32 = 4.0;
const BUTTON_GAP_PX: f32 = 4.0;
pub const BUTTON_RADIUS_PX: f32 = 4.0;
const TOGGLE_EDGE_PX: f32 = 16.0;
pub const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
pub const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
pub const CELL_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.14);
const CELL_PICKED: Color = Color::srgba(0.71, 0.64, 0.48, 0.35);
/// The icon of a bag item that does not go in the selected equipment slot.
const ICON_DIM: Color = Color::srgba(1.0, 1.0, 1.0, 0.22);
const FOOT_HINT: &str =
    "A right click uses an item or puts it on. Click an equipment slot to see what goes there.";
const TOGGLE_LABEL: &str = "Bag (B)";
const USE_LABEL: &str = "Use";
const EQUIP_LABEL: &str = "Put on";
const TAKE_OFF_LABEL: &str = "Take off";
/// The most companions that the foot has a button for.
const GIVE_BUTTONS: usize = 5;
/// The bit of an item that only its owner can be the target of.
const TARGET_SELF_ONLY: u16 = 1;

/// The equipment slots in the order of the window, one group in each row: weapons, head, body,
/// legs. Each number is the slot number of the server.
const GEAR_ORDER: [u8; GEAR_SLOTS] = [0, 1, 2, 3, 4, 9, 11, 12, 5, 6, 13, 14, 15, 10, 7, 8];
/// The label of each equipment slot, by the slot number of the server.
const GEAR_LABELS: [&str; GEAR_SLOTS] = [
    "Main", "Sub", "Ranged", "Ammo", "Head", "Body", "Hands", "Legs", "Feet", "Neck", "Waist",
    "Ear", "Ear", "Ring", "Ring", "Back",
];

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BagUi {
    pub open: bool,
    /// The container, the slot and the item number of the selected item.
    item: Option<(u8, u8, u16)>,
    /// The selected equipment slot.
    slot: Option<u8>,
    confirm_drop: bool,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum BagButton {
    Close,
    /// Put the part stacks of one item together.
    Stack,
    /// Use, put on, or take off.
    Primary,
    Drop,
    DropYes,
    DropNo,
    /// Give the selected item to one companion.
    Give(usize),
    /// Put one of the selected item in the offer for the NPC.
    OfferOne,
    /// Put all of the selected stack in the offer for the NPC.
    OfferAll,
}

#[derive(Component)]
pub struct BagWindow;

/// The button on the screen that opens the window.
#[derive(Component)]
pub struct BagToggle;

#[derive(Component)]
pub struct BagInfo;

#[derive(Component)]
pub struct BagFoot;

#[derive(Component)]
pub struct DetailName;

#[derive(Component)]
pub struct DetailBody;

/// A cell of the bag, by its place in the window.
#[derive(Component)]
pub struct Cell(usize);

#[derive(Component)]
pub struct CellIcon(usize);

#[derive(Component)]
pub struct CellCount(usize);

/// A cell of the equipment, by the slot number of the server.
#[derive(Component)]
pub struct Gear(u8);

#[derive(Component)]
pub struct GearIcon(u8);

fn button(kind: BagButton, label: &str) -> impl Bundle {
    (
        kind,
        Node {
            padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(BUTTON_IDLE),
        Text::new(label),
        text_font(TEXT_FONT_PX),
        TextColor(palette::TEXT),
    )
}

fn grid_node(columns: usize, cell_px: f32) -> Node {
    Node {
        width: Val::Px(columns as f32 * (cell_px + CELL_GAP_PX)),
        flex_wrap: FlexWrap::Wrap,
        flex_shrink: 0.0,
        align_content: AlignContent::FlexStart,
        column_gap: Val::Px(CELL_GAP_PX),
        row_gap: Val::Px(CELL_GAP_PX),
        ..default()
    }
}

pub fn cell_node(size_px: f32) -> Node {
    Node {
        width: Val::Px(size_px),
        height: Val::Px(size_px),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border: UiRect::all(Val::Px(CELL_BORDER_PX)),
        border_radius: BorderRadius::all(Val::Px(CELL_RADIUS_PX)),
        ..default()
    }
}

pub fn icon_node() -> Node {
    Node {
        width: Val::Px(ICON_PX),
        height: Val::Px(ICON_PX),
        flex_shrink: 0.0,
        ..default()
    }
}

pub fn spawn_bag(mut commands: Commands) {
    commands.spawn((
        BagToggle,
        UiBlock,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(TOGGLE_EDGE_PX),
            bottom: Val::Px(TOGGLE_EDGE_PX),
            padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
            border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(palette::PANEL),
        BorderColor::all(palette::EDGE),
        Text::new(TOGGLE_LABEL),
        text_font(TEXT_FONT_PX),
        TextColor(palette::TEXT),
    ));
    commands
        .spawn((
            BagWindow,
            UiBlock,
            Movable::at("bag", WINDOW_HOME),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Percent(HALF_PERCENT),
                margin: UiRect {
                    left: Val::Px(WINDOW_HOME.x),
                    top: Val::Px(WINDOW_HOME.y),
                    ..default()
                },
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(WINDOW_GAP_PX),
                padding: UiRect::all(Val::Px(WINDOW_PAD_PX)),
                border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(WINDOW_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::WINDOW),
            BorderColor::all(palette::EDGE),
            GlobalZIndex(1),
        ))
        .with_children(|window| {
            window
                .spawn((
                    Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(PANE_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|header| {
                    header.spawn((
                        Text::new("Bag and equipment"),
                        text_font(TITLE_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                    header.spawn((
                        BagInfo,
                        Text::new(""),
                        text_font(TEXT_FONT_PX),
                        TextColor(palette::NOTICE),
                        Node {
                            flex_grow: 1.0,
                            justify_content: JustifyContent::FlexEnd,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    header.spawn(button(BagButton::Stack, "Stack"));
                    header.spawn(button(BagButton::Close, "X"));
                });
            window
                .spawn((
                    Node {
                        column_gap: Val::Px(PANE_GAP_PX),
                        align_items: AlignItems::FlexStart,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|panes| {
                    panes
                        .spawn((grid_node(GEAR_COLUMNS, GEAR_CELL_PX), Pickable::IGNORE))
                        .with_children(|grid| {
                            for slot in GEAR_ORDER {
                                grid.spawn((
                                    Gear(slot),
                                    cell_node(GEAR_CELL_PX),
                                    BackgroundColor(palette::WELL),
                                    BorderColor::all(Color::NONE),
                                ))
                                .with_children(|cell| {
                                    cell.spawn((
                                        GearIcon(slot),
                                        ImageNode::default(),
                                        icon_node(),
                                        Pickable::IGNORE,
                                    ));
                                    cell.spawn((
                                        Text::new(GEAR_LABELS[slot as usize]),
                                        text_font(LABEL_FONT_PX),
                                        TextColor(palette::MUTED),
                                        Pickable::IGNORE,
                                    ));
                                });
                            }
                        });
                    panes
                        .spawn((grid_node(BAG_COLUMNS, CELL_PX), Pickable::IGNORE))
                        .with_children(|grid| {
                            for place in 0..BAG_CELLS {
                                grid.spawn((
                                    Cell(place),
                                    Node {
                                        display: Display::None,
                                        ..cell_node(CELL_PX)
                                    },
                                    BackgroundColor(palette::WELL),
                                    BorderColor::all(Color::NONE),
                                ))
                                .with_children(|cell| {
                                    cell.spawn((
                                        CellIcon(place),
                                        ImageNode::default(),
                                        icon_node(),
                                        Pickable::IGNORE,
                                    ));
                                    cell.spawn((
                                        CellCount(place),
                                        Text::new(""),
                                        text_font(COUNT_FONT_PX),
                                        TextColor(palette::TEXT),
                                        Node {
                                            position_type: PositionType::Absolute,
                                            right: Val::Px(CELL_BORDER_PX),
                                            bottom: Val::Px(0.0),
                                            ..default()
                                        },
                                        Pickable::IGNORE,
                                    ));
                                });
                            }
                        });
                });
            window
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        height: Val::Px(DETAIL_HEIGHT_PX),
                        padding: UiRect::all(Val::Px(DETAIL_PAD_PX)),
                        border_radius: BorderRadius::all(Val::Px(CELL_RADIUS_PX)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(palette::WELL),
                    Pickable::IGNORE,
                ))
                .with_children(|detail| {
                    detail.spawn((
                        DetailName,
                        Text::new(""),
                        text_font(TEXT_FONT_PX),
                        TextColor(palette::NOTICE),
                        Pickable::IGNORE,
                    ));
                    detail.spawn((
                        DetailBody,
                        Text::new(""),
                        text_font(TEXT_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                });
            trade::spawn_trade(window);
            window
                .spawn((
                    Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(BUTTON_GAP_PX),
                        min_height: Val::Px(FOOT_HEIGHT_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|foot| {
                    foot.spawn((
                        BagFoot,
                        Text::new(FOOT_HINT),
                        text_font(TEXT_FONT_PX),
                        TextColor(palette::MUTED),
                        Node {
                            flex_grow: 1.0,
                            flex_basis: Val::Px(0.0),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    foot.spawn(button(BagButton::Primary, USE_LABEL));
                    foot.spawn(button(BagButton::OfferOne, "Offer one"));
                    foot.spawn(button(BagButton::OfferAll, "Offer all"));
                    foot.spawn(button(BagButton::Drop, "Drop"));
                    foot.spawn(button(BagButton::DropYes, "Yes, drop it"));
                    foot.spawn(button(BagButton::DropNo, "No"));
                });
            window
                .spawn((
                    Node {
                        justify_content: JustifyContent::FlexEnd,
                        column_gap: Val::Px(BUTTON_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|gives| {
                    for target in 0..GIVE_BUTTONS {
                        gives.spawn(button(BagButton::Give(target), ""));
                    }
                });
        });
}

fn is_temporary(item: &InventoryItem) -> bool {
    item.container == LOC_TEMPITEMS
}

/// The items of the bag in the order of the window, then the temporary items. Items of one kind
/// are together.
fn bag_items(snap: &SceneSnapshot) -> Vec<InventoryItem> {
    let mut items: Vec<InventoryItem> = snap
        .containers
        .iter()
        .filter(|bag| bag.id == LOC_INVENTORY || bag.id == LOC_TEMPITEMS)
        .flat_map(|bag| bag.items.iter())
        .filter(|item| item.item_no != GIL_ITEM_NO && item.quantity > 0)
        .copied()
        .collect();
    items.sort_by_key(|item| (is_temporary(item), item.item_no, item.index));
    items
}

/// The companions that can get the selected item. The character keeps an item that it wears, and
/// a temporary item.
fn give_offers(snap: &SceneSnapshot, ui: &BagUi) -> Vec<kuluu_snapshot::CompanionEntry> {
    match (picked_item(snap, ui), snap.self_char_id) {
        (Some(item), Some(own)) if !item.locked && !is_temporary(&item) && !ui.confirm_drop => {
            give_targets(&snap.companions, own)
        }
        _ => Vec::new(),
    }
}

fn bag_capacity(snap: &SceneSnapshot) -> usize {
    snap.containers
        .iter()
        .find(|bag| bag.id == LOC_INVENTORY)
        .map_or(0, |bag| bag.capacity as usize)
}

fn worn_slot(snap: &SceneSnapshot, item: &InventoryItem) -> Option<u8> {
    if !item.locked {
        return None;
    }
    snap.equipped
        .iter()
        .position(|worn| *worn == Some(item.item_no))
        .map(|slot| slot as u8)
}

/// The slot that the item goes in: the slot that the player selected when the item goes there,
/// then the first empty slot that the item goes in, then the first slot that it goes in.
fn equip_slot_for(
    info: &EquipInfo,
    worn: &[Option<u16>; GEAR_SLOTS],
    wanted: Option<u8>,
) -> Option<u8> {
    let fits = |slot: &u8| equip_info::fits_slot(info, *slot);
    wanted
        .filter(fits)
        .or_else(|| {
            GEAR_ORDER
                .iter()
                .copied()
                .filter(fits)
                .find(|slot| worn[*slot as usize].is_none())
        })
        .or_else(|| GEAR_ORDER.iter().copied().find(fits))
}

/// The reason that the character can not put the item on.
fn wear_block(info: &EquipInfo, snap: &SceneSnapshot) -> Option<String> {
    let own = resolve_self(&snap.party, snap.self_char_id)?;
    if own.main_job != 0 && !equip_info::fits_job(info, own.main_job) {
        return Some("Your job can not use this.".to_string());
    }
    if own.main_job_lv != 0 && info.level > own.main_job_lv {
        return Some(format!("You must be level {} to use this.", info.level));
    }
    None
}

fn take_off(slot: u8) -> AgentCommand {
    // The server takes the equipment off when the bag slot is zero.
    AgentCommand::Equip {
        container: LOC_INVENTORY,
        container_index: 0,
        equip_slot: slot,
    }
}

/// What the main button does with the selection.
#[derive(Debug, Clone, PartialEq)]
enum Offer {
    Nothing,
    Do(&'static str, AgentCommand),
    Refused(String),
}

fn offer_for_item(
    snap: &SceneSnapshot,
    item: &InventoryItem,
    wanted_slot: Option<u8>,
    target: Option<u32>,
) -> Offer {
    if let Some(info) = equip_info::lookup(item.item_no) {
        if let Some(slot) = worn_slot(snap, item) {
            return Offer::Do(TAKE_OFF_LABEL, take_off(slot));
        }
        if let Some(reason) = wear_block(&info, snap) {
            return Offer::Refused(reason);
        }
        return match equip_slot_for(&info, &snap.equipped, wanted_slot) {
            Some(slot) => Offer::Do(
                EQUIP_LABEL,
                AgentCommand::Equip {
                    container: item.container,
                    container_index: item.index,
                    equip_slot: slot,
                },
            ),
            None => Offer::Nothing,
        };
    }
    let Some(usable) = ffxi_vocab::item_usable::lookup(item.item_no) else {
        return Offer::Nothing;
    };
    if !item_usable_now(snap, item) {
        return Offer::Refused("You can not use this now.".to_string());
    }
    let find = |id: u32| snap.entities.iter().find(|e| e.id == id);
    let own = snap.self_char_id.and_then(find);
    let aimed = target
        .filter(|_| usable.valid_targets != TARGET_SELF_ONLY)
        .and_then(find);
    match aimed.or(own) {
        Some(entity) => Offer::Do(
            USE_LABEL,
            AgentCommand::UseItem {
                container: item.container,
                slot: item.index,
                item_no: item.item_no as u32,
                target_id: entity.id,
                target_index: entity.act_index,
            },
        ),
        None => Offer::Nothing,
    }
}

fn picked_item(snap: &SceneSnapshot, ui: &BagUi) -> Option<InventoryItem> {
    let (container, index, item_no) = ui.item?;
    bag_items(snap)
        .into_iter()
        .find(|item| item.container == container && item.index == index && item.item_no == item_no)
}

fn offer(snap: &SceneSnapshot, ui: &BagUi, target: Option<u32>) -> Offer {
    if let Some(item) = picked_item(snap, ui) {
        return offer_for_item(snap, &item, ui.slot, target);
    }
    match ui.slot {
        Some(slot) if snap.equipped[slot as usize].is_some() => {
            Offer::Do(TAKE_OFF_LABEL, take_off(slot))
        }
        _ => Offer::Nothing,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn bag_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    target: Res<Target>,
    time: Res<Time<Real>>,
    cmd_tx: Option<Res<CommandTx>>,
    cells: Query<&Cell>,
    gears: Query<&Gear>,
    buttons: Query<&BagButton>,
    toggles: Query<(), With<BagToggle>>,
    mut ui: ResMut<BagUi>,
    mut focus: ResMut<TextFocus>,
    mut notice: ResMut<Notice>,
    mut trade: ResMut<TradeUi>,
) {
    let snap = &scene.snapshot;
    let left =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let right = mouse.just_released(MouseButton::Right)
        && !pointer.right_dragged
        && !pointer.right_drag_ended;
    let mut next = *ui;
    if focus.world_has_keys() {
        if keys.just_pressed(KeyCode::KeyB) || keys.just_pressed(KeyCode::KeyI) {
            next.open = !next.open;
        } else if next.open && keys.just_pressed(KeyCode::Escape) {
            // Escape closes the window, and that press does nothing else.
            next.open = false;
            focus.closed_this_frame = true;
        }
    }
    if left && under.0.iter().any(|e| toggles.contains(*e)) {
        next.open = !next.open;
    }
    if !next.open {
        next = BagUi::default();
    }
    let send = |command: AgentCommand| {
        if let Some(cmd_tx) = cmd_tx.as_deref() {
            let _ = cmd_tx.0.try_send(command);
        }
    };
    if next.open && !ui.open {
        // The buttons that give an item need the characters that are with the player.
        send(AgentCommand::Companion {
            request: CompanionRequest::List,
        });
    }
    if next.open && ui.open {
        let items = bag_items(snap);
        if next.item.is_some() && picked_item(snap, &next).is_none() {
            next.item = None;
            next.confirm_drop = false;
        }
        let cell_under = under.0.iter().find_map(|e| cells.get(*e).ok());
        let gear_under = under.0.iter().find_map(|e| gears.get(*e).ok());
        let button_under = under.0.iter().find_map(|e| buttons.get(*e).ok()).copied();
        let now = time.elapsed_secs_f64();
        if let (Some(item), true) = (cell_under.and_then(|c| items.get(c.0)), left || right) {
            let key = Some((item.container, item.index, item.item_no));
            next.confirm_drop = false;
            if right {
                next.item = key;
                match offer_for_item(snap, item, next.slot, target.id) {
                    Offer::Do(label, command) => {
                        send(command);
                        if label != USE_LABEL {
                            next.item = None;
                            next.slot = None;
                        }
                    }
                    Offer::Refused(reason) => notice.show(reason, now),
                    Offer::Nothing => {}
                }
            } else {
                next.item = if next.item == key { None } else { key };
            }
        } else if let (Some(Gear(slot)), true) = (gear_under, left || right) {
            next.item = None;
            next.confirm_drop = false;
            if right {
                if snap.equipped[*slot as usize].is_some() {
                    send(take_off(*slot));
                }
                next.slot = None;
            } else {
                next.slot = if next.slot == Some(*slot) {
                    None
                } else {
                    Some(*slot)
                };
            }
        } else if let (Some(kind), true) = (button_under, left) {
            match kind {
                BagButton::Close => next = BagUi::default(),
                BagButton::Stack => send(AgentCommand::StackInventory {
                    container: LOC_INVENTORY,
                }),
                BagButton::Primary => {
                    if let Offer::Do(label, command) = offer(snap, &next, target.id) {
                        send(command);
                        if label != USE_LABEL {
                            next.item = None;
                            next.slot = None;
                        }
                    }
                }
                BagButton::Give(index) => {
                    let target = give_offers(snap, &next).get(index).cloned();
                    if let (Some(item), Some(target), Some(own)) =
                        (picked_item(snap, &next), target, snap.self_char_id)
                    {
                        send(AgentCommand::Companion {
                            request: CompanionRequest::Give {
                                from: own,
                                container: item.container,
                                slot: item.index,
                                quantity: 0,
                                to: target.char_id,
                            },
                        });
                    }
                    next.item = None;
                }
                BagButton::OfferOne | BagButton::OfferAll => {
                    if let Some(item) = picked_item(snap, &next) {
                        let quantity = if kind == BagButton::OfferOne {
                            1
                        } else {
                            item.quantity
                        };
                        trade.add(&item, quantity);
                        // A part stack stays selected, so the next press adds one more.
                        if quantity == item.quantity {
                            next.item = None;
                        }
                    }
                }
                BagButton::Drop => next.confirm_drop = next.item.is_some(),
                BagButton::DropNo => next.confirm_drop = false,
                BagButton::DropYes => {
                    if let (Some(item), true) = (picked_item(snap, &next), next.confirm_drop) {
                        send(AgentCommand::DropItem {
                            container: item.container,
                            index: item.index,
                            quantity: item.quantity,
                        });
                    }
                    next.item = None;
                    next.confirm_drop = false;
                }
            }
        }
    }
    if *ui != next {
        *ui = next;
    }
}

/// The line of the foot and the buttons that it shows.
#[derive(Debug, Clone, PartialEq)]
struct Foot {
    line: String,
    primary: Option<&'static str>,
    drop: bool,
    confirm: bool,
    offer_one: bool,
    offer_all: bool,
}

fn foot(snap: &SceneSnapshot, ui: &BagUi, target: Option<u32>) -> Foot {
    let item = picked_item(snap, ui);
    if let (Some(item), true) = (&item, ui.confirm_drop) {
        return Foot {
            line: format!(
                "Drop {} {}? You can not get it back.",
                item.quantity,
                item_name(item.item_no)
            ),
            primary: None,
            drop: false,
            confirm: true,
            offer_one: false,
            offer_all: false,
        };
    }
    let (line, primary) = match offer(snap, ui, target) {
        Offer::Do(label, _) => (String::new(), Some(label)),
        Offer::Refused(reason) => (reason, None),
        Offer::Nothing if item.is_some() || ui.slot.is_some() => (String::new(), None),
        Offer::Nothing => (FOOT_HINT.to_string(), None),
    };
    let offered =
        item.filter(|item| trade::can_offer(item) && trade::receiver(snap, target).is_some());
    Foot {
        line,
        primary,
        drop: item.is_some_and(|item| !item.locked && !is_temporary(&item)),
        confirm: false,
        offer_one: offered.is_some(),
        offer_all: offered.is_some_and(|item| item.quantity > 1),
    }
}

pub fn set_text(text: &mut Text, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

pub fn set_colour(colour: &mut Color, value: Color) {
    if *colour != value {
        *colour = value;
    }
}

fn set_edge(edge: &mut BorderColor, value: Color) {
    let wanted = BorderColor::all(value);
    if *edge != wanted {
        *edge = wanted;
    }
}

pub fn set_display(node: &mut Node, visible: bool) {
    let display = if visible {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
}

pub fn set_icon(image: &mut ImageNode, handle: Option<Handle<Image>>, tint: Color) {
    let wanted = if handle.is_some() { tint } else { Color::NONE };
    set_colour(&mut image.color, wanted);
    if let Some(handle) = handle {
        if image.image != handle {
            image.image = handle;
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_bag(
    scene: Res<SceneState>,
    ui: Res<BagUi>,
    target: Res<Target>,
    under: Res<UnderPointer>,
    mut loader: SlotIconLoader,
    mut nodes: ParamSet<(
        Query<&mut Node, With<BagWindow>>,
        Query<(&Cell, &mut Node)>,
        Query<(&BagButton, &mut Node)>,
    )>,
    mut texts: ParamSet<(
        Query<&mut Text, With<BagInfo>>,
        Query<&mut Text, With<BagFoot>>,
        Query<(&CellCount, &mut Text)>,
        Query<(&BagButton, &mut Text)>,
    )>,
    mut images: ParamSet<(
        Query<(&CellIcon, &mut ImageNode)>,
        Query<(&GearIcon, &mut ImageNode)>,
    )>,
    mut fills: ParamSet<(
        Query<(Entity, &Cell, &mut BackgroundColor, &mut BorderColor)>,
        Query<(Entity, &Gear, &mut BackgroundColor, &mut BorderColor)>,
        Query<(Entity, &mut BackgroundColor), Or<(With<BagButton>, With<BagToggle>)>>,
    )>,
) {
    for (entity, mut fill) in &mut fills.p2() {
        let wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        set_colour(&mut fill.0, wanted);
    }
    if let Ok(mut window) = nodes.p0().single_mut() {
        set_display(&mut window, ui.open);
    }
    if !ui.open {
        return;
    }
    let snap = &scene.snapshot;
    let items = bag_items(snap);
    let temporary = items.iter().filter(|item| is_temporary(item)).count();
    let shown = (bag_capacity(snap) + temporary)
        .max(items.len())
        .min(BAG_CELLS);
    let offers = give_offers(snap, &ui);
    let goes_in_slot = |item: &InventoryItem| match ui.slot {
        Some(slot) => {
            equip_info::lookup(item.item_no).is_some_and(|info| equip_info::fits_slot(&info, slot))
        }
        None => true,
    };

    if let Ok(mut text) = texts.p0().single_mut() {
        let temporary_part = match temporary {
            0 => String::new(),
            count => format!("   {count} temporary"),
        };
        let line = format!(
            "{} of {} places{}   {} gil",
            items.len() - temporary,
            bag_capacity(snap),
            temporary_part,
            group_digits(current_gil(snap))
        );
        set_text(&mut text, line);
    }
    let foot = foot(snap, &ui, target.id);
    if let Ok(mut text) = texts.p1().single_mut() {
        set_text(&mut text, foot.line.clone());
    }
    for (button, mut node) in &mut nodes.p2() {
        let visible = match button {
            BagButton::Close | BagButton::Stack => true,
            BagButton::Primary => foot.primary.is_some(),
            BagButton::Drop => foot.drop,
            BagButton::DropYes | BagButton::DropNo => foot.confirm,
            BagButton::Give(index) => offers.get(*index).is_some(),
            BagButton::OfferOne => foot.offer_one,
            BagButton::OfferAll => foot.offer_all,
        };
        set_display(&mut node, visible);
    }
    for (button, mut text) in &mut texts.p3() {
        match button {
            BagButton::Primary => {
                if let Some(label) = foot.primary {
                    set_text(&mut text, label.to_string());
                }
            }
            BagButton::Give(index) => {
                if let Some(entry) = offers.get(*index) {
                    set_text(&mut text, format!("Give to {}", entry.name));
                }
            }
            _ => {}
        }
    }
    for (cell, mut node) in &mut nodes.p1() {
        set_display(&mut node, cell.0 < shown);
    }
    for (icon, mut image) in &mut images.p0() {
        let item = items.get(icon.0);
        let handle = item.and_then(|item| loader.image(SlotIcon::Item(item.item_no)));
        let tint = if item.is_some_and(goes_in_slot) {
            Color::WHITE
        } else {
            ICON_DIM
        };
        set_icon(&mut image, handle, tint);
    }
    for (icon, mut image) in &mut images.p1() {
        let handle = snap.equipped[icon.0 as usize]
            .and_then(|item_no| loader.image(SlotIcon::Item(item_no)));
        set_icon(&mut image, handle, Color::WHITE);
    }
    for (count, mut text) in &mut texts.p2() {
        let value = match items.get(count.0) {
            Some(item) if item.quantity > 1 => item.quantity.to_string(),
            _ => String::new(),
        };
        set_text(&mut text, value);
    }
    for (entity, cell, mut fill, mut edge) in &mut fills.p0() {
        let item = items.get(cell.0);
        let picked =
            item.is_some_and(|item| ui.item == Some((item.container, item.index, item.item_no)));
        let wanted = if picked {
            CELL_PICKED
        } else if item.is_some() && under.0.contains(&entity) {
            CELL_HOVER
        } else {
            palette::WELL
        };
        set_colour(&mut fill.0, wanted);
        let wanted = match item {
            Some(item) if is_temporary(item) => palette::NOTICE,
            Some(item) if worn_slot(snap, item).is_some() => palette::EDGE,
            _ => Color::NONE,
        };
        set_edge(&mut edge, wanted);
    }
    for (entity, gear, mut fill, mut edge) in &mut fills.p1() {
        let picked = ui.slot == Some(gear.0);
        let wanted = if picked {
            CELL_PICKED
        } else if under.0.contains(&entity) {
            CELL_HOVER
        } else {
            palette::WELL
        };
        set_colour(&mut fill.0, wanted);
        set_edge(
            &mut edge,
            if picked { palette::NOTICE } else { Color::NONE },
        );
    }
}

/// The item that the description is for: the item under the pointer, then the selected item, then
/// the item in the selected equipment slot. The second value is the container and the slot, when
/// there is one.
fn described(
    snap: &SceneSnapshot,
    ui: &BagUi,
    cell_under: Option<usize>,
    gear_under: Option<u8>,
) -> Option<(u16, Option<(u8, u8)>, u32)> {
    let items = bag_items(snap);
    let of_item = |item: &InventoryItem| {
        (
            item.item_no,
            Some((item.container, item.index)),
            item.quantity,
        )
    };
    let of_slot = |slot: u8| snap.equipped[slot as usize].map(|item_no| (item_no, None, 1));
    cell_under
        .and_then(|place| items.get(place))
        .map(of_item)
        .or_else(|| gear_under.and_then(of_slot))
        .or_else(|| picked_item(snap, ui).as_ref().map(of_item))
        .or_else(|| ui.slot.and_then(of_slot))
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_bag_detail(
    scene: Res<SceneState>,
    ui: Res<BagUi>,
    under: Res<UnderPointer>,
    dat_root: Res<ItemDatRoot>,
    cells: Query<&Cell>,
    gears: Query<&Gear>,
    mut cache: ResMut<ItemIconCache>,
    mut name: Query<&mut Text, (With<DetailName>, Without<DetailBody>)>,
    mut body: Query<&mut Text, (With<DetailBody>, Without<DetailName>)>,
) {
    if !ui.open {
        return;
    }
    let snap = &scene.snapshot;
    let cell_under = under.0.iter().find_map(|e| cells.get(*e).ok()).map(|c| c.0);
    let gear_under = under.0.iter().find_map(|e| gears.get(*e).ok()).map(|g| g.0);
    let (title, lines) = match described(snap, &ui, cell_under, gear_under) {
        Some((item_no, focused, quantity)) => {
            let (title, lines) = focus_detail(Some(item_no), focused, snap, &dat_root, &mut cache);
            let title = if quantity > 1 {
                format!("{title} x{quantity}")
            } else {
                title
            };
            let title = match focused {
                Some((LOC_TEMPITEMS, _)) => format!("{title} (temporary)"),
                _ => title,
            };
            (title, lines.join("\n"))
        }
        None => match ui.slot.or(gear_under) {
            Some(slot) => (
                format!("{}: nothing", GEAR_LABELS[slot as usize]),
                String::new(),
            ),
            None => (String::new(), String::new()),
        },
    };
    if let Ok(mut text) = name.single_mut() {
        set_text(&mut text, title);
    }
    if let Ok(mut text) = body.single_mut() {
        set_text(&mut text, lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::ContainerView;

    fn held(index: u8, item_no: u16, quantity: u32) -> InventoryItem {
        InventoryItem {
            container: LOC_INVENTORY,
            index,
            item_no,
            quantity,
            locked: false,
            unselectable: false,
            charges_remaining: None,
            next_use_vana_ts: None,
            use_delay_end_vana_ts: None,
            ready: None,
        }
    }

    fn snapshot(items: Vec<InventoryItem>) -> SceneSnapshot {
        SceneSnapshot {
            containers: vec![ContainerView {
                id: LOC_INVENTORY,
                capacity: 30,
                items,
            }],
            ..default()
        }
    }

    const POTION: u16 = 4112;
    const SILVER_EARRING: u16 = 13327;
    const LEFT_EAR: u8 = 11;
    const RIGHT_EAR: u8 = 12;

    #[test]
    fn the_bag_has_no_gil_and_has_items_of_one_kind_together() {
        let snap = snapshot(vec![
            held(0, GIL_ITEM_NO, 500),
            held(3, POTION, 2),
            held(1, SILVER_EARRING, 1),
            held(2, POTION, 12),
        ]);
        let order: Vec<u8> = bag_items(&snap).iter().map(|item| item.index).collect();
        assert_eq!(order, vec![2, 3, 1]);
    }

    #[test]
    fn the_temporary_items_come_last_and_have_no_drop() {
        let mut dusty = held(1, POTION, 1);
        dusty.container = LOC_TEMPITEMS;
        let mut snap = snapshot(vec![held(2, SILVER_EARRING, 1)]);
        snap.containers.push(ContainerView {
            id: LOC_TEMPITEMS,
            capacity: 16,
            items: vec![dusty],
        });
        let order: Vec<u8> = bag_items(&snap).iter().map(|item| item.container).collect();
        assert_eq!(order, vec![LOC_INVENTORY, LOC_TEMPITEMS]);
        let picked = BagUi {
            open: true,
            item: Some((LOC_TEMPITEMS, 1, POTION)),
            ..default()
        };
        assert!(!foot(&snap, &picked, None).drop);
        assert!(give_offers(&snap, &picked).is_empty());
    }

    #[test]
    fn an_earring_goes_in_the_empty_ear_and_in_the_selected_ear() {
        let info = equip_info::lookup(SILVER_EARRING).expect("the earring is equipment");
        let mut worn = [None; GEAR_SLOTS];
        assert_eq!(equip_slot_for(&info, &worn, None), Some(LEFT_EAR));
        worn[LEFT_EAR as usize] = Some(SILVER_EARRING);
        assert_eq!(equip_slot_for(&info, &worn, None), Some(RIGHT_EAR));
        assert_eq!(equip_slot_for(&info, &worn, Some(LEFT_EAR)), Some(LEFT_EAR));
        // A slot that the item does not go in is not used.
        assert_eq!(equip_slot_for(&info, &worn, Some(0)), Some(RIGHT_EAR));
        worn[RIGHT_EAR as usize] = Some(SILVER_EARRING);
        assert_eq!(equip_slot_for(&info, &worn, None), Some(LEFT_EAR));
    }

    #[test]
    fn a_worn_item_comes_off_and_the_drop_asks_first() {
        let mut ring = held(4, SILVER_EARRING, 1);
        ring.locked = true;
        let mut snap = snapshot(vec![ring, held(5, POTION, 3)]);
        snap.equipped[RIGHT_EAR as usize] = Some(SILVER_EARRING);
        assert_eq!(
            offer_for_item(&snap, &ring, None, None),
            Offer::Do(TAKE_OFF_LABEL, take_off(RIGHT_EAR))
        );
        let worn = BagUi {
            open: true,
            item: Some((LOC_INVENTORY, 4, SILVER_EARRING)),
            ..default()
        };
        assert!(!foot(&snap, &worn, None).drop, "a worn item has no drop");
        let asked = BagUi {
            open: true,
            item: Some((LOC_INVENTORY, 5, POTION)),
            confirm_drop: true,
            ..default()
        };
        let line = foot(&snap, &asked, None);
        assert!(line.confirm && line.line.contains("Drop 3"), "{line:?}");
    }
}
