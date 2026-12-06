//! The companions window: the characters of the account. Tier: enhanced.
//!
//! The N key, or the button on the screen, opens the window. The left side has
//! the characters of the account of the player. A click on a character shows
//! its jobs, its attributes, its equipment and its bags, and gives the actions
//! for it: bring it as the companion, send it away, or take control of it. The
//! pointer on an item shows its description. The server module does each
//! action and gives each value: this module asks and shows. The window has a
//! second pane for the rules of the character, which `rules.rs` fills.

use bevy::prelude::*;
use ffxi_vocab::gil::group_digits;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::action_bar::{SlotIcon, SlotIconLoader};
use kuluu_render::hud::delivery::current_gil;
use kuluu_render::hud::item_dat_root::{ItemDatRoot, ItemIconCache};
use kuluu_render::hud::item_ui::focus_detail;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{CompanionBag, CompanionBook, CompanionEntry, CompanionSheet};

use crate::options::{WindowInput, WindowKey};
use crate::targeting::Notice;
use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const WINDOW_HOME: Vec2 = Vec2::new(-500.0, -310.0);
const WINDOW_PAD_PX: f32 = 12.0;
const WINDOW_GAP_PX: f32 = 8.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 6.0;
const COLUMN_GAP_PX: f32 = 16.0;
const ROSTER_WIDTH_PX: f32 = 200.0;
const SHEET_WIDTH_PX: f32 = 200.0;
const HALF_PERCENT: f32 = 50.0;
const FULL_PERCENT: f32 = 100.0;
const TITLE_FONT_PX: f32 = 15.0;
const NAME_FONT_PX: f32 = 18.0;
const HEADING_FONT_PX: f32 = 12.0;
const TEXT_FONT_PX: f32 = 13.0;
const LABEL_FONT_PX: f32 = 10.0;
const COUNT_FONT_PX: f32 = 11.0;
const BUTTON_PAD_X_PX: f32 = 10.0;
const BUTTON_PAD_Y_PX: f32 = 4.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const ROW_GAP_PX: f32 = 3.0;
const BAR_HEIGHT_PX: f32 = 16.0;
const CHIP_WIDTH_PX: f32 = 62.0;
const CHIP_PAD_PX: f32 = 3.0;
const ATTRIBUTE_WIDTH_PX: f32 = 46.0;
const ATTRIBUTE_PAD_PX: f32 = 4.0;
const CELL_PX: f32 = 38.0;
const CELL_GAP_PX: f32 = 3.0;
const CELL_RADIUS_PX: f32 = 4.0;
const ICON_PX: f32 = 32.0;
const GEAR_CELL_PX: f32 = 46.0;
const GEAR_COLUMNS: usize = 4;
const GEAR_SLOTS: usize = 16;
const BAG_COLUMNS: usize = 8;
/// The largest bag that the server gives.
const BAG_CELLS: usize = 80;
const DETAIL_HEIGHT_PX: f32 = 92.0;
const DETAIL_PAD_PX: f32 = 8.0;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const CELL_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.14);
const ROW_PICKED: Color = Color::srgba(0.98, 0.86, 0.52, 0.22);
const SUB_JOB_FILL: Color = Color::srgba(0.62, 0.80, 0.98, 0.18);
const MANA: Color = Color::srgb(0.25, 0.45, 0.80);
const TITLE: &str = "Companions";
const NO_ROSTER: &str = "The server did not give the characters yet.";
const NO_PICK: &str = "Click a character to see it.";
const NO_SHEET: &str = "The server did not give this character yet.";
const NOT_LIVE: &str = "Bring the character along to see its attributes.";
const DETAIL_HINT: &str = "Put the pointer on an item to see it. To wear an item, click it, then click a gear slot. Right-click a gear slot to take off its item.";
const UNKNOWN_AREA: &str = "Unknown area";
/// The window has a row for each character of an account at most.
const ROSTER_ROWS: usize = 16;
/// The most characters that can get an item: the team without the character that has it.
const GIVE_TARGETS: usize = 5;
/// The container of the temporary items. A character can not give them.
const TEMPORARY_BAG: u8 = 3;
const GIVE_NOT_HERE: &str = "That character is not with you.";
const GIVE_NO_ITEM: &str = "The character wears or uses that item.";
const GIVE_NO_ROOM: &str = "The other character has no room for it, or has one already.";
/// The largest job number of the server.
const JOBS: usize = 23;
const ATTRIBUTES: [&str; 7] = ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"];
/// The equipment slots in the order of the window, one group in each row: weapons, head, body,
/// legs. Each number is the slot number of the server.
const GEAR_ORDER: [u8; GEAR_SLOTS] = [0, 1, 2, 3, 4, 9, 11, 12, 5, 6, 13, 14, 15, 10, 7, 8];
/// The label of each equipment slot, by the slot number of the server.
const GEAR_LABELS: [&str; GEAR_SLOTS] = [
    "Main", "Sub", "Ranged", "Ammo", "Head", "Body", "Hands", "Legs", "Feet", "Neck", "Waist",
    "Ear", "Ear", "Ring", "Ring", "Back",
];
/// The name of each bag, by the container number of the server.
const BAG_NAMES: [&str; 17] = [
    "Inventory",
    "Safe",
    "Storage",
    "Temporary",
    "Locker",
    "Satchel",
    "Sack",
    "Case",
    "Wardrobe",
    "Safe 2",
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
    /// The container number of the bag that the right side shows.
    pub bag: u8,
    pub pane: Pane,
    /// The item that the player selected in the bag: its container, its slot and its number.
    pub item: Option<(u8, u8, u16)>,
}

/// What the right side of the window shows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Character,
    Rules,
}

/// A part of the window that shows only with the sheet, the equipment and the bags.
#[derive(Component)]
pub struct CharacterPart;

#[derive(Component)]
pub struct CompanionsWindow;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionsButton {
    Close,
    /// One row of the list of characters.
    Row(usize),
    Summon,
    Dismiss,
    Control,
    /// The tab of one bag, by the container number of the server.
    Bag(u8),
    Pane(Pane),
    /// Give the selected item to one of the other characters that are in the world.
    Give(usize),
}

/// A text in the window that changes.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionsText {
    Hint,
    Name,
    Jobs,
    Hp,
    Mp,
    Gil,
    /// The level of one job, by the job number minus one.
    Chip(usize),
    AttributeHint,
    Attribute(usize),
    /// The quantity in one cell of the bag.
    Count(usize),
    DetailName,
    DetailBody,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    Hp,
    Mp,
}

/// The part of the window that shows only when the character is in the world.
#[derive(Component)]
pub struct AttributeRow;

/// A cell of the equipment, by the slot number of the server.
#[derive(Component)]
pub struct GearCell(u8);

#[derive(Component)]
pub struct GearIcon(u8);

/// A cell of the bag, by its place in the window.
#[derive(Component)]
pub struct BagCell(usize);

#[derive(Component)]
pub struct BagIcon(usize);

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

fn spawn_heading(parent: &mut ChildSpawnerCommands, heading: &str) {
    parent.spawn((
        Text::new(heading),
        text_font(HEADING_FONT_PX),
        TextColor(palette::MUTED),
        Pickable::IGNORE,
    ));
}

fn spawn_text(
    parent: &mut ChildSpawnerCommands,
    text: CompanionsText,
    font_px: f32,
    colour: Color,
) {
    parent.spawn((
        text,
        Text::new(""),
        text_font(font_px),
        TextColor(colour),
        Pickable::IGNORE,
    ));
}

fn column_node(width_px: f32) -> Node {
    Node {
        width: Val::Px(width_px),
        flex_direction: FlexDirection::Column,
        flex_shrink: 0.0,
        row_gap: Val::Px(WINDOW_GAP_PX),
        ..default()
    }
}

fn grid_width(columns: usize, cell_px: f32) -> f32 {
    columns as f32 * (cell_px + CELL_GAP_PX)
}

fn wrap_node() -> Node {
    Node {
        flex_wrap: FlexWrap::Wrap,
        align_content: AlignContent::FlexStart,
        column_gap: Val::Px(CELL_GAP_PX),
        row_gap: Val::Px(CELL_GAP_PX),
        ..default()
    }
}

fn cell_node(size_px: f32) -> Node {
    Node {
        width: Val::Px(size_px),
        height: Val::Px(size_px),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(Val::Px(CELL_RADIUS_PX)),
        ..default()
    }
}

fn icon_node() -> Node {
    Node {
        width: Val::Px(ICON_PX),
        height: Val::Px(ICON_PX),
        flex_shrink: 0.0,
        ..default()
    }
}

/// A bar with its value in the middle.
fn spawn_bar(parent: &mut ChildSpawnerCommands, bar: Bar, text: CompanionsText, colour: Color) {
    parent
        .spawn((
            Node {
                height: Val::Px(BAR_HEIGHT_PX),
                border_radius: BorderRadius::all(Val::Px(CELL_RADIUS_PX)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(palette::WELL),
            Pickable::IGNORE,
        ))
        .with_children(|well| {
            well.spawn((
                bar,
                Node {
                    width: Val::Percent(0.0),
                    height: Val::Percent(FULL_PERCENT),
                    ..default()
                },
                BackgroundColor(colour),
                Pickable::IGNORE,
            ));
            well.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(FULL_PERCENT),
                    height: Val::Percent(FULL_PERCENT),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|middle| spawn_text(middle, text, COUNT_FONT_PX, palette::TEXT));
        });
}

fn spawn_roster(row: &mut ChildSpawnerCommands) {
    row.spawn((
        Node {
            row_gap: Val::Px(ROW_GAP_PX),
            ..column_node(ROSTER_WIDTH_PX)
        },
        Pickable::IGNORE,
    ))
    .with_children(|list| {
        spawn_heading(list, "Characters of the account");
        for index in 0..ROSTER_ROWS {
            spawn_button(list, CompanionsButton::Row(index), "");
        }
        spawn_text(list, CompanionsText::Hint, TEXT_FONT_PX, palette::MUTED);
        list.spawn((
            Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(WINDOW_GAP_PX),
                row_gap: Val::Px(ROW_GAP_PX),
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
}

fn spawn_sheet(row: &mut ChildSpawnerCommands) {
    row.spawn((column_node(SHEET_WIDTH_PX), Pickable::IGNORE))
        .with_children(|sheet| {
            spawn_text(sheet, CompanionsText::Name, NAME_FONT_PX, palette::NOTICE);
            spawn_text(sheet, CompanionsText::Jobs, TEXT_FONT_PX, palette::TEXT);
            spawn_bar(sheet, Bar::Hp, CompanionsText::Hp, palette::HEALTH);
            spawn_bar(sheet, Bar::Mp, CompanionsText::Mp, MANA);
            spawn_text(sheet, CompanionsText::Gil, TEXT_FONT_PX, palette::TEXT);
            spawn_heading(sheet, "Job levels");
            sheet
                .spawn((wrap_node(), Pickable::IGNORE))
                .with_children(|chips| {
                    for chip in 0..JOBS {
                        chips.spawn((
                            CompanionsText::Chip(chip),
                            Node {
                                display: Display::None,
                                width: Val::Px(CHIP_WIDTH_PX),
                                padding: UiRect::all(Val::Px(CHIP_PAD_PX)),
                                border_radius: BorderRadius::all(Val::Px(CELL_RADIUS_PX)),
                                ..default()
                            },
                            BackgroundColor(palette::WELL),
                            Text::new(""),
                            text_font(HEADING_FONT_PX),
                            TextColor(palette::TEXT),
                            Pickable::IGNORE,
                        ));
                    }
                });
            spawn_heading(sheet, "Attributes");
            spawn_text(
                sheet,
                CompanionsText::AttributeHint,
                HEADING_FONT_PX,
                palette::MUTED,
            );
            sheet
                .spawn((AttributeRow, wrap_node(), Pickable::IGNORE))
                .with_children(|cells| {
                    for (index, name) in ATTRIBUTES.iter().enumerate() {
                        cells
                            .spawn((
                                Node {
                                    width: Val::Px(ATTRIBUTE_WIDTH_PX),
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    padding: UiRect::all(Val::Px(ATTRIBUTE_PAD_PX)),
                                    border_radius: BorderRadius::all(Val::Px(CELL_RADIUS_PX)),
                                    ..default()
                                },
                                BackgroundColor(palette::WELL),
                                Pickable::IGNORE,
                            ))
                            .with_children(|cell| {
                                cell.spawn((
                                    Text::new(*name),
                                    text_font(LABEL_FONT_PX),
                                    TextColor(palette::MUTED),
                                    Pickable::IGNORE,
                                ));
                                spawn_text(
                                    cell,
                                    CompanionsText::Attribute(index),
                                    TEXT_FONT_PX,
                                    palette::TEXT,
                                );
                            });
                    }
                });
        });
}

fn spawn_gear(row: &mut ChildSpawnerCommands) {
    row.spawn((
        column_node(grid_width(GEAR_COLUMNS, GEAR_CELL_PX)),
        Pickable::IGNORE,
    ))
    .with_children(|column| {
        spawn_heading(column, "Equipment");
        column
            .spawn((wrap_node(), Pickable::IGNORE))
            .with_children(|grid| {
                for slot in GEAR_ORDER {
                    grid.spawn((
                        GearCell(slot),
                        cell_node(GEAR_CELL_PX),
                        BackgroundColor(palette::WELL),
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
                            Node {
                                position_type: PositionType::Absolute,
                                bottom: Val::Px(0.0),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                    });
                }
            });
    });
}

fn spawn_bags(row: &mut ChildSpawnerCommands) {
    row.spawn((
        column_node(grid_width(BAG_COLUMNS, CELL_PX)),
        Pickable::IGNORE,
    ))
    .with_children(|column| {
        spawn_heading(column, "Bags");
        column
            .spawn((wrap_node(), Pickable::IGNORE))
            .with_children(|tabs| {
                for (container, name) in BAG_NAMES.iter().enumerate() {
                    spawn_button(tabs, CompanionsButton::Bag(container as u8), name);
                }
            });
        column
            .spawn((wrap_node(), Pickable::IGNORE))
            .with_children(|grid| {
                for place in 0..BAG_CELLS {
                    grid.spawn((
                        BagCell(place),
                        Node {
                            display: Display::None,
                            ..cell_node(CELL_PX)
                        },
                        BackgroundColor(palette::WELL),
                    ))
                    .with_children(|cell| {
                        cell.spawn((
                            BagIcon(place),
                            ImageNode::default(),
                            icon_node(),
                            Pickable::IGNORE,
                        ));
                        cell.spawn((
                            CompanionsText::Count(place),
                            Text::new(""),
                            text_font(COUNT_FONT_PX),
                            TextColor(palette::TEXT),
                            Node {
                                position_type: PositionType::Absolute,
                                right: Val::Px(1.0),
                                bottom: Val::Px(0.0),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                    });
                }
            });
        column
            .spawn((wrap_node(), Pickable::IGNORE))
            .with_children(|gives| {
                for target in 0..GIVE_TARGETS {
                    spawn_button(gives, CompanionsButton::Give(target), "");
                }
            });
    });
}

pub fn spawn_companions(mut commands: Commands) {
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
                    header
                        .spawn((
                            Node {
                                column_gap: Val::Px(WINDOW_GAP_PX),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|tabs| {
                            let character = CompanionsButton::Pane(Pane::Character);
                            spawn_button(tabs, character, "Character");
                            spawn_button(tabs, CompanionsButton::Pane(Pane::Rules), "Rules");
                        });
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
                    spawn_roster(row);
                    row.spawn((
                        CharacterPart,
                        Node {
                            column_gap: Val::Px(COLUMN_GAP_PX),
                            align_items: AlignItems::FlexStart,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|pane| {
                        spawn_sheet(pane);
                        spawn_gear(pane);
                        spawn_bags(pane);
                    });
                    crate::rules::spawn_rules(row);
                });
            window
                .spawn((
                    CharacterPart,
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
                    spawn_text(
                        detail,
                        CompanionsText::DetailName,
                        TEXT_FONT_PX,
                        palette::NOTICE,
                    );
                    spawn_text(
                        detail,
                        CompanionsText::DetailBody,
                        HEADING_FONT_PX,
                        palette::TEXT,
                    );
                });
        });
}

fn area_name(zone: u16) -> String {
    kuluu_nav::zone_name(zone).map_or_else(|| UNKNOWN_AREA.to_string(), crate::map::readable_name)
}

fn jobs_label(main: u8, main_level: u8, sub_job: u8, sub_level: u8) -> String {
    let abbrev = |job: u8| ffxi_vocab::job_names::abbrev(u16::from(job));
    match (abbrev(main), abbrev(sub_job)) {
        (Some(main), Some(sub)) if sub_job != NO_JOB && sub_level > 0 => {
            format!("{main}{main_level}/{sub}{sub_level}")
        }
        (Some(main), _) => format!("{main}{main_level}"),
        (None, _) => String::new(),
    }
}

/// The job number of a character that has no sub job.
const NO_JOB: u8 = 0;
/// The item number of gil, which the server gives for the slot of a character that never had
/// equipment.
const GIL_ITEM: u16 = 65535;

/// True when an equipment slot holds an item.
fn is_item(item: u16) -> bool {
    item != 0 && item != GIL_ITEM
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

/// The text of a bar and the part of it that is full. The server knows the largest value only of a
/// character that is in the world: the bar of a different character is full.
fn bar_value(sheet: &CompanionSheet, bar: Bar) -> (String, f32) {
    let (value, max) = match bar {
        Bar::Hp => (sheet.hp, sheet.max_hp),
        Bar::Mp => (sheet.mp, sheet.max_mp),
    };
    let name = match bar {
        Bar::Hp => "HP",
        Bar::Mp => "MP",
    };
    if sheet.live && max > 0 {
        let part = (f32::from(value) / f32::from(max)).clamp(0.0, 1.0);
        (format!("{name} {value} / {max}"), part)
    } else {
        (format!("{name} {value}"), 1.0)
    }
}

/// The text of the chip of one job, when the character has the job.
fn chip_label(sheet: &CompanionSheet, chip: usize) -> Option<String> {
    let job = chip + 1;
    let level = *sheet.job_levels.get(job).filter(|level| **level > 0)?;
    let abbrev = ffxi_vocab::job_names::abbrev(job as u16)?;
    Some(format!("{abbrev} {level}"))
}

fn chip_fill(sheet: &CompanionSheet, chip: usize) -> Color {
    let job = chip + 1;
    if job == usize::from(sheet.main_job) {
        ROW_PICKED
    } else if job == usize::from(sheet.sub_job) && sheet.sub_level > 0 {
        SUB_JOB_FILL
    } else {
        palette::WELL
    }
}

/// The bag that the window shows: the bag of the selected tab, or the first bag when the character
/// does not have that bag.
fn shown_bag(sheet: &CompanionSheet, wanted: u8) -> Option<&CompanionBag> {
    sheet
        .bags
        .iter()
        .find(|bag| bag.container == wanted)
        .or_else(|| sheet.bags.first())
}

pub(crate) fn picked_entry(book: &CompanionBook, ui: &CompanionsUi) -> Option<CompanionEntry> {
    let picked = ui.picked?;
    book.roster
        .iter()
        .find(|entry| entry.char_id == picked)
        .cloned()
}

fn picked_sheet<'a>(book: &'a CompanionBook, ui: &CompanionsUi) -> Option<&'a CompanionSheet> {
    let picked = ui.picked?;
    book.sheets.iter().find(|sheet| sheet.char_id == picked)
}

/// The characters that can get an item of the character `from`: each other character of the
/// account that is in the world for this client.
pub(crate) fn give_targets(book: &CompanionBook, from: u32) -> Vec<CompanionEntry> {
    book.roster
        .iter()
        .filter(|entry| (entry.is_you || entry.with_you) && entry.char_id != from)
        .take(GIVE_TARGETS)
        .cloned()
        .collect()
}

/// The characters that can get the selected item. There are none when the character that has
/// the item is not in the world, and for a temporary item.
fn give_offers(book: &CompanionBook, ui: &CompanionsUi) -> Vec<CompanionEntry> {
    match (picked_entry(book, ui), ui.item) {
        (Some(entry), Some((container, _, _)))
            if standing(&entry) != Standing::Away && container != TEMPORARY_BAG =>
        {
            give_targets(book, entry.char_id)
        }
        _ => Vec::new(),
    }
}

/// The words for an equip request that the server refused.
pub(crate) fn equip_refusal(cause: u8) -> Option<&'static str> {
    match cause {
        0 => None,
        1 => Some("That character is not with you."),
        2 => Some("That character can not change its gear now."),
        3 => Some("That is not gear that the character can wear from this bag."),
        _ => Some("The character can not wear that item in that slot."),
    }
}

pub(crate) fn give_refusal(cause: u8) -> Option<&'static str> {
    match cause {
        0 => None,
        1 => Some(GIVE_NOT_HERE),
        2 => Some(GIVE_NO_ITEM),
        _ => Some(GIVE_NO_ROOM),
    }
}

/// The command for a button of the window, for the character that the player picked.
fn command(button: CompanionsButton, entry: &CompanionEntry) -> Option<AgentCommand> {
    let request = match (button, standing(entry)) {
        (CompanionsButton::Summon, Standing::Away) => CompanionRequest::Summon {
            char_id: entry.char_id,
        },
        (CompanionsButton::Dismiss, Standing::WithYou) => CompanionRequest::Dismiss {
            char_id: entry.char_id,
        },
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
    mut input: WindowInput,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    time: Res<Time<Real>>,
    cmd_tx: Option<Res<CommandTx>>,
    buttons: Query<&CompanionsButton>,
    cells: (Query<&BagCell>, Query<&GearCell>),
    mut ui: ResMut<CompanionsUi>,
    mut focus: ResMut<TextFocus>,
    mut notice: ResMut<Notice>,
    mut own: Local<Option<u32>>,
    mut seen: Local<Vec<CompanionEntry>>,
    mut answers: Local<(u32, u32)>,
) {
    let (cells, gears) = cells;
    let (gives, equips) = &mut *answers;
    let book = &scene.snapshot.companions;
    let send = |command: AgentCommand| {
        if let Some(cmd_tx) = &cmd_tx {
            let _ = cmd_tx.0.try_send(command);
        }
    };
    let ask = |request: CompanionRequest| send(AgentCommand::Companion { request });

    let mut next = *ui;
    if input.wants(WindowKey::Companions, &focus) {
        next.open = !next.open;
    } else if next.open && input.escapes(&focus) {
        // Escape closes the window, and that press does nothing else.
        next.open = false;
        focus.closed_this_frame = true;
    }
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    match under
        .0
        .iter()
        .find_map(|entity| buttons.get(*entity).ok())
        .filter(|_| clicked)
    {
        Some(CompanionsButton::Close) => next.open = false,
        Some(CompanionsButton::Bag(container)) => {
            next.bag = *container;
            next.item = None;
        }
        Some(CompanionsButton::Pane(pane)) => next.pane = *pane,
        Some(CompanionsButton::Give(index)) => {
            let target = give_offers(book, &next).get(*index).cloned();
            if let (Some(from), Some((container, slot, _)), Some(target)) =
                (next.picked, next.item, target)
            {
                ask(CompanionRequest::Give {
                    from,
                    container,
                    slot,
                    quantity: 0,
                    to: target.char_id,
                });
            }
            next.item = None;
        }
        Some(CompanionsButton::Row(index)) => {
            if let Some(entry) = book.roster.get(*index) {
                next.item = None;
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

    // A click on an item of the bag selects it. A second click lets it go.
    let bag = picked_sheet(book, &next).and_then(|sheet| shown_bag(sheet, next.bag));
    let cell_under = under.0.iter().find_map(|entity| cells.get(*entity).ok());
    if let (true, Some(bag), Some(cell)) = (clicked && next.open, bag, cell_under) {
        if let Some(item) = bag.items.get(cell.0) {
            let key = Some((bag.container, item.slot, item.item_id));
            next.item = if next.item == key { None } else { key };
        }
    }
    let has_item = |(container, slot, item_id): (u8, u8, u16)| {
        bag.is_some_and(|bag| {
            bag.container == container
                && bag
                    .items
                    .iter()
                    .any(|item| item.slot == slot && item.item_id == item_id)
        })
    };
    if next.item.is_some_and(|item| !has_item(item)) {
        next.item = None;
    }

    // With an item selected, a click on a gear slot wears it there. A right click on a gear slot
    // takes off its item. Only a character in the world can change its gear.
    let gear_under = under.0.iter().find_map(|entity| gears.get(*entity).ok());
    let live = picked_entry(book, &next).filter(|entry| standing(entry) != Standing::Away);
    let right_clicked = mouse.just_released(MouseButton::Right);
    if let (true, Some(entry), Some(gear)) = (next.open, live, gear_under) {
        let wanted = match (clicked, right_clicked, next.item) {
            (true, _, Some((container, slot, _))) => Some((container, slot)),
            (_, true, _) => Some((0, 0)),
            _ => None,
        };
        if let Some((container, bag_slot)) = wanted {
            ask(CompanionRequest::Equip {
                char_id: entry.char_id,
                equip_slot: gear.0,
                container,
                bag_slot,
            });
            next.item = None;
        }
    }

    // The server answered a request to give an item. The sheet of the character that the
    // client controls comes only when the client asks.
    if *equips != book.equips {
        *equips = book.equips;
        if let Some(reason) = equip_refusal(book.equip_cause) {
            notice.show(reason.to_string(), time.elapsed_secs_f64());
        }
        // The server sends the sheet of a companion again. Its own character, the client asks for.
        if let (true, Some(char_id)) = (next.open, next.picked) {
            if Some(char_id) == scene.snapshot.self_char_id {
                ask(CompanionRequest::View { char_id });
            }
        }
    }
    if *gives != book.gives {
        *gives = book.gives;
        if let Some(reason) = give_refusal(book.give_cause) {
            notice.show(reason.to_string(), time.elapsed_secs_f64());
        }
        if let (true, Some(char_id)) = (next.open, next.picked) {
            ask(CompanionRequest::View { char_id });
        }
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

fn set_colour(colour: &mut Color, value: Color) {
    if *colour != value {
        *colour = value;
    }
}

fn set_icon(image: &mut ImageNode, handle: Option<Handle<Image>>) {
    let wanted = if handle.is_some() {
        Color::WHITE
    } else {
        Color::NONE
    };
    set_colour(&mut image.color, wanted);
    if let Some(handle) = handle {
        if image.image != handle {
            image.image = handle;
        }
    }
}

/// The item under the pointer: its number and its quantity.
fn item_under(
    sheet: &CompanionSheet,
    bag: Option<&CompanionBag>,
    gear_under: Option<u8>,
    cell_under: Option<usize>,
) -> Option<(u16, u16)> {
    let worn = gear_under
        .and_then(|slot| sheet.equipment.get(usize::from(slot)))
        .filter(|item| is_item(**item))
        .map(|item| (*item, 1));
    let held = cell_under
        .and_then(|place| bag?.items.get(place))
        .map(|item| (item.item_id, item.quantity));
    worn.or(held)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_companions(
    scene: Res<SceneState>,
    ui: Res<CompanionsUi>,
    under: Res<UnderPointer>,
    dat_root: Res<ItemDatRoot>,
    mut cache: ResMut<ItemIconCache>,
    gears: Query<&GearCell>,
    cells: Query<&BagCell>,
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
    let sheet = picked_sheet(book, &ui);
    let bag = sheet.and_then(|sheet| shown_bag(sheet, ui.bag));
    let offers = give_offers(book, &ui);
    for (entity, button, mut node, mut fill, mut text) in &mut buttons {
        let mut wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        match button {
            CompanionsButton::Close => {}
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
            CompanionsButton::Pane(pane) => {
                if ui.pane == *pane {
                    wanted = ROW_PICKED;
                }
            }
            CompanionsButton::Bag(container) => {
                let has = sheet
                    .is_some_and(|sheet| sheet.bags.iter().any(|bag| bag.container == *container));
                set_display(&mut node, has);
                if bag.is_some_and(|bag| bag.container == *container) {
                    wanted = ROW_PICKED;
                }
            }
            CompanionsButton::Give(index) => {
                let target = offers.get(*index);
                set_display(&mut node, target.is_some());
                let label = target
                    .map(|entry| format!("Give to {}", entry.name))
                    .unwrap_or_default();
                if text.0 != label {
                    text.0 = label;
                }
            }
            action => {
                let usable = picked
                    .as_ref()
                    .is_some_and(|entry| command(*action, entry).is_some());
                set_display(&mut node, usable);
            }
        }
        set_colour(&mut fill.0, wanted);
    }
    if !ui.open {
        return;
    }
    let gear_under = under.0.iter().find_map(|e| gears.get(*e).ok()).map(|g| g.0);
    let cell_under = under.0.iter().find_map(|e| cells.get(*e).ok()).map(|c| c.0);
    let described = sheet.and_then(|sheet| item_under(sheet, bag, gear_under, cell_under));
    let (detail_name, detail_body) = match described {
        Some((item, quantity)) => {
            let (title, lines) =
                focus_detail(Some(item), None, &scene.snapshot, &dat_root, &mut cache);
            let title = if quantity > 1 {
                format!("{title} x{quantity}")
            } else {
                title
            };
            (title, lines.join("\n"))
        }
        None => (String::new(), DETAIL_HINT.to_string()),
    };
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
            CompanionsText::Name => picked
                .as_ref()
                .map(|entry| entry.name.clone())
                .unwrap_or_default(),
            CompanionsText::Jobs => match (sheet, ui.picked) {
                (Some(sheet), _) => jobs_label(
                    sheet.main_job,
                    sheet.main_level,
                    sheet.sub_job,
                    sheet.sub_level,
                ),
                (None, Some(_)) => NO_SHEET.to_string(),
                (None, None) => String::new(),
            },
            CompanionsText::Hp => sheet
                .map(|sheet| bar_value(sheet, Bar::Hp).0)
                .unwrap_or_default(),
            CompanionsText::Mp => sheet
                .map(|sheet| bar_value(sheet, Bar::Mp).0)
                .unwrap_or_default(),
            // The account has one sum of gil. The character that the player controls holds it.
            CompanionsText::Gil => sheet
                .map(|_| {
                    format!(
                        "Account gil: {}",
                        group_digits(current_gil(&scene.snapshot))
                    )
                })
                .unwrap_or_default(),
            CompanionsText::Chip(chip) => sheet
                .and_then(|sheet| chip_label(sheet, *chip))
                .unwrap_or_default(),
            CompanionsText::AttributeHint => match sheet {
                Some(sheet) if !sheet.live => NOT_LIVE.to_string(),
                _ => String::new(),
            },
            CompanionsText::Attribute(index) => sheet
                .filter(|sheet| sheet.live)
                .and_then(|sheet| sheet.stats.get(*index))
                .map(u16::to_string)
                .unwrap_or_default(),
            CompanionsText::Count(place) => bag
                .and_then(|bag| bag.items.get(*place))
                .filter(|item| item.quantity > 1)
                .map(|item| item.quantity.to_string())
                .unwrap_or_default(),
            CompanionsText::DetailName => detail_name.clone(),
            CompanionsText::DetailBody => detail_body.clone(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

/// The bars, the chips, the icons and the cells of the window.
#[allow(clippy::type_complexity)]
pub fn update_companions_cells(
    scene: Res<SceneState>,
    ui: Res<CompanionsUi>,
    under: Res<UnderPointer>,
    mut loader: SlotIconLoader,
    mut nodes: ParamSet<(
        Query<(&Bar, &mut Node)>,
        Query<(&BagCell, &mut Node)>,
        Query<(&CompanionsText, &mut Node)>,
        Query<&mut Node, With<AttributeRow>>,
    )>,
    mut images: ParamSet<(
        Query<(&GearIcon, &mut ImageNode)>,
        Query<(&BagIcon, &mut ImageNode)>,
    )>,
    mut fills: ParamSet<(
        Query<(Entity, &GearCell, &mut BackgroundColor)>,
        Query<(Entity, &BagCell, &mut BackgroundColor)>,
        Query<(&CompanionsText, &mut BackgroundColor)>,
    )>,
) {
    if !ui.open {
        return;
    }
    let book = &scene.snapshot.companions;
    let sheet = picked_sheet(book, &ui);
    let bag = sheet.and_then(|sheet| shown_bag(sheet, ui.bag));
    let live = sheet.is_some_and(|sheet| sheet.live);

    for (bar, mut node) in &mut nodes.p0() {
        let part = sheet.map_or(0.0, |sheet| bar_value(sheet, *bar).1);
        let wanted = Val::Percent(part * FULL_PERCENT);
        if node.width != wanted {
            node.width = wanted;
        }
    }
    let shown = bag.map_or(0, |bag| bag.items.len().min(BAG_CELLS));
    for (cell, mut node) in &mut nodes.p1() {
        set_display(&mut node, cell.0 < shown);
    }
    for (text, mut node) in &mut nodes.p2() {
        match text {
            CompanionsText::Chip(chip) => {
                let has = sheet.is_some_and(|sheet| chip_label(sheet, *chip).is_some());
                set_display(&mut node, has);
            }
            CompanionsText::AttributeHint => set_display(&mut node, sheet.is_some() && !live),
            _ => {}
        }
    }
    if let Ok(mut row) = nodes.p3().single_mut() {
        set_display(&mut row, live);
    }

    for (icon, mut image) in &mut images.p0() {
        let handle = sheet
            .and_then(|sheet| sheet.equipment.get(usize::from(icon.0)))
            .filter(|item| is_item(**item))
            .and_then(|item| loader.image(SlotIcon::Item(*item)));
        set_icon(&mut image, handle);
    }
    for (icon, mut image) in &mut images.p1() {
        let handle = bag
            .and_then(|bag| bag.items.get(icon.0))
            .and_then(|item| loader.image(SlotIcon::Item(item.item_id)));
        set_icon(&mut image, handle);
    }

    for (entity, gear, mut fill) in &mut fills.p0() {
        let worn = sheet
            .and_then(|sheet| sheet.equipment.get(usize::from(gear.0)))
            .is_some_and(|item| is_item(*item));
        let wanted = if worn && under.0.contains(&entity) {
            CELL_HOVER
        } else {
            palette::WELL
        };
        set_colour(&mut fill.0, wanted);
    }
    for (entity, cell, mut fill) in &mut fills.p1() {
        let selected = bag.is_some_and(|bag| {
            bag.items
                .get(cell.0)
                .is_some_and(|item| ui.item == Some((bag.container, item.slot, item.item_id)))
        });
        let wanted = if selected {
            ROW_PICKED
        } else if under.0.contains(&entity) {
            CELL_HOVER
        } else {
            palette::WELL
        };
        set_colour(&mut fill.0, wanted);
    }
    for (text, mut fill) in &mut fills.p2() {
        if let (CompanionsText::Chip(chip), Some(sheet)) = (text, sheet) {
            set_colour(&mut fill.0, chip_fill(sheet, *chip));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::CompanionItem;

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
            stays: false,
        }
    }

    fn sheet() -> CompanionSheet {
        CompanionSheet {
            char_id: 2,
            hp: 127,
            mp: 21,
            main_job: 1,
            sub_job: 3,
            main_level: 20,
            sub_level: 10,
            job_levels: vec![0, 20, 0, 10],
            equipment: vec![0, 0, 0, 0, 0, 12600],
            gil: 350,
            ..default()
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
                request: CompanionRequest::Dismiss { char_id: 2 }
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
    fn a_bar_has_a_largest_value_only_for_a_character_in_the_world() {
        let mut sheet = sheet();
        assert_eq!(bar_value(&sheet, Bar::Hp), ("HP 127".to_string(), 1.0));
        sheet.live = true;
        sheet.max_hp = 254;
        assert_eq!(
            bar_value(&sheet, Bar::Hp),
            ("HP 127 / 254".to_string(), 0.5)
        );
        // A job with no MP has a largest value of 0.
        assert_eq!(bar_value(&sheet, Bar::Mp), ("MP 21".to_string(), 1.0));
    }

    #[test]
    fn a_chip_shows_only_for_a_job_that_the_character_has() {
        let sheet = sheet();
        assert_eq!(chip_label(&sheet, 0), Some("WAR 20".to_string()));
        assert_eq!(chip_label(&sheet, 1), None);
        assert_eq!(chip_label(&sheet, 2), Some("WHM 10".to_string()));
        assert_eq!(chip_label(&sheet, JOBS - 1), None);
        assert_eq!(chip_fill(&sheet, 0), ROW_PICKED);
        assert_eq!(chip_fill(&sheet, 2), SUB_JOB_FILL);
        assert_eq!(chip_fill(&sheet, 1), palette::WELL);
    }

    #[test]
    fn the_window_shows_the_selected_bag_or_the_first_bag() {
        let mut sheet = sheet();
        assert!(shown_bag(&sheet, 0).is_none());
        let bag = |container: u8| CompanionBag {
            container,
            items: vec![CompanionItem {
                slot: 1,
                item_id: 4096,
                quantity: 8,
            }],
        };
        sheet.bags = vec![bag(0), bag(5)];
        assert_eq!(shown_bag(&sheet, 5).map(|bag| bag.container), Some(5));
        assert_eq!(shown_bag(&sheet, 8).map(|bag| bag.container), Some(0));
    }

    #[test]
    fn the_pointer_finds_the_worn_item_and_the_bag_item() {
        let mut sheet = sheet();
        sheet.bags = vec![CompanionBag {
            container: 0,
            items: vec![CompanionItem {
                slot: 1,
                item_id: 4096,
                quantity: 8,
            }],
        }];
        let bag = sheet.bags.first();
        assert_eq!(item_under(&sheet, bag, Some(5), None), Some((12600, 1)));
        assert_eq!(item_under(&sheet, bag, Some(0), None), None);
        assert_eq!(item_under(&sheet, bag, None, Some(0)), Some((4096, 8)));
        assert_eq!(item_under(&sheet, bag, None, Some(1)), None);
    }
}
