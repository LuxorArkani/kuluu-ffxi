//! The companions window: the characters of the account. Tier: enhanced.
//!
//! The N key, or the button on the screen, opens the window. The left side has
//! the characters of the account of the player. A click on a character shows
//! its jobs, its equipment and its bags on the right side, and gives the
//! actions for it: bring it as the companion, send it away, or take control of
//! it. The server module does each action and gives each value: this module
//! asks and shows.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::auction::item_name;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{CompanionBook, CompanionEntry, CompanionSheet};

use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const WINDOW_HOME: Vec2 = Vec2::new(-560.0, -260.0);
const WINDOW_PAD_PX: f32 = 12.0;
const WINDOW_GAP_PX: f32 = 8.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 6.0;
const COLUMN_GAP_PX: f32 = 20.0;
const ROSTER_WIDTH_PX: f32 = 250.0;
const COLUMN_WIDTH_PX: f32 = 190.0;
const HALF_PERCENT: f32 = 50.0;
const TITLE_FONT_PX: f32 = 15.0;
const HEADING_FONT_PX: f32 = 12.0;
const TEXT_FONT_PX: f32 = 13.0;
const BUTTON_PAD_X_PX: f32 = 10.0;
const BUTTON_PAD_Y_PX: f32 = 4.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const ROW_GAP_PX: f32 = 3.0;
const TOGGLE_RIGHT_PX: f32 = 312.0;
const TOGGLE_BOTTOM_PX: f32 = 16.0;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const ROW_PICKED: Color = Color::srgba(0.98, 0.86, 0.52, 0.22);
const TOGGLE_LABEL: &str = "Companions (N)";
const TITLE: &str = "Companions";
const NO_ROSTER: &str = "The server did not give the characters yet.";
const NO_PICK: &str = "Click a character to see it.";
const NO_SHEET: &str = "The server did not give this character yet.";
const UNKNOWN_AREA: &str = "Unknown area";
/// The window has a row for each character of an account at most.
const ROSTER_ROWS: usize = 16;
/// The name of a value has this many characters, so that the values are in one column.
const LABEL_CHARS: usize = 9;
/// One column of items has this many lines at most.
const ITEM_LINES: usize = 26;
const ITEM_COLUMNS: usize = 2;
const ATTRIBUTES: [&str; 7] = ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"];
/// The label of each equipment slot, by the slot number of the server.
const GEAR_LABELS: [&str; 16] = [
    "Main", "Sub", "Ranged", "Ammo", "Head", "Body", "Hands", "Legs", "Feet", "Neck", "Waist",
    "Ear", "Ear", "Ring", "Ring", "Back",
];
/// The name of each bag, by the container number of the server.
const BAG_NAMES: [&str; 17] = [
    "Inventory",
    "Mog Safe",
    "Storage",
    "Temporary items",
    "Mog Locker",
    "Mog Satchel",
    "Mog Sack",
    "Mog Case",
    "Wardrobe",
    "Mog Safe 2",
    "Wardrobe 2",
    "Wardrobe 3",
    "Wardrobe 4",
    "Wardrobe 5",
    "Wardrobe 6",
    "Wardrobe 7",
    "Wardrobe 8",
];

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CompanionsUi {
    pub open: bool,
    /// The character that the right side shows.
    pub picked: Option<u32>,
}

#[derive(Component)]
pub struct CompanionsWindow;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionsButton {
    Toggle,
    Close,
    /// One row of the list of characters.
    Row(usize),
    Summon,
    Dismiss,
    Control,
}

/// A block of text in the window.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionsText {
    Hint,
    Jobs,
    Gear,
    Items(usize),
}

/// What the player can do with a character of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// The player controls it.
    You,
    /// It is in the world as the companion.
    WithYou,
    /// It is not in the world.
    Away,
}

fn standing(entry: &CompanionEntry) -> Standing {
    if entry.is_you {
        Standing::You
    } else if entry.with_you {
        Standing::WithYou
    } else {
        Standing::Away
    }
}

fn button_node() -> Node {
    Node {
        padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
        border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
        ..default()
    }
}

fn spawn_button(parent: &mut ChildSpawnerCommands, button: CompanionsButton, label: &str) {
    parent.spawn((
        button,
        button_node(),
        BackgroundColor(BUTTON_IDLE),
        Text::new(label),
        text_font(TEXT_FONT_PX),
        TextColor(palette::TEXT),
    ));
}

fn spawn_column(row: &mut ChildSpawnerCommands, heading: &str, blocks: &[CompanionsText]) {
    row.spawn((
        Node {
            width: Val::Px(COLUMN_WIDTH_PX),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(WINDOW_GAP_PX),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|column| {
        column.spawn((
            Text::new(heading),
            text_font(HEADING_FONT_PX),
            TextColor(palette::MUTED),
            Pickable::IGNORE,
        ));
        for block in blocks {
            column.spawn((
                *block,
                Text::new(""),
                text_font(TEXT_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
        }
    });
}

pub fn spawn_companions(mut commands: Commands) {
    commands.spawn((
        CompanionsButton::Toggle,
        UiBlock,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(TOGGLE_RIGHT_PX),
            bottom: Val::Px(TOGGLE_BOTTOM_PX),
            border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
            ..button_node()
        },
        BackgroundColor(palette::PANEL),
        BorderColor::all(palette::EDGE),
        Text::new(TOGGLE_LABEL),
        text_font(TEXT_FONT_PX),
        TextColor(palette::TEXT),
    ));
    commands
        .spawn((
            CompanionsWindow,
            UiBlock,
            Movable::at("companions", WINDOW_HOME),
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
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|header| {
                    header.spawn((
                        Text::new(TITLE),
                        text_font(TITLE_FONT_PX),
                        TextColor(palette::NOTICE),
                        Pickable::IGNORE,
                    ));
                    spawn_button(header, CompanionsButton::Close, "X");
                });
            window
                .spawn((
                    Node {
                        column_gap: Val::Px(COLUMN_GAP_PX),
                        align_items: AlignItems::FlexStart,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    row.spawn((
                        Node {
                            width: Val::Px(ROSTER_WIDTH_PX),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(ROW_GAP_PX),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|list| {
                        list.spawn((
                            Text::new("Characters of the account"),
                            text_font(HEADING_FONT_PX),
                            TextColor(palette::MUTED),
                            Pickable::IGNORE,
                        ));
                        for index in 0..ROSTER_ROWS {
                            spawn_button(list, CompanionsButton::Row(index), "");
                        }
                        list.spawn((
                            CompanionsText::Hint,
                            Text::new(""),
                            text_font(TEXT_FONT_PX),
                            TextColor(palette::MUTED),
                            Pickable::IGNORE,
                        ));
                        list.spawn((
                            Node {
                                column_gap: Val::Px(WINDOW_GAP_PX),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|actions| {
                            spawn_button(actions, CompanionsButton::Summon, "Bring along");
                            spawn_button(actions, CompanionsButton::Control, "Take control");
                            spawn_button(actions, CompanionsButton::Dismiss, "Send away");
                        });
                    });
                    spawn_column(row, "Jobs and attributes", &[CompanionsText::Jobs]);
                    spawn_column(row, "Equipment", &[CompanionsText::Gear]);
                    for column in 0..ITEM_COLUMNS {
                        let heading = if column == 0 { "Bags" } else { " " };
                        spawn_column(row, heading, &[CompanionsText::Items(column)]);
                    }
                });
        });
}

fn area_name(zone: u16) -> String {
    kuluu_nav::zone_name(zone).map_or_else(|| UNKNOWN_AREA.to_string(), crate::map::readable_name)
}

fn jobs_label(main: u8, main_level: u8, sub: u8, sub_level: u8) -> String {
    let abbrev = |job: u8| ffxi_vocab::job_names::abbrev(u16::from(job));
    match (abbrev(main), abbrev(sub)) {
        (Some(main), Some(sub)) if sub_level > 0 => format!("{main}{main_level}/{sub}{sub_level}"),
        (Some(main), _) => format!("{main}{main_level}"),
        (None, _) => String::new(),
    }
}

/// The line of one character in the list.
fn row_label(entry: &CompanionEntry) -> String {
    let jobs = jobs_label(
        entry.main_job,
        entry.main_level,
        entry.sub_job,
        entry.sub_level,
    );
    let place = match standing(entry) {
        Standing::You => "you".to_string(),
        Standing::WithYou => "with you".to_string(),
        Standing::Away => area_name(entry.zone),
    };
    format!("{}  {jobs}\n  {place}", entry.name)
}

fn value_line(label: &str, value: String) -> String {
    format!("{label:<LABEL_CHARS$}{value}")
}

/// The jobs and the attributes of the character. The server knows the attributes only of a
/// character that is in the world.
fn jobs_text(sheet: &CompanionSheet) -> String {
    let abbrev = |job: usize| ffxi_vocab::job_names::abbrev(job as u16);
    let mut lines = vec![value_line(
        "Jobs",
        jobs_label(
            sheet.main_job,
            sheet.main_level,
            sheet.sub_job,
            sheet.sub_level,
        ),
    )];
    if sheet.live {
        lines.push(value_line("HP", format!("{}/{}", sheet.hp, sheet.max_hp)));
        lines.push(value_line("MP", format!("{}/{}", sheet.mp, sheet.max_mp)));
    } else {
        lines.push(value_line("HP", sheet.hp.to_string()));
        lines.push(value_line("MP", sheet.mp.to_string()));
    }
    lines.push(value_line("Gil", sheet.gil.to_string()));
    let levels: Vec<String> = sheet
        .job_levels
        .iter()
        .enumerate()
        .filter(|(_, level)| **level > 0)
        .filter_map(|(job, level)| Some(format!("{} {level}", abbrev(job)?)))
        .collect();
    if !levels.is_empty() {
        lines.push(String::new());
        lines.extend(levels.chunks(3).map(|row| row.join("   ")));
    }
    lines.push(String::new());
    if sheet.live {
        for (name, value) in ATTRIBUTES.iter().zip(&sheet.stats) {
            lines.push(value_line(name, value.to_string()));
        }
    } else {
        lines.push("Bring the character along\nto see its attributes.".to_string());
    }
    lines.join("\n")
}

fn gear_text(sheet: &CompanionSheet) -> String {
    GEAR_LABELS
        .iter()
        .zip(&sheet.equipment)
        .map(|(label, item)| {
            let name = match item {
                0 => "-".to_string(),
                item => item_name(*item),
            };
            format!("{label}\n  {name}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The lines of the bags: the name of each bag that has an item, then its items.
fn item_lines(sheet: &CompanionSheet) -> Vec<String> {
    let mut lines = Vec::new();
    for bag in &sheet.bags {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        let name = BAG_NAMES
            .get(usize::from(bag.container))
            .map_or_else(|| format!("Bag {}", bag.container), |name| name.to_string());
        lines.push(format!("{name} ({})", bag.items.len()));
        for item in &bag.items {
            let name = item_name(item.item_id);
            lines.push(match item.quantity {
                0 | 1 => format!("  {name}"),
                quantity => format!("  {name} x{quantity}"),
            });
        }
    }
    lines
}

/// The lines of one column of the bags. The last column says how many lines did not fit.
fn item_column(lines: &[String], column: usize) -> String {
    let shown = ITEM_LINES * ITEM_COLUMNS;
    let start = column * ITEM_LINES;
    let mut text: Vec<String> = lines
        .iter()
        .take(shown)
        .skip(start)
        .take(ITEM_LINES)
        .cloned()
        .collect();
    if column + 1 == ITEM_COLUMNS && lines.len() > shown {
        text.push(format!("and {} more lines", lines.len() - shown));
    }
    text.join("\n")
}

fn picked_entry(book: &CompanionBook, ui: &CompanionsUi) -> Option<CompanionEntry> {
    let picked = ui.picked?;
    book.roster
        .iter()
        .find(|entry| entry.char_id == picked)
        .cloned()
}

/// The command for a button of the window, for the character that the player picked.
fn command(button: CompanionsButton, entry: &CompanionEntry) -> Option<AgentCommand> {
    let request = match (button, standing(entry)) {
        (CompanionsButton::Summon, Standing::Away) => CompanionRequest::Summon {
            char_id: entry.char_id,
        },
        (CompanionsButton::Dismiss, Standing::WithYou) => CompanionRequest::Dismiss,
        (CompanionsButton::Control, Standing::WithYou) => {
            return Some(AgentCommand::SwapControl {
                char_id: entry.char_id,
                name: entry.name.clone(),
            })
        }
        _ => return None,
    };
    Some(AgentCommand::Companion { request })
}

#[allow(clippy::too_many_arguments)]
pub fn companions_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    cmd_tx: Option<Res<CommandTx>>,
    buttons: Query<&CompanionsButton>,
    mut ui: ResMut<CompanionsUi>,
    mut focus: ResMut<TextFocus>,
    mut own: Local<Option<u32>>,
    mut seen: Local<Vec<CompanionEntry>>,
) {
    let book = &scene.snapshot.companions;
    let send = |command: AgentCommand| {
        if let Some(cmd_tx) = &cmd_tx {
            let _ = cmd_tx.0.try_send(command);
        }
    };
    let ask = |request: CompanionRequest| send(AgentCommand::Companion { request });

    let mut next = *ui;
    if focus.world_has_keys() {
        if keys.just_pressed(KeyCode::KeyN) {
            next.open = !next.open;
        } else if next.open && keys.just_pressed(KeyCode::Escape) {
            // Escape closes the window, and that press does nothing else.
            next.open = false;
            focus.closed_this_frame = true;
        }
    }
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    match under
        .0
        .iter()
        .find_map(|entity| buttons.get(*entity).ok())
        .filter(|_| clicked)
    {
        Some(CompanionsButton::Toggle) => next.open = !next.open,
        Some(CompanionsButton::Close) => next.open = false,
        Some(CompanionsButton::Row(index)) => {
            if let Some(entry) = book.roster.get(*index) {
                next.picked = Some(entry.char_id);
                ask(CompanionRequest::View {
                    char_id: entry.char_id,
                });
            }
        }
        Some(button) => {
            if let Some(command) =
                picked_entry(book, &next).and_then(|entry| command(*button, &entry))
            {
                send(command);
            }
        }
        None => {}
    }

    // The list is as the server gave it. Ask again when the window opens, and when the player
    // takes control of a different character.
    let swapped = *own != scene.snapshot.self_char_id;
    *own = scene.snapshot.self_char_id;
    if next.open && (!ui.open || swapped) {
        ask(CompanionRequest::List);
        if let Some(char_id) = next.picked {
            ask(CompanionRequest::View { char_id });
        }
    }
    // A character that came or went has different attributes to show.
    if *seen != book.roster {
        seen.clone_from(&book.roster);
        if let (true, Some(char_id)) = (next.open, next.picked) {
            ask(CompanionRequest::View { char_id });
        }
    }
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

pub fn update_companions(
    scene: Res<SceneState>,
    ui: Res<CompanionsUi>,
    under: Res<UnderPointer>,
    mut window: Query<&mut Node, (With<CompanionsWindow>, Without<CompanionsButton>)>,
    mut texts: Query<(&CompanionsText, &mut Text), Without<CompanionsButton>>,
    mut buttons: Query<(
        Entity,
        &CompanionsButton,
        &mut Node,
        &mut BackgroundColor,
        &mut Text,
    )>,
) {
    if let Ok(mut window) = window.single_mut() {
        set_display(&mut window, ui.open);
    }
    let book = &scene.snapshot.companions;
    let picked = picked_entry(book, &ui);
    for (entity, button, mut node, mut fill, mut text) in &mut buttons {
        let mut wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        match button {
            CompanionsButton::Toggle | CompanionsButton::Close => {}
            CompanionsButton::Row(index) => {
                let entry = book.roster.get(*index);
                set_display(&mut node, entry.is_some());
                let label = entry.map(row_label).unwrap_or_default();
                if text.0 != label {
                    text.0 = label;
                }
                if entry.is_some_and(|entry| Some(entry.char_id) == ui.picked) {
                    wanted = ROW_PICKED;
                }
            }
            action => {
                let usable = picked
                    .as_ref()
                    .is_some_and(|entry| command(*action, entry).is_some());
                set_display(&mut node, usable);
            }
        }
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    if !ui.open {
        return;
    }
    let sheet = ui
        .picked
        .and_then(|char_id| book.sheets.iter().find(|sheet| sheet.char_id == char_id));
    let lines = sheet.map(item_lines).unwrap_or_default();
    for (block, mut text) in &mut texts {
        let value = match block {
            CompanionsText::Hint => match (&picked, book.roster.is_empty()) {
                (_, true) => NO_ROSTER.to_string(),
                (None, false) => NO_PICK.to_string(),
                (Some(entry), false) => match standing(entry) {
                    Standing::You => "You control this character.".to_string(),
                    Standing::WithYou => "This character is with you.".to_string(),
                    Standing::Away => String::new(),
                },
            },
            CompanionsText::Jobs => match (sheet, ui.picked) {
                (Some(sheet), _) => jobs_text(sheet),
                (None, Some(_)) => NO_SHEET.to_string(),
                (None, None) => String::new(),
            },
            CompanionsText::Gear => sheet.map(gear_text).unwrap_or_default(),
            CompanionsText::Items(column) => item_column(&lines, *column),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::{CompanionBag, CompanionItem};

    fn entry(is_you: bool, with_you: bool) -> CompanionEntry {
        CompanionEntry {
            char_id: 2,
            name: "Smokey".into(),
            zone: 100,
            main_job: 1,
            main_level: 20,
            sub_job: 3,
            sub_level: 10,
            is_you,
            with_you,
        }
    }

    #[test]
    fn a_row_has_the_name_the_jobs_and_the_place() {
        let away = row_label(&entry(false, false));
        assert!(away.starts_with("Smokey  WAR20/WHM10\n"), "{away}");
        assert!(away.ends_with("West Ronfaure"), "{away}");
        assert!(row_label(&entry(false, true)).ends_with("with you"));
        assert!(row_label(&entry(true, false)).ends_with("you"));
        let mut solo = entry(false, false);
        solo.sub_level = 0;
        assert!(row_label(&solo).starts_with("Smokey  WAR20\n"));
    }

    #[test]
    fn each_action_is_only_for_a_character_in_the_correct_place() {
        let away = entry(false, false);
        let with_you = entry(false, true);
        let you = entry(true, false);
        assert_eq!(
            command(CompanionsButton::Summon, &away),
            Some(AgentCommand::Companion {
                request: CompanionRequest::Summon { char_id: 2 }
            })
        );
        assert_eq!(command(CompanionsButton::Dismiss, &away), None);
        assert_eq!(command(CompanionsButton::Control, &away), None);
        assert_eq!(command(CompanionsButton::Summon, &with_you), None);
        assert_eq!(
            command(CompanionsButton::Dismiss, &with_you),
            Some(AgentCommand::Companion {
                request: CompanionRequest::Dismiss
            })
        );
        assert_eq!(
            command(CompanionsButton::Control, &with_you),
            Some(AgentCommand::SwapControl {
                char_id: 2,
                name: "Smokey".into()
            })
        );
        for button in [
            CompanionsButton::Summon,
            CompanionsButton::Dismiss,
            CompanionsButton::Control,
        ] {
            assert_eq!(command(button, &you), None);
        }
    }

    #[test]
    fn the_attributes_show_only_for_a_character_in_the_world() {
        let mut sheet = CompanionSheet {
            char_id: 2,
            hp: 127,
            mp: 21,
            main_job: 1,
            main_level: 20,
            job_levels: vec![0, 20, 0, 10],
            gil: 350,
            stats: vec![31, 22, 0, 0, 0, 0, 0],
            ..default()
        };
        let away = jobs_text(&sheet);
        assert!(
            away.contains(&value_line("HP", "127".to_string())),
            "{away}"
        );
        assert!(
            away.contains(&value_line("Gil", "350".to_string())),
            "{away}"
        );
        assert!(away.contains("WAR 20   WHM 10"), "{away}");
        assert!(!away.contains("STR"), "{away}");
        sheet.live = true;
        sheet.max_hp = 140;
        let live = jobs_text(&sheet);
        assert!(
            live.contains(&value_line("HP", "127/140".to_string())),
            "{live}"
        );
        assert!(
            live.contains(&value_line("STR", "31".to_string())),
            "{live}"
        );
    }

    #[test]
    fn the_bags_go_in_columns_and_the_last_column_counts_the_rest() {
        let items = |count: u8| -> Vec<CompanionItem> {
            (0..count)
                .map(|slot| CompanionItem {
                    slot,
                    item_id: 0,
                    quantity: 3,
                })
                .collect()
        };
        let mut sheet = CompanionSheet {
            bags: vec![CompanionBag {
                container: 0,
                items: items(2),
            }],
            ..default()
        };
        let lines = item_lines(&sheet);
        assert_eq!(lines[0], "Inventory (2)");
        assert!(lines[1].ends_with(" x3"), "{}", lines[1]);
        assert_eq!(item_column(&lines, 1), "");

        sheet.bags.push(CompanionBag {
            container: 5,
            items: items(80),
        });
        let lines = item_lines(&sheet);
        assert!(lines.contains(&"Mog Satchel (80)".to_string()));
        assert_eq!(item_column(&lines, 0).lines().count(), ITEM_LINES);
        let last = item_column(&lines, ITEM_COLUMNS - 1);
        let rest = lines.len() - ITEM_LINES * ITEM_COLUMNS;
        assert!(last.ends_with(&format!("and {rest} more lines")), "{last}");
    }
}
