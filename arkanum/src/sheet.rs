//! The character window: the jobs, the attributes and the skills. Tier: client-only.
//!
//! The C key, or the button on the screen, opens the window. The left column
//! has the jobs and the attributes of the character. The other two columns have
//! the combat skills and the magic skills that a job of the character has. The
//! server gives each value: this module shows them.

use bevy::prelude::*;
use ffxi_proto::decode::CliStatus2;
use kuluu_render::hud::style::text_font;
use kuluu_render::snapshot::resolve_self;
use kuluu_render::{MousePointer, SceneState};
use kuluu_snapshot::SceneSnapshot;

use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const WINDOW_HOME: Vec2 = Vec2::new(-330.0, -250.0);
const WINDOW_PAD_PX: f32 = 12.0;
const WINDOW_GAP_PX: f32 = 8.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 6.0;
const COLUMN_GAP_PX: f32 = 22.0;
const COLUMN_WIDTH_PX: f32 = 200.0;
const HALF_PERCENT: f32 = 50.0;
const TITLE_FONT_PX: f32 = 15.0;
const HEADING_FONT_PX: f32 = 12.0;
const TEXT_FONT_PX: f32 = 13.0;
const BUTTON_PAD_X_PX: f32 = 10.0;
const BUTTON_PAD_Y_PX: f32 = 4.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const TOGGLE_RIGHT_PX: f32 = 198.0;
const TOGGLE_BOTTOM_PX: f32 = 16.0;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const TOGGLE_LABEL: &str = "Character (C)";
const NO_DATA: &str = "The server did not give these yet.";
/// The name of a value has this many characters, so that the numbers are in one column.
const LABEL_CHARS: usize = 18;
const ATTRIBUTES: [&str; 7] = ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"];
const ELEMENTS: [&str; 8] = [
    "Fire",
    "Ice",
    "Wind",
    "Earth",
    "Lightning",
    "Water",
    "Light",
    "Dark",
];
const COMBAT_SKILLS: [std::ops::RangeInclusive<u8>; 2] = [1..=12, 25..=31];
const MAGIC_SKILLS: [std::ops::RangeInclusive<u8>; 1] = [32..=45];

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SheetUi {
    pub open: bool,
}

#[derive(Component)]
pub struct SheetWindow;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetButton {
    Toggle,
    Close,
}

/// A block of text in the window.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetText {
    Name,
    Jobs,
    Attributes,
    Combat,
    Magic,
}

fn button_node() -> Node {
    Node {
        padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
        border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
        ..default()
    }
}

fn spawn_column(row: &mut ChildSpawnerCommands, heading: &str, blocks: &[SheetText]) {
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

pub fn spawn_sheet(mut commands: Commands) {
    commands.spawn((
        SheetButton::Toggle,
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
            SheetWindow,
            UiBlock,
            Movable::at("character", WINDOW_HOME),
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
                        SheetText::Name,
                        Text::new(""),
                        text_font(TITLE_FONT_PX),
                        TextColor(palette::NOTICE),
                        Pickable::IGNORE,
                    ));
                    header.spawn((
                        SheetButton::Close,
                        button_node(),
                        BackgroundColor(BUTTON_IDLE),
                        Text::new("X"),
                        text_font(TEXT_FONT_PX),
                        TextColor(palette::TEXT),
                    ));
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
                    spawn_column(
                        row,
                        "Jobs and attributes",
                        &[SheetText::Jobs, SheetText::Attributes],
                    );
                    spawn_column(row, "Combat skills", &[SheetText::Combat]);
                    spawn_column(row, "Magic skills", &[SheetText::Magic]);
                });
        });
}

pub fn sheet_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    buttons: Query<&SheetButton>,
    mut ui: ResMut<SheetUi>,
    mut focus: ResMut<TextFocus>,
) {
    let mut open = ui.open;
    if focus.world_has_keys() {
        if keys.just_pressed(KeyCode::KeyC) {
            open = !open;
        } else if open && keys.just_pressed(KeyCode::Escape) {
            // Escape closes the window, and that press does nothing else.
            open = false;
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
        Some(SheetButton::Toggle) => open = !open,
        Some(SheetButton::Close) => open = false,
        None => {}
    }
    if ui.open != open {
        ui.open = open;
    }
}

fn value_line(label: &str, value: String) -> String {
    format!("{label:<LABEL_CHARS$}{value}")
}

/// The jobs of the character: the two jobs in use, then each job that has a level.
fn jobs_text(snap: &SceneSnapshot) -> String {
    let abbrev = |job: usize| ffxi_vocab::job_names::abbrev(job as u16);
    let mut lines = Vec::new();
    if let Some(own) = resolve_self(&snap.party, snap.self_char_id) {
        if let Some(main) = abbrev(own.main_job.into()) {
            lines.push(value_line(
                "Main job",
                format!("{main} {}", own.main_job_lv),
            ));
        }
        if let (Some(sub), true) = (abbrev(own.sub_job.into()), own.sub_job_lv > 0) {
            lines.push(value_line(
                "Support job",
                format!("{sub} {}", own.sub_job_lv),
            ));
        }
    }
    let levels: Vec<String> = snap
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
    lines.join("\n")
}

fn attributes_text(snap: &SceneSnapshot) -> String {
    let Some(stats) = &snap.stats else {
        return NO_DATA.to_string();
    };
    let base = [
        stats.str_, stats.dex, stats.vit, stats.agi, stats.int_, stats.mnd, stats.chr,
    ];
    let mut lines = vec![
        value_line("HP", stats.hp_max.to_string()),
        value_line("MP", stats.mp_max.to_string()),
        value_line("Attack", stats.attack.to_string()),
        value_line("Defense", stats.defense.to_string()),
        String::new(),
    ];
    for ((name, value), bonus) in ATTRIBUTES.iter().zip(base).zip(stats.bonus) {
        let shown = match bonus {
            0 => value.to_string(),
            bonus => format!("{value} {bonus:+}"),
        };
        lines.push(value_line(name, shown));
    }
    lines.push(String::new());
    for (name, value) in ELEMENTS.iter().zip(stats.resist) {
        lines.push(value_line(&format!("{name} res."), value.to_string()));
    }
    lines.join("\n")
}

/// The skills in the ranges that a job of the character has. A skill at its cap has a mark.
fn skills_text(skills: &[u16], ranges: &[std::ops::RangeInclusive<u8>]) -> String {
    if skills.is_empty() {
        return NO_DATA.to_string();
    }
    let lines: Vec<String> = ranges
        .iter()
        .cloned()
        .flatten()
        .filter_map(|id| {
            let raw = skills.get(id as usize).copied()?;
            if raw == CliStatus2::SKILL_ABSENT {
                return None;
            }
            let skill = CliStatus2::skill(raw);
            // A skill that no job of the character has comes as 0 with the cap flag.
            if skill.value == 0 && skill.capped {
                return None;
            }
            let name = ffxi_vocab::skill_names::lookup(id)?;
            let cap = if skill.capped { " (cap)" } else { "" };
            Some(value_line(name, format!("{}{cap}", skill.value)))
        })
        .collect();
    if lines.is_empty() {
        "None".to_string()
    } else {
        lines.join("\n")
    }
}

pub fn update_sheet(
    scene: Res<SceneState>,
    ui: Res<SheetUi>,
    under: Res<UnderPointer>,
    mut window: Query<&mut Node, With<SheetWindow>>,
    mut texts: Query<(&SheetText, &mut Text)>,
    mut buttons: Query<(Entity, &mut BackgroundColor), (With<SheetButton>, Without<SheetWindow>)>,
) {
    for (entity, mut fill) in &mut buttons {
        let wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    if let Ok(mut window) = window.single_mut() {
        let display = if ui.open {
            Display::Flex
        } else {
            Display::None
        };
        if window.display != display {
            window.display = display;
        }
    }
    if !ui.open {
        return;
    }
    let snap = &scene.snapshot;
    for (block, mut text) in &mut texts {
        let value = match block {
            SheetText::Name => snap.char_name.clone().unwrap_or_default(),
            SheetText::Jobs => jobs_text(snap),
            SheetText::Attributes => attributes_text(snap),
            SheetText::Combat => skills_text(&snap.skills, &COMBAT_SKILLS),
            SheetText::Magic => skills_text(&snap.skills, &MAGIC_SKILLS),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::CharStats;

    const SWORD: usize = 3;
    const CAP_FLAG: u16 = 0x8000;

    #[test]
    fn an_attribute_shows_its_bonus_and_a_value_with_no_bonus_does_not() {
        let mut snap = SceneSnapshot::default();
        assert_eq!(attributes_text(&snap), NO_DATA);
        snap.stats = Some(CharStats {
            str_: 12,
            dex: 9,
            hp_max: 132,
            bonus: [3, 0, 0, 0, 0, 0, -1],
            ..default()
        });
        let text = attributes_text(&snap);
        assert!(
            text.contains(&value_line("STR", "12 +3".to_string())),
            "{text}"
        );
        assert!(
            text.contains(&(value_line("DEX", "9".to_string()) + "\n")),
            "{text}"
        );
        assert!(
            text.contains(&value_line("CHR", "0 -1".to_string())),
            "{text}"
        );
        assert!(
            text.contains(&value_line("HP", "132".to_string())),
            "{text}"
        );
    }

    #[test]
    fn the_skill_list_has_the_skills_of_the_character_only() {
        assert_eq!(skills_text(&[], &COMBAT_SKILLS), NO_DATA);
        let mut skills = vec![CAP_FLAG; CliStatus2::SKILL_COUNT];
        assert_eq!(skills_text(&skills, &COMBAT_SKILLS), "None");
        skills[SWORD] = 56 | CAP_FLAG;
        skills[SWORD + 1] = CliStatus2::SKILL_ABSENT;
        let text = skills_text(&skills, &COMBAT_SKILLS);
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(text.ends_with("56 (cap)"), "{text}");
        // A skill that the character has and did not use yet is at 0, and it shows.
        skills[SWORD + 2] = 0;
        assert_eq!(skills_text(&skills, &COMBAT_SKILLS).lines().count(), 2);
    }
}
