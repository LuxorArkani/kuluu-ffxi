//! The action bar, the cast bar and the window that fills a slot. Tier: client-only.
//!
//! A slot holds a spell, an ability, a weapon skill, an item or a command
//! line. A key or a left click uses the slot. A right click opens the window
//! that fills it. The slot model, the icons, the recast times and the bars of
//! each character and job in `actionbars.json` are the ones of the engine.

use bevy::prelude::*;
use kuluu::view_native::action_bar::command_line;
use kuluu_render::hud::action_bar::{
    cooldown_seconds, picker_actions, tile_colour, timer_text, ActionBar, PickerTab, SlotAction,
    SlotIconLoader, SLOT_COUNT, SLOT_KEYS,
};
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};

use crate::calls::{CallBar, CallFill, CallLabel};
use crate::chat::Commander;
use crate::sets::{GEAR_PREFIX, MACRO_PREFIX};
use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const SLOT_PX: f32 = 44.0;
const SLOT_GAP_PX: f32 = 4.0;
const SLOT_BORDER_PX: f32 = 1.0;
const SLOT_RADIUS_PX: f32 = 4.0;
const BAR_PAD_PX: f32 = 6.0;
const BAR_BORDER_PX: f32 = 1.0;
const BAR_RADIUS_PX: f32 = 6.0;
const BAR_EDGE_GAP_PX: f32 = 16.0;
const BAR_WIDTH_PX: f32 = SLOT_COUNT as f32 * SLOT_PX
    + (SLOT_COUNT as f32 - 1.0) * SLOT_GAP_PX
    + 2.0 * (BAR_PAD_PX + BAR_BORDER_PX);
const BAR_HEIGHT_PX: f32 = SLOT_PX + 2.0 * (BAR_PAD_PX + BAR_BORDER_PX);
const KEY_FONT_PX: f32 = 9.0;
const KEY_LEFT_PX: f32 = 3.0;
const KEY_TOP_PX: f32 = 1.0;
const NAME_FONT_PX: f32 = 9.0;
const TIMER_FONT_PX: f32 = 14.0;
const TIP_FONT_PX: f32 = 13.0;
const TIP_PAD_X_PX: f32 = 8.0;
const TIP_PAD_Y_PX: f32 = 2.0;
const ABOVE_BAR_GAP_PX: f32 = 6.0;
const CAST_WIDTH_PX: f32 = 260.0;
const CAST_HEIGHT_PX: f32 = 16.0;
const CAST_RADIUS_PX: f32 = 3.0;
const CAST_FONT_PX: f32 = 12.0;
const PERCENT_FULL: f32 = 100.0;
const HALF_PERCENT: f32 = 50.0;
const SHADE: Color = Color::srgba(0.0, 0.0, 0.0, 0.62);
const ICON_DIM: Color = Color::srgba(0.45, 0.45, 0.45, 1.0);
const SLOT_EDGE: Color = Color::srgba(1.0, 1.0, 1.0, 0.16);
const CAST_FILL: Color = Color::srgb(0.42, 0.62, 0.88);
const CAST_STOPPED: Color = Color::srgb(0.78, 0.25, 0.22);

const PICKER_WIDTH_PX: f32 = 300.0;
const PICKER_HEIGHT_PX: f32 = 400.0;
const PICKER_PAD_PX: f32 = 8.0;
const PICKER_GAP_PX: f32 = 6.0;
const PICKER_TITLE_FONT_PX: f32 = 14.0;
const PICKER_FONT_PX: f32 = 13.0;
const PICKER_TAB_FONT_PX: f32 = 11.0;
const PICKER_ROW_HEIGHT_PX: f32 = 22.0;
const PICKER_ROW_PAD_X_PX: f32 = 6.0;
const PICKER_BUTTON_PAD_X_PX: f32 = 8.0;
const PICKER_BUTTON_PAD_Y_PX: f32 = 3.0;
const PICKER_RADIUS_PX: f32 = 4.0;
/// The list of the window shows this many actions at one time.
const PICKER_ROWS: usize = 12;
/// One step of the wheel moves the list by this many rows.
const WHEEL_ROWS: usize = 3;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.06);
const BUTTON_ACTIVE: Color = Color::srgba(0.71, 0.64, 0.48, 0.35);
const ROW_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.10);
const PICKER_TABS: [(PickerTab, &str); 4] = [
    (PickerTab::Magic, "Magic"),
    (PickerTab::Abilities, "Abilities"),
    (PickerTab::WeaponSkills, "Skills"),
    (PickerTab::Items, "Items"),
];
const EMPTY_LIST_TEXT: &str = "Nothing to put here yet.";

/// The name of an action. A macro and a gear set have their own names.
fn slot_label(action: &SlotAction) -> String {
    let label = action.label();
    [MACRO_PREFIX, GEAR_PREFIX]
        .iter()
        .find_map(|prefix| label.strip_prefix(prefix))
        .map_or_else(|| label.clone(), str::to_string)
}

#[derive(Component)]
pub struct BarSlot(usize);

#[derive(Component)]
pub struct SlotPicture(usize);

#[derive(Component)]
pub struct SlotName(usize);

/// The dark part of a slot that shows how much of the recast time is left.
#[derive(Component)]
pub struct SlotShade(usize);

#[derive(Component)]
pub struct SlotTimer(usize);

/// The line over the bar that names the slot under the pointer.
#[derive(Component)]
pub struct BarTip;

#[derive(Component)]
pub struct CastBar;

#[derive(Component)]
pub struct CastFill;

#[derive(Component)]
pub struct CastLabel;

/// The window that fills a slot.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Picker {
    pub slot: Option<usize>,
    pub tab: PickerTab,
    pub scroll: usize,
}

#[derive(Component)]
pub struct PickerWindow;

#[derive(Component)]
pub struct PickerTitle;

#[derive(Component)]
pub struct PickerClose;

#[derive(Component)]
pub struct PickerClear;

#[derive(Component)]
pub struct PickerTabButton(PickerTab);

#[derive(Component)]
pub struct PickerRow(usize);

#[derive(Component)]
pub struct PickerRowText(usize);

fn cover() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(PERCENT_FULL),
        height: Val::Percent(PERCENT_FULL),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn spawn_slot(bar: &mut ChildSpawnerCommands, index: usize) {
    bar.spawn((
        BarSlot(index),
        Node {
            width: Val::Px(SLOT_PX),
            height: Val::Px(SLOT_PX),
            border: UiRect::all(Val::Px(SLOT_BORDER_PX)),
            border_radius: BorderRadius::all(Val::Px(SLOT_RADIUS_PX)),
            overflow: Overflow::clip(),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(palette::WELL),
        BorderColor::all(SLOT_EDGE),
    ))
    .with_children(|slot| {
        slot.spawn((
            SlotPicture(index),
            ImageNode::default(),
            Node {
                display: Display::None,
                ..cover()
            },
            Pickable::IGNORE,
        ));
        slot.spawn((
            SlotName(index),
            Text::new(""),
            text_font(NAME_FONT_PX),
            TextColor(palette::TEXT),
            Pickable::IGNORE,
        ));
        slot.spawn((
            SlotShade(index),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Percent(PERCENT_FULL),
                height: Val::Percent(0.0),
                ..default()
            },
            BackgroundColor(SHADE),
            Pickable::IGNORE,
        ));
        slot.spawn((cover(), Pickable::IGNORE)).with_children(|c| {
            c.spawn((
                SlotTimer(index),
                Text::new(""),
                text_font(TIMER_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
        });
        slot.spawn((
            Text::new(SLOT_KEYS[index].1),
            text_font(KEY_FONT_PX),
            TextColor(palette::MUTED),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(KEY_LEFT_PX),
                top: Val::Px(KEY_TOP_PX),
                ..default()
            },
            Pickable::IGNORE,
        ));
    });
}

pub fn spawn_action_bar(mut commands: Commands) {
    let home = Vec2::new(-BAR_WIDTH_PX / 2.0, -(BAR_HEIGHT_PX + BAR_EDGE_GAP_PX));
    commands
        .spawn((
            UiBlock,
            Movable::at("bar", home),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Percent(PERCENT_FULL),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                column_gap: Val::Px(SLOT_GAP_PX),
                padding: UiRect::all(Val::Px(BAR_PAD_PX)),
                border: UiRect::all(Val::Px(BAR_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::PANEL),
            BorderColor::all(palette::EDGE),
        ))
        .with_children(|bar| {
            for index in 0..SLOT_COUNT {
                spawn_slot(bar, index);
            }
            bar.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    bottom: Val::Percent(PERCENT_FULL),
                    width: Val::Percent(PERCENT_FULL),
                    margin: UiRect::bottom(Val::Px(ABOVE_BAR_GAP_PX)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(ABOVE_BAR_GAP_PX),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|above| {
                spawn_time_bar(above, CallBar, CallFill, CallLabel);
                spawn_time_bar(above, CastBar, CastFill, CastLabel);
                above
                    .spawn((
                        Node {
                            padding: UiRect::axes(Val::Px(TIP_PAD_X_PX), Val::Px(TIP_PAD_Y_PX)),
                            border_radius: BorderRadius::all(Val::Px(SLOT_RADIUS_PX)),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        BarTip,
                        Pickable::IGNORE,
                    ))
                    .with_children(|tip| {
                        tip.spawn((
                            BarTip,
                            Text::new(""),
                            text_font(TIP_FONT_PX),
                            TextColor(palette::TEXT),
                            Pickable::IGNORE,
                        ));
                    });
            });
        });
}

fn button(label: &str, font_px: f32) -> (Node, BackgroundColor, Text, TextFont, TextColor) {
    (
        Node {
            padding: UiRect::axes(
                Val::Px(PICKER_BUTTON_PAD_X_PX),
                Val::Px(PICKER_BUTTON_PAD_Y_PX),
            ),
            border_radius: BorderRadius::all(Val::Px(PICKER_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(BUTTON_IDLE),
        Text::new(label),
        text_font(font_px),
        TextColor(palette::TEXT),
    )
}

pub fn spawn_picker(mut commands: Commands) {
    let home = Vec2::new(-PICKER_WIDTH_PX / 2.0, -PICKER_HEIGHT_PX / 2.0);
    commands
        .spawn((
            PickerWindow,
            UiBlock,
            Movable::at("picker", home),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Percent(HALF_PERCENT),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                width: Val::Px(PICKER_WIDTH_PX),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(PICKER_GAP_PX),
                padding: UiRect::all(Val::Px(PICKER_PAD_PX)),
                border: UiRect::all(Val::Px(BAR_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX)),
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
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|header| {
                    header.spawn((
                        PickerTitle,
                        Text::new(""),
                        text_font(PICKER_TITLE_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                    header.spawn((PickerClose, button("X", PICKER_FONT_PX)));
                });
            window
                .spawn((
                    Node {
                        column_gap: Val::Px(SLOT_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|tabs| {
                    for (tab, label) in PICKER_TABS {
                        tabs.spawn((PickerTabButton(tab), button(label, PICKER_TAB_FONT_PX)));
                    }
                });
            window
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        height: Val::Px(PICKER_ROWS as f32 * PICKER_ROW_HEIGHT_PX),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(palette::WELL),
                    Pickable::IGNORE,
                ))
                .with_children(|list| {
                    for row in 0..PICKER_ROWS {
                        list.spawn((
                            PickerRow(row),
                            Node {
                                height: Val::Px(PICKER_ROW_HEIGHT_PX),
                                flex_shrink: 0.0,
                                padding: UiRect::horizontal(Val::Px(PICKER_ROW_PAD_X_PX)),
                                align_items: AlignItems::Center,
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                        ))
                        .with_children(|line| {
                            line.spawn((
                                PickerRowText(row),
                                Text::new(""),
                                text_font(PICKER_FONT_PX),
                                TextColor(palette::TEXT),
                                Pickable::IGNORE,
                            ));
                        });
                    }
                });
            window
                .spawn((Node::default(), Pickable::IGNORE))
                .with_children(|footer| {
                    footer.spawn((PickerClear, button("Clear the slot", PICKER_FONT_PX)));
                });
        });
}

fn use_slot(commander: &mut Commander, index: usize) {
    let Some(action) = commander.bar.slots.get(index).cloned().flatten() else {
        return;
    };
    let snap = &commander.scene.snapshot;
    let target_kind = commander
        .target
        .id
        .and_then(|id| snap.entities.iter().find(|e| e.id == id))
        .map(|e| e.kind);
    match command_line(&action, snap, target_kind) {
        Ok(line) => commander.run(&line),
        Err(notice) => commander.system_line(notice),
    }
}

/// A slot key or a left click uses a slot. A right click opens the window that fills the slot.
#[allow(clippy::too_many_arguments)]
pub fn bar_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    focus: Res<TextFocus>,
    under: Res<UnderPointer>,
    slots: Query<&BarSlot>,
    mut picker: ResMut<Picker>,
    mut commander: Commander,
) {
    let modifier = [
        KeyCode::AltLeft,
        KeyCode::AltRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
    ]
    .into_iter()
    .any(|key| keys.pressed(key));
    if focus.world_has_keys() && !modifier {
        for (index, (key, _)) in SLOT_KEYS.iter().enumerate() {
            if keys.just_pressed(*key) {
                use_slot(&mut commander, index);
            }
        }
    }
    let Some(index) = under
        .0
        .iter()
        .find_map(|entity| slots.get(*entity).ok())
        .map(|slot| slot.0)
    else {
        return;
    };
    let left_click = buttons.just_released(MouseButton::Left)
        && !pointer.left_dragged
        && !pointer.left_drag_ended;
    let right_click = buttons.just_released(MouseButton::Right)
        && !pointer.right_dragged
        && !pointer.right_drag_ended;
    if left_click {
        use_slot(&mut commander, index);
    } else if right_click {
        *picker = Picker {
            slot: (picker.slot != Some(index)).then_some(index),
            scroll: 0,
            ..*picker
        };
    }
}

/// The first row of the list can not be past this.
fn last_scroll(count: usize) -> usize {
    count.saturating_sub(PICKER_ROWS)
}

#[allow(clippy::too_many_arguments)]
pub fn picker_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    windows: Query<(), With<PickerWindow>>,
    closes: Query<(), With<PickerClose>>,
    clears: Query<(), With<PickerClear>>,
    tabs: Query<&PickerTabButton>,
    rows: Query<&PickerRow>,
    mut picker: ResMut<Picker>,
    mut focus: ResMut<TextFocus>,
    mut bar: ResMut<ActionBar>,
) {
    let Some(slot) = picker.slot else {
        return;
    };
    // Escape closes the window, and that press does nothing else.
    if focus.world_has_keys() && keys.just_pressed(KeyCode::Escape) {
        picker.slot = None;
        focus.closed_this_frame = true;
        return;
    }
    if !under.0.iter().any(|entity| windows.contains(*entity)) {
        return;
    }
    let actions = picker_actions(picker.tab, &scene.snapshot);
    if pointer.wheel != 0.0 {
        let scroll = if pointer.wheel < 0.0 {
            picker.scroll.saturating_add(WHEEL_ROWS)
        } else {
            picker.scroll.saturating_sub(WHEEL_ROWS)
        };
        picker.scroll = scroll.min(last_scroll(actions.len()));
    }
    let clicked = buttons.just_released(MouseButton::Left)
        && !pointer.left_dragged
        && !pointer.left_drag_ended;
    if !clicked {
        return;
    }
    if under.0.iter().any(|entity| closes.contains(*entity)) {
        picker.slot = None;
    } else if under.0.iter().any(|entity| clears.contains(*entity)) {
        if let Some(place) = bar.slots.get_mut(slot) {
            *place = None;
        }
        picker.slot = None;
    } else if let Some(tab) = under.0.iter().find_map(|entity| tabs.get(*entity).ok()) {
        if picker.tab != tab.0 {
            picker.tab = tab.0;
            picker.scroll = 0;
        }
    } else if let Some(row) = under.0.iter().find_map(|entity| rows.get(*entity).ok()) {
        if let Some(action) = actions.get(picker.scroll + row.0) {
            if let Some(place) = bar.slots.get_mut(slot) {
                *place = Some(action.clone());
            }
            picker.slot = None;
        }
    }
}

fn set_text(text: &mut Text, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

fn set_colour(colour: &mut Color, value: Color) {
    if *colour != value {
        *colour = value;
    }
}

fn set_display(node: &mut Node, display: Display) {
    if node.display != display {
        node.display = display;
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_action_bar(
    bar: Res<ActionBar>,
    scene: Res<SceneState>,
    under: Res<UnderPointer>,
    mut loader: SlotIconLoader,
    mut pictures: Query<(&SlotPicture, &mut ImageNode, &mut Node), Without<SlotShade>>,
    mut names: Query<(&SlotName, &mut Text), (Without<SlotTimer>, Without<BarTip>)>,
    mut shades: Query<(&SlotShade, &mut Node), Without<SlotPicture>>,
    mut timers: Query<(&SlotTimer, &mut Text), (Without<SlotName>, Without<BarTip>)>,
    mut slots: Query<(Entity, &BarSlot, &mut BackgroundColor, &mut BorderColor), Without<BarTip>>,
    mut tip_text: Query<&mut Text, (With<BarTip>, Without<SlotName>, Without<SlotTimer>)>,
    mut tip_fill: Query<&mut BackgroundColor, (With<BarTip>, Without<BarSlot>)>,
    mut longest: Local<[u32; SLOT_COUNT]>,
) {
    let snap = &scene.snapshot;
    let now = kuluu_snapshot::recast_now_unix();
    let action = |index: usize| bar.slots.get(index).and_then(Option::as_ref);
    let mut has_image = [false; SLOT_COUNT];
    for (picture, mut image, mut node) in &mut pictures {
        let handle = action(picture.0).and_then(|a| loader.image(a.icon()));
        set_display(
            &mut node,
            if handle.is_some() {
                Display::Flex
            } else {
                Display::None
            },
        );
        let Some(handle) = handle else {
            continue;
        };
        has_image[picture.0] = true;
        if image.image != handle {
            image.image = handle;
        }
        let tint = match action(picture.0) {
            Some(a) if !a.available(snap) => ICON_DIM,
            _ => Color::WHITE,
        };
        set_colour(&mut image.color, tint);
    }
    for (name, mut text) in &mut names {
        let value = match action(name.0) {
            Some(a) if !has_image[name.0] => slot_label(a),
            _ => String::new(),
        };
        set_text(&mut text, value);
    }
    let remaining = |index: usize| action(index).map_or(0, |a| cooldown_seconds(a, snap, now));
    for (shade, mut node) in &mut shades {
        let seconds = remaining(shade.0);
        let total = &mut longest[shade.0];
        *total = if seconds == 0 {
            0
        } else {
            (*total).max(seconds)
        };
        let percent = if *total == 0 {
            0.0
        } else {
            PERCENT_FULL * seconds as f32 / *total as f32
        };
        let height = Val::Percent(percent);
        if node.height != height {
            node.height = height;
        }
    }
    for (timer, mut text) in &mut timers {
        set_text(&mut text, timer_text(remaining(timer.0)));
    }
    let mut hovered_label = String::new();
    for (entity, slot, mut fill, mut border) in &mut slots {
        let hovered = under.0.contains(&entity);
        let wanted = match action(slot.0) {
            Some(a) if !has_image[slot.0] => tile_colour(a.icon()),
            _ => palette::WELL,
        };
        set_colour(&mut fill.0, wanted);
        let edge = BorderColor::all(if hovered { palette::EDGE } else { SLOT_EDGE });
        if *border != edge {
            *border = edge;
        }
        if hovered {
            hovered_label = match action(slot.0) {
                Some(a) => slot_label(a),
                None => "Right-click to fill this slot".to_string(),
            };
        }
    }
    if let Ok(mut fill) = tip_fill.single_mut() {
        let wanted = if hovered_label.is_empty() {
            Color::NONE
        } else {
            palette::PANEL
        };
        set_colour(&mut fill.0, wanted);
    }
    if let Ok(mut text) = tip_text.single_mut() {
        set_text(&mut text, hovered_label);
    }
}

/// A bar that fills while something takes time. It is hidden at the start.
fn spawn_time_bar(
    parent: &mut ChildSpawnerCommands,
    bar: impl Component,
    fill: impl Component,
    label: impl Component,
) {
    parent
        .spawn((
            bar,
            Node {
                display: Display::None,
                width: Val::Px(CAST_WIDTH_PX),
                height: Val::Px(CAST_HEIGHT_PX),
                border_radius: BorderRadius::all(Val::Px(CAST_RADIUS_PX)),
                overflow: Overflow::clip(),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(palette::WELL),
            Pickable::IGNORE,
        ))
        .with_children(|cast| {
            cast.spawn((
                fill,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Percent(0.0),
                    height: Val::Percent(PERCENT_FULL),
                    ..default()
                },
                BackgroundColor(CAST_FILL),
                Pickable::IGNORE,
            ));
            cast.spawn((
                label,
                Text::new(""),
                text_font(CAST_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
        });
}

/// Fills the cast bar while the character casts a spell or uses an action.
#[allow(clippy::type_complexity)]
pub fn update_cast_bar(
    scene: Res<SceneState>,
    mut bars: Query<&mut Node, (With<CastBar>, Without<CastFill>)>,
    mut fills: Query<(&mut Node, &mut BackgroundColor), With<CastFill>>,
    mut labels: Query<&mut Text, With<CastLabel>>,
) {
    let Ok(mut bar) = bars.single_mut() else {
        return;
    };
    let Some(casting) = scene.snapshot.self_casting.as_ref() else {
        set_display(&mut bar, Display::None);
        return;
    };
    set_display(&mut bar, Display::Flex);
    if let Ok((mut fill, mut colour)) = fills.single_mut() {
        let done = if casting.total_ms == 0 {
            PERCENT_FULL
        } else {
            PERCENT_FULL * casting.elapsed_ms.min(casting.total_ms) as f32 / casting.total_ms as f32
        };
        let width = Val::Percent(done);
        if fill.width != width {
            fill.width = width;
        }
        let wanted = if casting.interrupted {
            CAST_STOPPED
        } else {
            CAST_FILL
        };
        set_colour(&mut colour.0, wanted);
    }
    if let Ok(mut label) = labels.single_mut() {
        set_text(&mut label, casting.name.clone());
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_picker(
    mut picker: ResMut<Picker>,
    scene: Res<SceneState>,
    under: Res<UnderPointer>,
    mut window: Query<&mut Node, With<PickerWindow>>,
    mut title: Query<&mut Text, (With<PickerTitle>, Without<PickerRowText>)>,
    mut tabs: Query<(&PickerTabButton, &mut BackgroundColor), Without<PickerRow>>,
    mut rows: Query<(Entity, &PickerRow, &mut BackgroundColor), Without<PickerTabButton>>,
    mut texts: Query<(&PickerRowText, &mut Text, &mut TextColor), Without<PickerTitle>>,
) {
    let Ok(mut window) = window.single_mut() else {
        return;
    };
    let Some(slot) = picker.slot else {
        set_display(&mut window, Display::None);
        return;
    };
    set_display(&mut window, Display::Flex);
    let snap = &scene.snapshot;
    let actions = picker_actions(picker.tab, snap);
    let scroll = picker.scroll.min(last_scroll(actions.len()));
    if picker.scroll != scroll {
        picker.scroll = scroll;
    }
    if let Ok(mut text) = title.single_mut() {
        let key = SLOT_KEYS.get(slot).map_or("", |(_, label)| *label);
        set_text(&mut text, format!("Fill slot {key}"));
    }
    for (button, mut fill) in &mut tabs {
        let wanted = if button.0 == picker.tab {
            BUTTON_ACTIVE
        } else {
            BUTTON_IDLE
        };
        set_colour(&mut fill.0, wanted);
    }
    for (entity, row, mut fill) in &mut rows {
        let filled = actions.get(scroll + row.0).is_some();
        let wanted = if filled && under.0.contains(&entity) {
            ROW_HOVER
        } else {
            Color::NONE
        };
        set_colour(&mut fill.0, wanted);
    }
    for (row, mut text, mut colour) in &mut texts {
        let (value, wanted) = match actions.get(scroll + row.0) {
            Some(action) => (
                action.label(),
                if action.available(snap) {
                    palette::TEXT
                } else {
                    palette::MUTED
                },
            ),
            None if actions.is_empty() && row.0 == 0 => {
                (EMPTY_LIST_TEXT.to_string(), palette::MUTED)
            }
            None => (String::new(), palette::TEXT),
        };
        set_text(&mut text, value);
        set_colour(&mut colour.0, wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_stops_when_its_last_action_is_on_the_last_row() {
        assert_eq!(last_scroll(0), 0);
        assert_eq!(last_scroll(PICKER_ROWS), 0);
        assert_eq!(last_scroll(PICKER_ROWS + 5), 5);
    }
}
