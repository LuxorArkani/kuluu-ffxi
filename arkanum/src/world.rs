//! The world settings: the rules of the server that a player can change.
//! Tier: enhanced.
//!
//! The game menu opens the window. The server module gives each setting with
//! its texts and its limits, so this window knows no setting by its name. The
//! left side has the sections, and the right side has the settings of one
//! section. A value that a player changed is gold and has a button that gives
//! the normal value again. A setting under the pointer shows its explanation.
//!
//! Each player gets a chat line about a change. The window thus waits until
//! the player made the last click on a value before it sends the value.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{WorldSetting, WorldSettingKind};

use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const WINDOW_WIDTH_PX: f32 = 860.0;
const WINDOW_HOME: Vec2 = Vec2::new(-430.0, -240.0);
const WINDOW_PAD_PX: f32 = 14.0;
const WINDOW_GAP_PX: f32 = 10.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 8.0;
const HALF_PERCENT: f32 = 50.0;
const TITLE_FONT_PX: f32 = 18.0;
const ROW_FONT_PX: f32 = 14.0;
const INFO_FONT_PX: f32 = 13.0;
const SECTIONS_WIDTH_PX: f32 = 196.0;
const SECTION_GAP_PX: f32 = 4.0;
const ROW_HEIGHT_PX: f32 = 34.0;
const ROW_PAD_X_PX: f32 = 10.0;
const ROW_GAP_PX: f32 = 6.0;
const ROW_RADIUS_PX: f32 = 5.0;
const BUTTON_PAD_X_PX: f32 = 10.0;
const BUTTON_PAD_Y_PX: f32 = 4.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const VALUE_WIDTH_PX: f32 = 96.0;
const EXPLANATION_HEIGHT_PX: f32 = 36.0;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const BUTTON_PICKED: Color = Color::srgba(0.98, 0.86, 0.52, 0.22);
const ROW_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.06);
/// The window has a button for this many sections, and a row for this many settings of one
/// section.
const SECTION_CELLS: usize = 10;
const ROWS: usize = 10;
/// The window sends a value this long after the last click on it.
const SEND_AFTER_SECS: f64 = 0.7;
/// The server did not take a value that it does not show after this time.
const ANSWER_SECS: f64 = 4.0;
/// The numbers of a setting are in thousandths.
const ONE: i32 = 1000;
const TITLE: &str = "World settings";
const HINT: &str = "A change is there at once, for each player of this server. \
     Point at a setting to see what it does.";
const NO_SETTINGS: &str = "The server did not give its settings.";

/// A value that the player set and that the server did not show yet.
#[derive(Debug, Clone, PartialEq)]
struct Change {
    index: u8,
    value: i32,
    /// The time of the last click. After the window sent the value, the time of that.
    at: f64,
    sent: bool,
}

#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct WorldUi {
    pub open: bool,
    section: usize,
    changes: Vec<Change>,
}

impl WorldUi {
    /// The value that the window shows.
    fn value(&self, setting: &WorldSetting) -> i32 {
        self.changes
            .iter()
            .find(|change| change.index == setting.index)
            .map_or(setting.value, |change| change.value)
    }

    fn set(&mut self, setting: &WorldSetting, value: i32, at: f64) {
        self.changes.retain(|change| change.index != setting.index);
        self.changes.push(Change {
            index: setting.index,
            value,
            at,
            sent: false,
        });
    }
}

#[derive(Component)]
pub struct WorldWindow;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldButton {
    Close,
    Section(usize),
    Less(usize),
    More(usize),
    Switch(usize),
    Normal(usize),
}

/// The row of one setting, by its place in the section.
#[derive(Component)]
pub struct WorldRow(usize);

/// The place of the number between the two buttons. A switch has none.
#[derive(Component)]
pub struct WorldNumber(usize);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldText {
    Label(usize),
    Value(usize),
    Explanation,
}

fn spawn_button(parent: &mut ChildSpawnerCommands, button: WorldButton, label: &str) {
    parent.spawn((
        button,
        Node {
            padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(BUTTON_IDLE),
        Text::new(label),
        text_font(ROW_FONT_PX),
        TextColor(palette::TEXT),
    ));
}

fn spawn_row(list: &mut ChildSpawnerCommands, row: usize) {
    list.spawn((
        WorldRow(row),
        Node {
            display: Display::None,
            height: Val::Px(ROW_HEIGHT_PX),
            flex_shrink: 0.0,
            padding: UiRect::horizontal(Val::Px(ROW_PAD_X_PX)),
            column_gap: Val::Px(ROW_GAP_PX),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(ROW_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(Color::NONE),
    ))
    .with_children(|line| {
        line.spawn((
            WorldText::Label(row),
            Text::new(""),
            text_font(ROW_FONT_PX),
            TextColor(palette::TEXT),
            Node {
                flex_grow: 1.0,
                ..default()
            },
            Pickable::IGNORE,
        ));
        spawn_button(line, WorldButton::Normal(row), "");
        spawn_button(line, WorldButton::Switch(row), "");
        spawn_button(line, WorldButton::Less(row), "-");
        line.spawn((
            WorldNumber(row),
            Node {
                width: Val::Px(VALUE_WIDTH_PX),
                flex_shrink: 0.0,
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|place| {
            place.spawn((
                WorldText::Value(row),
                Text::new(""),
                text_font(ROW_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
        });
        spawn_button(line, WorldButton::More(row), "+");
    });
}

pub fn spawn_world(mut commands: Commands) {
    commands
        .spawn((
            WorldWindow,
            UiBlock,
            Movable::at("world", WINDOW_HOME),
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
                width: Val::Px(WINDOW_WIDTH_PX),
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
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|header| {
                    header.spawn((
                        Text::new(TITLE),
                        text_font(TITLE_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                    spawn_button(header, WorldButton::Close, "X");
                });
            window
                .spawn((
                    Node {
                        column_gap: Val::Px(WINDOW_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|body| {
                    body.spawn((
                        Node {
                            width: Val::Px(SECTIONS_WIDTH_PX),
                            flex_shrink: 0.0,
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(SECTION_GAP_PX),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|sections| {
                        for place in 0..SECTION_CELLS {
                            spawn_button(sections, WorldButton::Section(place), "");
                        }
                    });
                    body.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            height: Val::Px(ROWS as f32 * ROW_HEIGHT_PX),
                            border_radius: BorderRadius::all(Val::Px(ROW_RADIUS_PX)),
                            ..default()
                        },
                        BackgroundColor(palette::WELL),
                        Pickable::IGNORE,
                    ))
                    .with_children(|list| {
                        for row in 0..ROWS {
                            spawn_row(list, row);
                        }
                    });
                });
            window.spawn((
                WorldText::Explanation,
                Text::new(HINT),
                text_font(INFO_FONT_PX),
                TextColor(palette::MUTED),
                Node {
                    min_height: Val::Px(EXPLANATION_HEIGHT_PX),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        });
}

/// The names of the sections, in the sequence of the server.
fn sections(settings: &[WorldSetting]) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    for setting in settings {
        if !names.contains(&setting.section.as_str()) {
            names.push(&setting.section);
        }
    }
    names
}

fn rows_of(settings: &[WorldSetting], section: usize) -> Vec<&WorldSetting> {
    let names = sections(settings);
    let Some(name) = names.get(section).or(names.first()) else {
        return Vec::new();
    };
    settings
        .iter()
        .filter(|setting| setting.section == *name)
        .collect()
}

fn is_switch(setting: &WorldSetting) -> bool {
    setting.kind == WorldSettingKind::Switch
}

fn value_label(setting: &WorldSetting, value: i32) -> String {
    let number = value as f32 / ONE as f32;
    match setting.kind {
        WorldSettingKind::Switch => if value == 0 { "Off" } else { "On" }.to_string(),
        WorldSettingKind::Rate => format!("x{number}"),
        WorldSettingKind::Percent => format!("{}%", (number * 100.0).round()),
        WorldSettingKind::Number => format!("{number} {}", setting.unit).trim_end().to_string(),
    }
}

/// The value after a click on one of the two buttons. A normal value can be between two steps, and
/// the click then goes to the nearest step on that side.
fn stepped(setting: &WorldSetting, value: i32, more: bool) -> i32 {
    let step = setting.step.max(1);
    let from = value - setting.low;
    let next = if more {
        from.div_euclid(step) * step + step
    } else {
        (from - 1).div_euclid(step) * step
    };
    (setting.low + next).clamp(setting.low, setting.high)
}

fn request(setting: &WorldSetting, value: i32) -> CompanionRequest {
    CompanionRequest::SetSetting {
        name: setting.name.clone(),
        value: (value != setting.normal).then_some(value),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn world_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    cmd_tx: Option<Res<CommandTx>>,
    time: Res<Time<Real>>,
    buttons: Query<&WorldButton>,
    mut was_open: Local<bool>,
    mut ui: ResMut<WorldUi>,
    mut focus: ResMut<TextFocus>,
) {
    if !ui.open && ui.changes.is_empty() {
        *was_open = false;
        return;
    }
    let ask = |request: CompanionRequest| {
        if let Some(cmd_tx) = &cmd_tx {
            let _ = cmd_tx.0.try_send(AgentCommand::Companion { request });
        }
    };
    if ui.open && !*was_open {
        ask(CompanionRequest::Settings);
    }
    *was_open = ui.open;

    let mut next = ui.clone();
    if next.open && focus.world_has_keys() && keys.just_pressed(KeyCode::Escape) {
        // Escape closes the window, and that press does nothing else.
        next.open = false;
        focus.closed_this_frame = true;
    }

    let settings = &scene.snapshot.companions.settings;
    let at = time.elapsed_secs_f64();
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let pressed = under
        .0
        .iter()
        .find_map(|entity| buttons.get(*entity).ok())
        .copied()
        .filter(|_| clicked && next.open);
    let rows = rows_of(settings, next.section);
    match pressed {
        Some(WorldButton::Close) => next.open = false,
        Some(WorldButton::Section(place)) => next.section = place,
        Some(button @ (WorldButton::Less(row) | WorldButton::More(row))) => {
            if let Some(setting) = rows.get(row) {
                let more = button == WorldButton::More(row);
                let value = stepped(setting, next.value(setting), more);
                next.set(setting, value, at);
            }
        }
        Some(WorldButton::Switch(row)) => {
            if let Some(setting) = rows.get(row) {
                let value = if next.value(setting) == 0 { ONE } else { 0 };
                next.set(setting, value, at);
            }
        }
        Some(WorldButton::Normal(row)) => {
            if let Some(setting) = rows.get(row) {
                next.set(setting, setting.normal, at);
            }
        }
        None => {}
    }

    let open = next.open;
    next.changes.retain_mut(|change| {
        let Some(setting) = settings.iter().find(|s| s.index == change.index) else {
            return false;
        };
        if change.sent {
            return change.value != setting.value && at - change.at < ANSWER_SECS;
        }
        if open && at - change.at < SEND_AFTER_SECS {
            return true;
        }
        if change.value == setting.value {
            return false;
        }
        ask(request(setting, change.value));
        change.sent = true;
        change.at = at;
        true
    });
    if *ui != next {
        *ui = next;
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

fn set_text(text: &mut Text, value: &str) {
    if text.0 != value {
        text.0 = value.to_string();
    }
}

/// The label of a button, and that the player picked it. A button that does not show gives `None`.
fn button_label(
    ui: &WorldUi,
    names: &[&str],
    rows: &[&WorldSetting],
    button: WorldButton,
) -> Option<(String, bool)> {
    match button {
        WorldButton::Close => Some(("X".to_string(), false)),
        WorldButton::Section(place) => names
            .get(place)
            .map(|name| (name.to_string(), place == ui.section)),
        WorldButton::Less(row) => rows
            .get(row)
            .filter(|setting| !is_switch(setting))
            .map(|_| ("-".to_string(), false)),
        WorldButton::More(row) => rows
            .get(row)
            .filter(|setting| !is_switch(setting))
            .map(|_| ("+".to_string(), false)),
        WorldButton::Switch(row) => {
            rows.get(row)
                .filter(|setting| is_switch(setting))
                .map(|setting| {
                    let value = ui.value(setting);
                    (value_label(setting, value), value != 0)
                })
        }
        WorldButton::Normal(row) => rows
            .get(row)
            .filter(|setting| ui.value(setting) != setting.normal)
            .map(|setting| {
                let normal = value_label(setting, setting.normal);
                (format!("Normal: {normal}"), false)
            }),
    }
}

#[allow(clippy::type_complexity)]
pub fn update_world(
    scene: Res<SceneState>,
    ui: Res<WorldUi>,
    under: Res<UnderPointer>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<WorldWindow>>,
        Query<(Entity, &WorldRow, &mut Node, &mut BackgroundColor)>,
        Query<(&WorldNumber, &mut Node)>,
        Query<(
            Entity,
            &WorldButton,
            &mut Node,
            &mut BackgroundColor,
            &mut Text,
        )>,
    )>,
    mut texts: Query<(&WorldText, &mut Text, &mut TextColor), Without<WorldButton>>,
) {
    if let Ok(mut window) = nodes.p0().single_mut() {
        set_display(&mut window, ui.open);
    }
    if !ui.open {
        return;
    }
    let settings = &scene.snapshot.companions.settings;
    let names = sections(settings);
    let rows = rows_of(settings, ui.section);

    let mut pointed = None;
    for (entity, row, mut node, mut fill) in &mut nodes.p1() {
        let setting = rows.get(row.0);
        set_display(&mut node, setting.is_some());
        let hover = setting.is_some() && under.0.contains(&entity);
        if hover {
            pointed = setting;
        }
        let wanted = if hover { ROW_HOVER } else { Color::NONE };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    for (row, mut node) in &mut nodes.p2() {
        let visible = rows.get(row.0).is_some_and(|setting| !is_switch(setting));
        set_display(&mut node, visible);
    }
    for (entity, button, mut node, mut fill, mut text) in &mut nodes.p3() {
        let shown = button_label(&ui, &names, &rows, *button);
        set_display(&mut node, shown.is_some());
        let Some((label, picked)) = shown else {
            continue;
        };
        set_text(&mut text, &label);
        let wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else if picked {
            BUTTON_PICKED
        } else {
            BUTTON_IDLE
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    for (kind, mut text, mut colour) in &mut texts {
        match *kind {
            WorldText::Label(row) => {
                if let Some(setting) = rows.get(row) {
                    set_text(&mut text, &setting.label);
                }
            }
            WorldText::Value(row) => {
                if let Some(setting) = rows.get(row) {
                    let value = ui.value(setting);
                    set_text(&mut text, &value_label(setting, value));
                    let wanted = if value == setting.normal {
                        palette::TEXT
                    } else {
                        palette::NOTICE
                    };
                    if colour.0 != wanted {
                        colour.0 = wanted;
                    }
                }
            }
            WorldText::Explanation => {
                let value = match pointed {
                    Some(setting) => setting.explanation.as_str(),
                    None if settings.is_empty() => NO_SETTINGS,
                    None => HINT,
                };
                set_text(&mut text, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(index: u8, section: &str, value: i32) -> WorldSetting {
        WorldSetting {
            index,
            kind: WorldSettingKind::Rate,
            value,
            normal: ONE,
            low: 0,
            high: 10 * ONE,
            step: ONE / 2,
            name: format!("setting{index}"),
            section: section.to_string(),
            ..WorldSetting::default()
        }
    }

    #[test]
    fn the_sections_keep_the_sequence_of_the_server() {
        let settings = [
            rate(0, "Experience", ONE),
            rate(1, "Loot", ONE),
            rate(2, "Experience", ONE),
        ];
        assert_eq!(sections(&settings), ["Experience", "Loot"]);
        let indices = |section| -> Vec<u8> {
            rows_of(&settings, section)
                .iter()
                .map(|setting| setting.index)
                .collect()
        };
        assert_eq!(indices(0), [0, 2]);
        assert_eq!(indices(1), [1]);
        assert!(rows_of(&[], 0).is_empty());
    }

    #[test]
    fn a_click_goes_to_the_next_step_and_stays_in_the_limits() {
        let setting = rate(0, "Loot", ONE);
        assert_eq!(stepped(&setting, 1000, true), 1500);
        assert_eq!(stepped(&setting, 1000, false), 500);
        // A value between two steps goes to the nearest step on that side.
        assert_eq!(stepped(&setting, 1200, true), 1500);
        assert_eq!(stepped(&setting, 1200, false), 1000);
        assert_eq!(stepped(&setting, 10_000, true), 10_000);
        assert_eq!(stepped(&setting, 0, false), 0);
    }

    #[test]
    fn a_value_shows_with_its_unit() {
        let mut setting = rate(0, "Travel", ONE);
        assert_eq!(value_label(&setting, 1250), "x1.25");
        setting.kind = WorldSettingKind::Percent;
        assert_eq!(value_label(&setting, 150), "15%");
        setting.kind = WorldSettingKind::Number;
        assert_eq!(value_label(&setting, 50_000), "50");
        setting.unit = "hours".to_string();
        assert_eq!(value_label(&setting, 24_000), "24 hours");
        setting.kind = WorldSettingKind::Switch;
        assert_eq!(value_label(&setting, ONE), "On");
    }

    #[test]
    fn the_normal_value_removes_the_change_from_the_server() {
        let setting = rate(0, "Loot", 2 * ONE);
        assert_eq!(request(&setting, ONE).line(), "!!setting setting0 default");
        assert_eq!(request(&setting, 2500).line(), "!!setting setting0 2.5");
    }
}
