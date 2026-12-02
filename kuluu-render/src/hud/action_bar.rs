//! The action bar: a row of slots at the bottom of the screen. A slot holds a
//! spell, an ability, a weapon skill, an item, or a command line. A key or a
//! click uses the slot. Tier: client-only.
//!
//! This module draws the bar and its assign window and reports what the player
//! did. The client crate keeps the bars between sessions and runs the action.

use bevy::picking::events::{PointerClick, PointerDragDrop, PointerDragEnd, PointerPress};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerButton;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::ui::ScrollPosition;
use serde::{Deserialize, Serialize};

use crate::hud::menu::root_grouped;
use crate::hud::style;
use crate::hud::window::{self, palette, HudWindow, HudWindowCloseRequested, HudWindowName};
use crate::input_mode::InputMode;
use crate::mouse::HudDragCapture;
use crate::snapshot::SceneState;
use crate::ui_font::Typeface;

pub const SLOT_COUNT: usize = 12;

/// The key of each slot, and the label the slot shows for it.
pub const SLOT_KEYS: [(KeyCode, &str); SLOT_COUNT] = [
    (KeyCode::Digit1, "1"),
    (KeyCode::Digit2, "2"),
    (KeyCode::Digit3, "3"),
    (KeyCode::Digit4, "4"),
    (KeyCode::Digit5, "5"),
    (KeyCode::Digit6, "6"),
    (KeyCode::Digit7, "7"),
    (KeyCode::Digit8, "8"),
    (KeyCode::Digit9, "9"),
    (KeyCode::Digit0, "0"),
    (KeyCode::Minus, "-"),
    (KeyCode::Equal, "="),
];

/// The keys that stop a slot key from using its slot.
const SLOT_KEY_BLOCKERS: [KeyCode; 4] = [
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::SuperLeft,
    KeyCode::SuperRight,
];

/// With one of these keys down, a slot sends its action to the focus target.
const FOCUS_MODIFIERS: [KeyCode; 2] = [KeyCode::AltLeft, KeyCode::AltRight];

/// What a slot does. The ids are the server's ids for the spell, the job ability, the weapon
/// skill, and the item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotAction {
    Spell(u16),
    Ability(u16),
    WeaponSkill(u16),
    Item(u16),
    /// A command line, sent as if the player typed it.
    Command(String),
}

impl SlotAction {
    pub fn label(&self) -> String {
        let named = |name: Option<&'static str>, kind: &str, id: u16| match name {
            Some(name) => name.to_string(),
            None => format!("{kind} {id}"),
        };
        match self {
            Self::Spell(id) => named(ffxi_vocab::spell_names::lookup(*id), "Spell", *id),
            Self::Ability(id) => named(ffxi_vocab::ability_names::lookup(*id), "Ability", *id),
            Self::WeaponSkill(id) => {
                named(ffxi_vocab::weapon_skill_names::lookup(*id), "Skill", *id)
            }
            Self::Item(id) => crate::hud::auction::item_name(*id),
            Self::Command(line) => line.clone(),
        }
    }

    /// Whether the character can use the action now: the spell is known, the item is in a bag.
    pub fn available(&self, snap: &kuluu_snapshot::SceneSnapshot) -> bool {
        match self {
            Self::Spell(id) => {
                // A spell the character does not have the MP for shows as not available.
                let cost = ffxi_vocab::job_book::spell(*id).map_or(0, |(mp_cost, _)| mp_cost);
                let mp = crate::snapshot::resolve_self(&snap.party, snap.self_char_id)
                    .map_or(u32::MAX, |me| me.mp);
                snap.spells_known.contains(id) && mp >= u32::from(cost)
            }
            Self::Ability(id) => snap.job_abilities_known.contains(id),
            Self::WeaponSkill(id) => snap.weaponskills_known.contains(id),
            Self::Item(id) => held_item(snap, *id).is_some(),
            Self::Command(_) => true,
        }
    }
}

/// The picture of a slot. The game has no picture for each spell and each ability, so an action
/// takes the icon of the status it gives, an item takes its item icon, and each other action
/// takes a tile in the colour of its kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SlotIcon {
    Status(u16),
    Item(u16),
    Tile(Color),
}

/// Tile colours by element, in the order of vendor/server/sql/spell_list.sql `SET @ELEMENT_*`:
/// none, fire, ice, wind, earth, thunder, water, light, dark.
const ELEMENT_TILES: [Color; 9] = [
    Color::srgb(0.30, 0.31, 0.34),
    Color::srgb(0.55, 0.20, 0.16),
    Color::srgb(0.25, 0.45, 0.58),
    Color::srgb(0.22, 0.46, 0.27),
    Color::srgb(0.48, 0.38, 0.18),
    Color::srgb(0.42, 0.27, 0.55),
    Color::srgb(0.18, 0.30, 0.60),
    Color::srgb(0.42, 0.40, 0.27),
    Color::srgb(0.24, 0.18, 0.34),
];
const ABILITY_TILE: Color = Color::srgb(0.50, 0.40, 0.20);
const WEAPON_SKILL_TILE: Color = Color::srgb(0.52, 0.24, 0.22);
const COMMAND_TILE: Color = Color::srgb(0.28, 0.33, 0.36);

impl SlotAction {
    pub fn icon(&self) -> SlotIcon {
        let named_status = |name: Option<&'static str>| {
            name.and_then(ffxi_vocab::status_names::id_for)
                .map(SlotIcon::Status)
        };
        match self {
            Self::Spell(id) => ffxi_vocab::job_book::spell_status(*id)
                .map(SlotIcon::Status)
                .or_else(|| named_status(ffxi_vocab::spell_names::lookup(*id)))
                .unwrap_or_else(|| {
                    let element =
                        ffxi_vocab::job_book::spell(*id).map_or(0, |(_, element)| element);
                    SlotIcon::Tile(
                        ELEMENT_TILES
                            .get(element as usize)
                            .copied()
                            .unwrap_or(ELEMENT_TILES[0]),
                    )
                }),
            Self::Ability(id) => named_status(ffxi_vocab::ability_names::lookup(*id))
                .unwrap_or(SlotIcon::Tile(ABILITY_TILE)),
            Self::WeaponSkill(_) => SlotIcon::Tile(WEAPON_SKILL_TILE),
            Self::Item(id) => SlotIcon::Item(*id),
            Self::Command(_) => SlotIcon::Tile(COMMAND_TILE),
        }
    }
}

/// The icon caches a system needs to turn a `SlotIcon` into an image.
#[derive(bevy::ecs::system::SystemParam)]
pub struct SlotIconLoader<'w> {
    status_root: Res<'w, crate::hud::status_ribbon::StatusIconDatRoot>,
    status_cache: ResMut<'w, crate::hud::status_ribbon::StatusIconCache>,
    item_root: Res<'w, crate::hud::item_dat_root::ItemDatRoot>,
    item_cache: ResMut<'w, crate::hud::item_dat_root::ItemIconCache>,
    images: ResMut<'w, Assets<Image>>,
}

impl SlotIconLoader<'_> {
    /// The image of the icon, or `None` for a tile and for an icon the game files do not have.
    pub fn image(&mut self, icon: SlotIcon) -> Option<Handle<Image>> {
        match icon {
            SlotIcon::Status(id) => {
                self.status_cache
                    .ensure(id, &self.status_root, &mut self.images)
            }
            SlotIcon::Item(id) => self
                .item_cache
                .ensure(id, &self.item_root, &mut self.images),
            SlotIcon::Tile(_) => None,
        }
    }
}

/// The fill of a slot or a row that has no image.
pub fn tile_colour(icon: SlotIcon) -> Color {
    match icon {
        SlotIcon::Tile(colour) => colour,
        SlotIcon::Status(_) | SlotIcon::Item(_) => COMMAND_TILE,
    }
}

/// The first bag slot that holds the item and can use it now.
pub fn held_item(
    snap: &kuluu_snapshot::SceneSnapshot,
    item_no: u16,
) -> Option<&kuluu_snapshot::InventoryItem> {
    snap.containers
        .iter()
        .flat_map(|bag| bag.items.iter())
        .find(|item| item.item_no == item_no && crate::hud::menu::item_usable_now(snap, item))
}

/// The slots of the bar on screen. The client crate loads the bar of the character and job.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionBar {
    pub slots: [Option<SlotAction>; SLOT_COUNT],
}

/// The player used a slot, by its key or by a click.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionBarUse {
    pub slot: usize,
    /// The action goes to the focus target: the player held the focus modifier.
    pub focus: bool,
}

/// The player pressed the Menu button of the bar.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandMenuRequested;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerTab {
    #[default]
    Magic,
    Abilities,
    WeaponSkills,
    Items,
}

const PICKER_TABS: [(PickerTab, &str); 4] = [
    (PickerTab::Magic, "Magic"),
    (PickerTab::Abilities, "Abilities"),
    (PickerTab::WeaponSkills, "Weapon Skills"),
    (PickerTab::Items, "Items"),
];

/// The assign window: the slot it fills, and the list it shows.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct ActionBarPicker {
    pub slot: Option<usize>,
    pub tab: PickerTab,
}

#[derive(Component)]
pub struct ActionBarFrame;

#[derive(Component, Debug, Clone, Copy)]
pub struct ActionBarSlot {
    pub index: usize,
}

#[derive(Component)]
pub struct SlotLabel {
    index: usize,
}

#[derive(Component)]
pub struct SlotCooldown {
    index: usize,
}

#[derive(Component)]
pub struct SlotIconImage {
    index: usize,
}

/// The line over the bar that names the slot under the pointer.
#[derive(Component)]
pub struct ActionBarTip;

/// The bar over the action bar that fills while the character casts or uses an action.
#[derive(Component)]
pub struct CastBar;

#[derive(Component)]
pub struct CastBarFill;

#[derive(Component)]
pub struct CastBarLabel;

#[derive(Component)]
pub struct SlotCooldownText {
    index: usize,
}

#[derive(Component)]
pub struct ActionBarMenuButton;

#[derive(Component)]
pub struct ActionBarBookButton;

/// A node that the player drags to a slot to put its action there, such as a spellbook row.
#[derive(Component, Debug, Clone)]
pub struct SlotActionSource(pub SlotAction);

#[derive(Component)]
pub struct PickerWindow;

#[derive(Component)]
pub struct PickerTitle;

#[derive(Component)]
pub struct PickerTabButton(PickerTab);

#[derive(Component)]
pub struct PickerTabLabel(PickerTab);

#[derive(Component)]
pub struct PickerClear;

#[derive(Component)]
pub struct PickerList;

#[derive(Component)]
pub struct PickerRow(SlotAction);

/// The bar sits at the bottom of the screen, between the minimap and the party list.
const BAR_BOTTOM_PX: f32 = 56.0;
/// The bar is over the plain HUD and under the windows.
const BAR_Z: i32 = 20;
const BAR_PAD_PX: f32 = 5.0;
const BAR_GAP_PX: f32 = 4.0;
const BAR_RADIUS_PX: f32 = 8.0;
const SLOT_SIZE_PX: f32 = 48.0;
const SLOT_RADIUS_PX: f32 = 4.0;
const SLOT_LABEL_FONT_PX: f32 = 10.0;
const SLOT_LABEL_MAX_WIDTH_PX: f32 = SLOT_SIZE_PX - 6.0;
const SLOT_KEY_FONT_PX: f32 = 9.0;
const SLOT_TIMER_FONT_PX: f32 = 11.0;
const SLOT_CORNER_INSET_PX: f32 = 2.0;
const SLOT_ICON_INSET_PX: f32 = 5.0;
const TIP_FONT_PX: f32 = 12.0;
const CAST_BAR_WIDTH_PX: f32 = 260.0;
const CAST_BAR_HEIGHT_PX: f32 = 16.0;
const CAST_BAR_FONT_PX: f32 = 11.0;
const CAST_FILL: Color = Color::srgb(0.62, 0.52, 0.28);
const CAST_INTERRUPTED: Color = Color::srgb(0.70, 0.25, 0.22);
const PERCENT: f32 = 100.0;
const TIP_GAP_PX: f32 = 4.0;
const TIP_PAD_X_PX: f32 = 8.0;
const TIP_PAD_Y_PX: f32 = 2.0;
/// The tint of the icon of an action the character cannot use now.
const ICON_DIM: Color = Color::srgba(0.45, 0.45, 0.45, 0.8);
const MENU_BUTTON_WIDTH_PX: f32 = 52.0;
const MENU_BUTTON_FONT_PX: f32 = 12.0;
const MENU_BUTTON_LABEL: &str = "Menu";
const BOOK_BUTTON_LABEL: &str = "Book";
const COOLDOWN_SHADE: Color = Color::srgba(0.0, 0.0, 0.0, 0.62);
/// A drag shorter than this does not clear the slot.
const DRAG_CLEAR_MIN_PX: f32 = 24.0;
const SECONDS_PER_MINUTE: u32 = 60;

const PICKER_WIDTH_PX: f32 = 330.0;
const PICKER_OFFSET: Vec2 = Vec2::new(0.0, -60.0);
const PICKER_LIST_HEIGHT_PX: f32 = 300.0;
const PICKER_ROW_FONT_PX: f32 = 13.0;
const PICKER_ROW_PAD_X_PX: f32 = 6.0;
const PICKER_ROW_PAD_Y_PX: f32 = 3.0;
const PICKER_TAB_FONT_PX: f32 = 12.0;
const PICKER_TAB_GAP_PX: f32 = 4.0;
const PICKER_TAB_BOTTOM_PX: f32 = 8.0;
const PICKER_EMPTY_TEXT: &str = "Nothing to assign here.";
const PICKER_CLEAR_LABEL: &str = "Clear slot";

fn spawn_slot(bar: &mut ChildSpawnerCommands, index: usize) {
    bar.spawn((
        ActionBarSlot { index },
        Hovered::default(),
        Node {
            width: Val::Px(SLOT_SIZE_PX),
            height: Val::Px(SLOT_SIZE_PX),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(SLOT_RADIUS_PX)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(palette::WELL),
        BorderColor::all(palette::SLOT_EDGE),
    ))
    .with_children(|slot| {
        slot.spawn((
            SlotIconImage { index },
            ImageNode::default(),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(SLOT_ICON_INSET_PX),
                top: Val::Px(SLOT_ICON_INSET_PX),
                right: Val::Px(SLOT_ICON_INSET_PX),
                bottom: Val::Px(SLOT_ICON_INSET_PX),
                display: Display::None,
                ..default()
            },
            Pickable::IGNORE,
        ));
        slot.spawn((
            SlotLabel { index },
            Text::new(""),
            Typeface::Body,
            style::text_font(SLOT_LABEL_FONT_PX),
            TextColor(palette::TEXT),
            TextLayout::justify(Justify::Center),
            Node {
                max_width: Val::Px(SLOT_LABEL_MAX_WIDTH_PX),
                ..default()
            },
            Pickable::IGNORE,
        ));
        slot.spawn((
            SlotCooldown { index },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(0.0),
                ..default()
            },
            BackgroundColor(COOLDOWN_SHADE),
            Pickable::IGNORE,
        ));
        slot.spawn((
            Text::new(SLOT_KEYS[index].1),
            Typeface::BodyStrong,
            style::text_font(SLOT_KEY_FONT_PX),
            TextColor(palette::HEADING),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                left: Val::Px(SLOT_CORNER_INSET_PX),
                ..default()
            },
            Pickable::IGNORE,
        ));
        slot.spawn((
            SlotCooldownText { index },
            Text::new(""),
            Typeface::BodyStrong,
            style::text_font(SLOT_TIMER_FONT_PX),
            TextColor(palette::SELECT_TEXT),
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(0.0),
                right: Val::Px(SLOT_CORNER_INSET_PX),
                ..default()
            },
            Pickable::IGNORE,
        ));
    });
}

fn spawn_bar(commands: &mut Commands) {
    commands
        .spawn((
            crate::components::InGameEntity,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                bottom: Val::Px(BAR_BOTTOM_PX),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(TIP_GAP_PX),
                ..default()
            },
            GlobalZIndex(BAR_Z),
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            root.spawn((
                CastBar,
                Node {
                    width: Val::Px(CAST_BAR_WIDTH_PX),
                    height: Val::Px(CAST_BAR_HEIGHT_PX),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(SLOT_RADIUS_PX)),
                    overflow: Overflow::clip(),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(palette::WELL),
                BorderColor::all(palette::EDGE),
                Pickable::IGNORE,
            ))
            .with_children(|cast| {
                cast.spawn((
                    CastBarFill,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        height: Val::Percent(PERCENT),
                        width: Val::Percent(0.0),
                        ..default()
                    },
                    BackgroundColor(CAST_FILL),
                    Pickable::IGNORE,
                ));
                cast.spawn((
                    CastBarLabel,
                    Text::new(""),
                    Typeface::BodyStrong,
                    style::text_font(CAST_BAR_FONT_PX),
                    TextColor(palette::TEXT),
                    Pickable::IGNORE,
                ));
            });
            root.spawn((
                ActionBarTip,
                Text::new(""),
                Typeface::BodyStrong,
                style::text_font(TIP_FONT_PX),
                TextColor(palette::TITLE_TEXT),
                Node {
                    padding: UiRect::axes(Val::Px(TIP_PAD_X_PX), Val::Px(TIP_PAD_Y_PX)),
                    border_radius: BorderRadius::all(Val::Px(SLOT_RADIUS_PX)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                Pickable::IGNORE,
            ));
            root.spawn((
                ActionBarFrame,
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(BAR_GAP_PX),
                    padding: UiRect::all(Val::Px(BAR_PAD_PX)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX)),
                    ..default()
                },
                BackgroundColor(palette::PANEL_BG),
                BorderColor::all(palette::EDGE),
            ))
            .with_children(|bar| {
                for index in 0..SLOT_COUNT {
                    spawn_slot(bar, index);
                }
                spawn_bar_button(bar, ActionBarBookButton, BOOK_BUTTON_LABEL);
                spawn_bar_button(bar, ActionBarMenuButton, MENU_BUTTON_LABEL);
            });
        });
}

fn spawn_bar_button(bar: &mut ChildSpawnerCommands, marker: impl Bundle, label: &str) {
    bar.spawn((
        marker,
        Hovered::default(),
        Node {
            width: Val::Px(MENU_BUTTON_WIDTH_PX),
            height: Val::Px(SLOT_SIZE_PX),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(SLOT_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(palette::TITLE_BAR_BG),
        BorderColor::all(palette::SLOT_EDGE),
    ))
    .with_children(|button| {
        button.spawn((
            Text::new(label),
            Typeface::Heading,
            style::text_font(MENU_BUTTON_FONT_PX),
            TextColor(palette::TITLE_TEXT),
            Pickable::IGNORE,
        ));
    });
}

fn spawn_picker(commands: &mut Commands) {
    let (mut container, pick) = window::centring_container();
    container.display = Display::Flex;
    commands
        .spawn((crate::components::InGameEntity, container, pick))
        .with_children(|screen| {
            let (mut frame, bg, border) = window::window_frame();
            frame.width = Val::Px(PICKER_WIDTH_PX);
            frame.left = Val::Px(PICKER_OFFSET.x);
            frame.top = Val::Px(PICKER_OFFSET.y);
            frame.display = Display::None;
            screen
                .spawn((
                    PickerWindow,
                    Hovered::default(),
                    HudWindow::at(PICKER_OFFSET),
                    HudWindowName("bar-picker"),
                    frame,
                    bg,
                    border,
                ))
                .with_children(|p| {
                    window::spawn_title_bar(p, (PickerTitle, Text::new("")));
                    p.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(PICKER_TAB_GAP_PX),
                        row_gap: Val::Px(PICKER_TAB_GAP_PX),
                        margin: UiRect::bottom(Val::Px(PICKER_TAB_BOTTOM_PX)),
                        ..default()
                    })
                    .with_children(|tabs| {
                        for (tab, label) in PICKER_TABS {
                            spawn_picker_button(
                                tabs,
                                PickerTabButton(tab),
                                PickerTabLabel(tab),
                                label,
                            );
                        }
                        spawn_picker_button(tabs, PickerClear, (), PICKER_CLEAR_LABEL);
                    });
                    p.spawn((
                        PickerList,
                        crate::hud::spellbook::HudScrollList,
                        bevy::ui::RelativeCursorPosition::default(),
                        ScrollPosition::default(),
                        Node {
                            flex_direction: FlexDirection::Column,
                            height: Val::Px(PICKER_LIST_HEIGHT_PX),
                            overflow: Overflow::scroll_y(),
                            ..default()
                        },
                        BackgroundColor(palette::WELL),
                    ));
                });
        });
}

fn spawn_picker_button(
    tabs: &mut ChildSpawnerCommands,
    marker: impl Bundle,
    label_marker: impl Bundle,
    label: &str,
) {
    tabs.spawn((
        marker,
        Hovered::default(),
        Node {
            padding: UiRect::axes(Val::Px(PICKER_ROW_PAD_X_PX), Val::Px(PICKER_ROW_PAD_Y_PX)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(SLOT_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(palette::WELL),
        BorderColor::all(palette::SLOT_EDGE),
    ))
    .with_children(|button| {
        button.spawn((
            label_marker,
            Text::new(label),
            Typeface::BodyStrong,
            style::text_font(PICKER_TAB_FONT_PX),
            TextColor(palette::MUTED),
            Pickable::IGNORE,
        ));
    });
}

pub fn spawn_action_bar(mut commands: Commands) {
    if !root_grouped() {
        return;
    }
    spawn_bar(&mut commands);
    spawn_picker(&mut commands);
}

/// The seconds until the ability or the spell of the slot is ready, or 0.
pub fn cooldown_seconds(
    action: &SlotAction,
    snap: &kuluu_snapshot::SceneSnapshot,
    now: u32,
) -> u32 {
    let (timers, key) = match action {
        SlotAction::Ability(id) => match ffxi_vocab::recast::ability_recast_id(*id) {
            Some(group) => (&snap.ability_recasts, group),
            None => return 0,
        },
        SlotAction::Spell(id) => (&snap.spell_recasts, *id),
        SlotAction::WeaponSkill(_) | SlotAction::Item(_) | SlotAction::Command(_) => return 0,
    };
    timers
        .iter()
        .find(|(at, _)| *at == key)
        .map_or(0, |(_, expiry)| expiry.saturating_sub(now))
}

pub fn timer_text(seconds: u32) -> String {
    if seconds == 0 {
        String::new()
    } else if seconds >= SECONDS_PER_MINUTE {
        format!("{}m", seconds.div_ceil(SECONDS_PER_MINUTE))
    } else {
        seconds.to_string()
    }
}

pub fn update_action_bar(
    bar: Res<ActionBar>,
    state: Res<SceneState>,
    mut loader: SlotIconLoader,
    mut labels: Query<
        (&SlotLabel, &mut Text, &mut TextColor),
        (Without<SlotCooldownText>, Without<ActionBarTip>),
    >,
    mut shades: Query<(&SlotCooldown, &mut Node), Without<SlotIconImage>>,
    mut timers: Query<(&SlotCooldownText, &mut Text), (Without<SlotLabel>, Without<ActionBarTip>)>,
    mut pictures: Query<(&SlotIconImage, &mut ImageNode, &mut Node), Without<SlotCooldown>>,
    mut slots: Query<(
        &ActionBarSlot,
        &Hovered,
        &mut BorderColor,
        &mut BackgroundColor,
    )>,
    mut tip: Query<
        (&mut Text, &mut BackgroundColor),
        (
            With<ActionBarTip>,
            Without<SlotLabel>,
            Without<SlotCooldownText>,
            Without<ActionBarSlot>,
        ),
    >,
    mut longest: Local<HashMap<usize, u32>>,
) {
    let snap = &state.snapshot;
    let now = kuluu_snapshot::recast_now_unix();
    // A slot with an image shows no name: the line over the bar names the slot under the pointer.
    let mut has_image = [false; SLOT_COUNT];
    for (picture, mut image, mut node) in &mut pictures {
        let slot = bar.slots.get(picture.index).and_then(Option::as_ref);
        let handle = slot.and_then(|action| loader.image(action.icon()));
        let display = if handle.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let Some(handle) = handle else {
            continue;
        };
        has_image[picture.index.min(SLOT_COUNT - 1)] = true;
        if image.image != handle {
            image.image = handle;
        }
        let tint = match slot {
            Some(action) if !action.available(snap) => ICON_DIM,
            _ => Color::WHITE,
        };
        if image.color != tint {
            image.color = tint;
        }
    }
    for (label, mut text, mut colour) in &mut labels {
        let slot = bar.slots.get(label.index).and_then(Option::as_ref);
        let want = if has_image[label.index.min(SLOT_COUNT - 1)] {
            String::new()
        } else {
            slot.map(SlotAction::label).unwrap_or_default()
        };
        if **text != want {
            **text = want;
        }
        let want_colour = match slot {
            Some(action) if !action.available(snap) => palette::FAINT,
            _ => palette::TEXT,
        };
        if colour.0 != want_colour {
            colour.0 = want_colour;
        }
    }
    let remaining = |index: usize| {
        bar.slots
            .get(index)
            .and_then(Option::as_ref)
            .map_or(0, |action| cooldown_seconds(action, snap, now))
    };
    for (shade, mut node) in &mut shades {
        let seconds = remaining(shade.index);
        let total = if seconds == 0 {
            longest.remove(&shade.index);
            0
        } else {
            let total = longest.entry(shade.index).or_insert(seconds);
            *total = (*total).max(seconds);
            *total
        };
        let percent = if total == 0 {
            0.0
        } else {
            100.0 * seconds as f32 / total as f32
        };
        let want = Val::Percent(percent);
        if node.height != want {
            node.height = want;
        }
    }
    for (timer, mut text) in &mut timers {
        let want = timer_text(remaining(timer.index));
        if **text != want {
            **text = want;
        }
    }
    let mut hovered_label = String::new();
    for (slot, hovered, mut border, mut fill) in &mut slots {
        let want = BorderColor::all(if hovered.0 {
            palette::EDGE
        } else {
            palette::SLOT_EDGE
        });
        if *border != want {
            *border = want;
        }
        let action = bar.slots.get(slot.index).and_then(Option::as_ref);
        let want_fill = match action {
            Some(action) if !has_image[slot.index.min(SLOT_COUNT - 1)] => {
                tile_colour(action.icon())
            }
            _ => palette::WELL,
        };
        if fill.0 != want_fill {
            fill.0 = want_fill;
        }
        if let (true, Some(action)) = (hovered.0, action) {
            hovered_label = action.label();
        }
    }
    if let Ok((mut text, mut fill)) = tip.single_mut() {
        let want_fill = if hovered_label.is_empty() {
            Color::NONE
        } else {
            palette::PANEL_BG
        };
        if **text != hovered_label {
            **text = hovered_label;
        }
        if fill.0 != want_fill {
            fill.0 = want_fill;
        }
    }
}

/// Fills the cast bar while the character casts a spell or uses an action.
pub fn update_cast_bar(
    state: Res<SceneState>,
    mut bars: Query<&mut Node, (With<CastBar>, Without<CastBarFill>)>,
    mut fills: Query<(&mut Node, &mut BackgroundColor), With<CastBarFill>>,
    mut labels: Query<&mut Text, With<CastBarLabel>>,
) {
    let Ok(mut bar) = bars.single_mut() else {
        return;
    };
    let casting = state.snapshot.self_casting.as_ref();
    let display = if casting.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if bar.display != display {
        bar.display = display;
    }
    let Some(casting) = casting else {
        return;
    };
    if let Ok((mut fill, mut colour)) = fills.single_mut() {
        let done = if casting.total_ms == 0 {
            PERCENT
        } else {
            PERCENT * casting.elapsed_ms.min(casting.total_ms) as f32 / casting.total_ms as f32
        };
        let width = Val::Percent(done);
        if fill.width != width {
            fill.width = width;
        }
        let want = if casting.interrupted {
            CAST_INTERRUPTED
        } else {
            CAST_FILL
        };
        if colour.0 != want {
            colour.0 = want;
        }
    }
    if let Ok(mut label) = labels.single_mut() {
        if **label != casting.name {
            **label = casting.name.clone();
        }
    }
}

/// A slot key uses its slot while the player is in the world, with no window or chat in focus.
pub fn action_bar_key_system(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<InputMode>,
    mut used: MessageWriter<ActionBarUse>,
) {
    if !root_grouped() || !matches!(*mode, InputMode::World) {
        return;
    }
    if keys.any_pressed(SLOT_KEY_BLOCKERS) {
        return;
    }
    let focus = keys.any_pressed(FOCUS_MODIFIERS);
    for (slot, (key, _)) in SLOT_KEYS.iter().enumerate() {
        if keys.just_pressed(*key) {
            used.write(ActionBarUse { slot, focus });
        }
    }
}

fn slot_of(
    entity: Entity,
    parents: &Query<&ChildOf>,
    slots: &Query<(&ActionBarSlot, &Hovered)>,
) -> Option<(usize, bool)> {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find_map(|e| slots.get(e).ok())
        .map(|(slot, hovered)| (slot.index, hovered.0))
}

/// A left click uses a slot that has an action and opens the assign window for an empty slot. A
/// right click opens the assign window. A drag to a second slot exchanges the two slots. A drag
/// off the bar clears the slot.
pub fn action_bar_pointer_system(
    mut presses: MessageReader<PointerPress>,
    mut clicks: MessageReader<PointerClick>,
    mut drops: MessageReader<PointerDragDrop>,
    mut ends: MessageReader<PointerDragEnd>,
    parents: Query<&ChildOf>,
    frames: Query<(), With<ActionBarFrame>>,
    slots: Query<(&ActionBarSlot, &Hovered)>,
    menu_buttons: Query<(), With<ActionBarMenuButton>>,
    book_buttons: Query<(), With<ActionBarBookButton>>,
    (sources, keys): (Query<&SlotActionSource>, Res<ButtonInput<KeyCode>>),
    mut book: MessageWriter<crate::hud::spellbook::SpellbookToggle>,
    mut bar: ResMut<ActionBar>,
    mut picker: ResMut<ActionBarPicker>,
    mut capture: ResMut<HudDragCapture>,
    mut used: MessageWriter<ActionBarUse>,
    mut menu: MessageWriter<CommandMenuRequested>,
) {
    for press in presses.read() {
        let on_bar = std::iter::once(press.entity)
            .chain(parents.iter_ancestors(press.entity))
            .any(|e| frames.contains(e));
        if on_bar && press.button == PointerButton::Primary {
            capture.0 = true;
        }
    }
    for click in clicks.read() {
        if click.button == PointerButton::Primary && menu_buttons.contains(click.entity) {
            menu.write(CommandMenuRequested);
            continue;
        }
        if click.button == PointerButton::Primary && book_buttons.contains(click.entity) {
            book.write(crate::hud::spellbook::SpellbookToggle);
            continue;
        }
        let Some((slot, _)) = slot_of(click.entity, &parents, &slots) else {
            continue;
        };
        let filled = bar.slots[slot].is_some();
        match click.button {
            PointerButton::Primary if filled => {
                used.write(ActionBarUse {
                    slot,
                    focus: keys.any_pressed(FOCUS_MODIFIERS),
                });
            }
            PointerButton::Primary | PointerButton::Secondary => {
                picker.slot = Some(slot);
            }
            PointerButton::Middle => {}
        }
    }
    let mut moved = Vec::new();
    for drop in drops.read() {
        if drop.button != PointerButton::Primary {
            continue;
        }
        let to = slot_of(drop.entity, &parents, &slots);
        // An entry that comes from a list, such as a spellbook row, fills the slot.
        if let (Ok(source), Some((to, _))) = (sources.get(drop.dropped), to) {
            bar.slots[to] = Some(source.0.clone());
            continue;
        }
        let from = slot_of(drop.dropped, &parents, &slots);
        if let (Some((from, _)), Some((to, _))) = (from, to) {
            if from != to {
                bar.slots.swap(from, to);
            }
            moved.push(from);
        }
    }
    for end in ends.read() {
        if end.button != PointerButton::Primary || end.distance.length() < DRAG_CLEAR_MIN_PX {
            continue;
        }
        let Some((slot, hovered)) = slot_of(end.entity, &parents, &slots) else {
            continue;
        };
        if !hovered && !moved.contains(&slot) && bar.slots[slot].is_some() {
            bar.slots[slot] = None;
        }
    }
}

/// The actions the open list of the assign window offers, in name order.
pub fn picker_actions(tab: PickerTab, snap: &kuluu_snapshot::SceneSnapshot) -> Vec<SlotAction> {
    let mut actions: Vec<SlotAction> = match tab {
        PickerTab::Magic => snap
            .spells_known
            .iter()
            .copied()
            .map(SlotAction::Spell)
            .collect(),
        PickerTab::Abilities => snap
            .job_abilities_known
            .iter()
            .copied()
            .map(SlotAction::Ability)
            .collect(),
        PickerTab::WeaponSkills => snap
            .weaponskills_known
            .iter()
            .copied()
            .map(SlotAction::WeaponSkill)
            .collect(),
        PickerTab::Items => {
            let mut items: Vec<u16> = snap
                .containers
                .iter()
                .flat_map(|bag| bag.items.iter())
                .filter(|item| crate::hud::menu::item_usable_now(snap, item))
                .map(|item| item.item_no)
                .collect();
            items.sort_unstable();
            items.dedup();
            items.into_iter().map(SlotAction::Item).collect()
        }
    };
    actions.sort_by_key(SlotAction::label);
    actions.dedup();
    actions
}

fn spawn_picker_rows(list: &mut ChildSpawnerCommands, actions: &[SlotAction]) {
    if actions.is_empty() {
        list.spawn((
            Text::new(PICKER_EMPTY_TEXT),
            Typeface::Body,
            style::text_font(PICKER_ROW_FONT_PX),
            TextColor(palette::MUTED),
            Node {
                margin: UiRect::all(Val::Px(PICKER_ROW_PAD_X_PX)),
                ..default()
            },
        ));
        return;
    }
    for action in actions {
        list.spawn((
            PickerRow(action.clone()),
            Hovered::default(),
            Node {
                padding: UiRect::axes(Val::Px(PICKER_ROW_PAD_X_PX), Val::Px(PICKER_ROW_PAD_Y_PX)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_children(|row| {
            row.spawn((
                Text::new(action.label()),
                Typeface::Body,
                style::text_font(PICKER_ROW_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
        });
    }
}

/// Shows the assign window, and builds its list again when the slot, the tab, or the list changes.
pub fn update_action_bar_picker(
    picker: Res<ActionBarPicker>,
    state: Res<SceneState>,
    mut layers: ResMut<window::HudWindowStack>,
    mut window_q: Query<(Entity, &mut Node), With<PickerWindow>>,
    mut title_q: Query<&mut Text, With<PickerTitle>>,
    mut list_q: Query<(Entity, &mut ScrollPosition), With<PickerList>>,
    mut tabs: Query<(&PickerTabLabel, &mut TextColor)>,
    mut rows: Query<(&Hovered, &mut BackgroundColor), With<PickerRow>>,
    mut shown: Local<Option<(usize, PickerTab, Vec<SlotAction>)>>,
    mut commands: Commands,
) {
    let Ok((window, mut node)) = window_q.single_mut() else {
        *shown = None;
        return;
    };
    let Some(slot) = picker.slot else {
        if node.display != Display::None {
            node.display = Display::None;
        }
        *shown = None;
        return;
    };
    for (hovered, mut background) in &mut rows {
        let want = if hovered.0 {
            palette::SELECT_BG
        } else {
            Color::NONE
        };
        if background.0 != want {
            background.0 = want;
        }
    }
    for (tab, mut colour) in &mut tabs {
        let want = if tab.0 == picker.tab {
            palette::SELECT_TEXT
        } else {
            palette::MUTED
        };
        if colour.0 != want {
            colour.0 = want;
        }
    }
    let actions = picker_actions(picker.tab, &state.snapshot);
    if shown
        .as_ref()
        .is_some_and(|(at, tab, built)| *at == slot && *tab == picker.tab && *built == actions)
    {
        return;
    }
    if shown.is_none() {
        commands.entity(window).insert(GlobalZIndex(layers.raise()));
    }
    node.display = Display::Flex;
    if let Ok(mut text) = title_q.single_mut() {
        **text = format!("Assign slot {}", SLOT_KEYS[slot.min(SLOT_COUNT - 1)].1);
    }
    if let Ok((list, mut scroll)) = list_q.single_mut() {
        *scroll = ScrollPosition::default();
        commands
            .entity(list)
            .despawn_related::<Children>()
            .with_children(|list| spawn_picker_rows(list, &actions));
    }
    *shown = Some((slot, picker.tab, actions));
}

/// A click on a row assigns it and closes the window. A tab changes the list.
pub fn action_bar_picker_pointer_system(
    mut clicks: MessageReader<PointerClick>,
    mut closes: MessageReader<HudWindowCloseRequested>,
    window_ids: Query<(), With<PickerWindow>>,
    rows: Query<&PickerRow>,
    tab_buttons: Query<&PickerTabButton>,
    clear_buttons: Query<(), With<PickerClear>>,
    mut bar: ResMut<ActionBar>,
    mut picker: ResMut<ActionBarPicker>,
) {
    if closes.read().any(|close| window_ids.contains(close.window)) {
        picker.slot = None;
    }

    for click in clicks.read() {
        if click.button != PointerButton::Primary {
            continue;
        }
        let Some(slot) = picker.slot else {
            continue;
        };
        if let Ok(row) = rows.get(click.entity) {
            bar.slots[slot] = Some(row.0.clone());
            picker.slot = None;
        } else if let Ok(tab) = tab_buttons.get(click.entity) {
            picker.tab = tab.0;
        } else if clear_buttons.contains(click.entity) {
            bar.slots[slot] = None;
            picker.slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_shows_the_name_of_its_action() {
        assert_eq!(SlotAction::Ability(35).label(), "Provoke");
        assert_eq!(SlotAction::Command("/heal".into()).label(), "/heal");
    }

    #[test]
    fn a_slot_is_stored_by_kind_and_id() {
        let json = serde_json::to_string(&Some(SlotAction::Ability(35))).unwrap();
        assert_eq!(json, r#"{"ability":35}"#);
        let back: Option<SlotAction> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, Some(SlotAction::Ability(35)));
    }

    #[test]
    fn the_picker_lists_known_abilities_by_name() {
        let snap = kuluu_snapshot::SceneSnapshot {
            job_abilities_known: vec![35, 16],
            ..Default::default()
        };
        let labels: Vec<String> = picker_actions(PickerTab::Abilities, &snap)
            .iter()
            .map(SlotAction::label)
            .collect();
        assert_eq!(labels, vec!["Mighty Strikes", "Provoke"]);
    }

    #[test]
    fn an_action_the_character_does_not_have_is_not_available() {
        let snap = kuluu_snapshot::SceneSnapshot::default();
        assert!(!SlotAction::Spell(1).available(&snap));
        assert!(SlotAction::Command("/heal".into()).available(&snap));
    }

    #[test]
    fn the_timer_shows_seconds_then_minutes() {
        assert_eq!(timer_text(0), "");
        assert_eq!(timer_text(42), "42");
        assert_eq!(timer_text(61), "2m");
    }
}
