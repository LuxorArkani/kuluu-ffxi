//! The Character window of the grouped HUD: the profile, the job levels, and
//! the skills of the character in one window. Tier: client-only.

use bevy::prelude::*;

use crate::hud::menu::root_grouped;
use crate::hud::overlay::ActiveOverlay;
use crate::hud::status_panel::{self, StatusPage, StatusPageRow, PRIMARY_ATTRS};
use crate::hud::style;
use crate::hud::window::{self, palette, HudWindow, HudWindowCloseRequested, HudWindowName};
use crate::input_mode::InputMode;
use crate::keybinds::{Bindings, KeyBind};
use crate::snapshot::SceneState;
use crate::ui_font::Typeface;

/// The key that opens and closes the window, when no action has the key.
const CHARACTER_KEY: KeyCode = KeyCode::KeyC;

const WINDOW_NAME: &str = "character";
const WINDOW_TITLE: &str = "Character";
const COLUMN_WIDTH_PX: f32 = 168.0;
const COLUMN_GAP_PX: f32 = 18.0;
const WINDOW_PAD_PX: f32 = 30.0;
const HEADING_FONT_PX: f32 = 14.0;
const HEADING_BOTTOM_PX: f32 = 4.0;
const SECTION_TOP_PX: f32 = 12.0;
const ROW_FONT_PX: f32 = 13.0;
const ROW_GAP_PX: f32 = 3.0;
const EMPTY_TEXT: &str = "None";
const NO_VALUE: &str = "-";

/// The sections in each column after the profile column.
const COLUMNS: &[&[(StatusPage, &str)]] = &[
    &[(StatusPage::JobLevels, "Job Levels")],
    &[(StatusPage::CombatSkill, "Combat Skills")],
    &[
        (StatusPage::MagicSkill, "Magic Skills"),
        (StatusPage::CraftSkill, "Craft Skills"),
    ],
];

#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CharacterWindowOpen(pub bool);

#[derive(Component)]
pub struct CharacterWindow;

#[derive(Component)]
pub struct CharacterTitle;

/// A value of the profile column. Each value stays while the window lives.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileValue {
    Hp,
    Mp,
    Tp,
    ItemLevel,
    Attr(usize),
    PlayTime,
}

/// The rows of one section.
#[derive(Component)]
pub struct CharacterSection(StatusPage);

fn heading(text: &str, top_px: f32) -> impl Bundle {
    (
        Text::new(text),
        Typeface::Heading,
        style::text_font(HEADING_FONT_PX),
        TextColor(palette::HEADING),
        Node {
            margin: UiRect {
                top: Val::Px(top_px),
                bottom: Val::Px(HEADING_BOTTOM_PX),
                ..default()
            },
            ..default()
        },
    )
}

fn row_node() -> Node {
    Node {
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    }
}

fn label(text: &str) -> impl Bundle {
    (
        Text::new(text),
        Typeface::Body,
        style::text_font(ROW_FONT_PX),
        TextColor(palette::MUTED),
    )
}

fn value(text: &str, colour: Color) -> impl Bundle {
    (
        Text::new(text),
        Typeface::BodyStrong,
        style::text_font(ROW_FONT_PX),
        TextColor(colour),
    )
}

fn column() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(ROW_GAP_PX),
        width: Val::Px(COLUMN_WIDTH_PX),
        flex_shrink: 0.0,
        ..default()
    }
}

fn spawn_profile_row(col: &mut ChildSpawnerCommands, name: &str, part: ProfileValue) {
    col.spawn(row_node()).with_children(|row| {
        row.spawn(label(name));
        row.spawn((part, value(NO_VALUE, palette::TEXT)));
    });
}

fn spawn_profile_column(body: &mut ChildSpawnerCommands) {
    body.spawn(column()).with_children(|col| {
        col.spawn(heading("Profile", 0.0));
        spawn_profile_row(col, "HP", ProfileValue::Hp);
        spawn_profile_row(col, "MP", ProfileValue::Mp);
        spawn_profile_row(col, "TP", ProfileValue::Tp);
        spawn_profile_row(col, "Item Level", ProfileValue::ItemLevel);
        spawn_profile_row(col, "Play Time", ProfileValue::PlayTime);
        col.spawn(heading("Attributes", SECTION_TOP_PX));
        for (index, name) in PRIMARY_ATTRS.iter().enumerate() {
            spawn_profile_row(col, name, ProfileValue::Attr(index));
        }
    });
}

pub fn spawn_character_window(mut commands: Commands) {
    if !root_grouped() {
        return;
    }
    let (mut container, pick) = window::top_anchored_container();
    container.display = Display::Flex;
    commands
        .spawn((crate::components::InGameEntity, container, pick))
        .with_children(|screen| {
            let (mut frame, bg, border) = window::window_frame();
            let columns = (COLUMNS.len() + 1) as f32;
            frame.width = Val::Px(
                columns * COLUMN_WIDTH_PX + (columns - 1.0) * COLUMN_GAP_PX + WINDOW_PAD_PX,
            );
            frame.display = Display::None;
            screen
                .spawn((
                    CharacterWindow,
                    HudWindow::at(Vec2::ZERO),
                    HudWindowName(WINDOW_NAME),
                    frame,
                    bg,
                    border,
                ))
                .with_children(|p| {
                    window::spawn_title_bar(p, (CharacterTitle, Text::new(WINDOW_TITLE)));
                    p.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(COLUMN_GAP_PX),
                        ..default()
                    })
                    .with_children(|body| {
                        spawn_profile_column(body);
                        for sections in COLUMNS {
                            body.spawn(column()).with_children(|col| {
                                for (index, (page, title)) in sections.iter().enumerate() {
                                    let top = if index == 0 { 0.0 } else { SECTION_TOP_PX };
                                    col.spawn(heading(title, top));
                                    col.spawn((
                                        CharacterSection(*page),
                                        Node {
                                            flex_direction: FlexDirection::Column,
                                            row_gap: Val::Px(ROW_GAP_PX),
                                            ..default()
                                        },
                                    ));
                                }
                            });
                        }
                    });
                });
        });
}

/// The key and the close button open and close the window.
pub fn character_window_toggle_system(
    keys: Res<ButtonInput<KeyCode>>,
    bindings: Res<Bindings>,
    mode: Res<InputMode>,
    mut closes: MessageReader<HudWindowCloseRequested>,
    windows: Query<(), With<CharacterWindow>>,
    mut open: ResMut<CharacterWindowOpen>,
) {
    if closes.read().any(|close| windows.contains(close.window)) && open.0 {
        open.0 = false;
    }
    if !root_grouped() || !matches!(*mode, InputMode::World) || !keys.just_pressed(CHARACTER_KEY) {
        return;
    }
    if bindings
        .iter()
        .any(|(_, bind)| bind == KeyBind::new(CHARACTER_KEY))
    {
        return;
    }
    open.0 = !open.0;
}

/// The play time as days, hours and minutes.
fn play_time_text(total_secs: u64) -> String {
    const SECS_PER_MINUTE: u64 = 60;
    const SECS_PER_HOUR: u64 = 3_600;
    const SECS_PER_DAY: u64 = 86_400;
    let days = total_secs / SECS_PER_DAY;
    let hours = (total_secs % SECS_PER_DAY) / SECS_PER_HOUR;
    let mins = (total_secs % SECS_PER_HOUR) / SECS_PER_MINUTE;
    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

fn profile_text(part: ProfileValue, snap: &kuluu_snapshot::SceneSnapshot) -> String {
    let me = crate::snapshot::resolve_self(&snap.party, snap.self_char_id);
    let stats = snap.stats.as_ref();
    let text = match part {
        ProfileValue::Hp => me.map(|m| m.hp.to_string()),
        ProfileValue::Mp => me.map(|m| m.mp.to_string()),
        ProfileValue::Tp => me.map(|m| m.tp.to_string()),
        ProfileValue::ItemLevel => stats
            .filter(|s| s.item_level > 0)
            .map(|s| s.item_level.to_string()),
        ProfileValue::Attr(index) => stats.and_then(|s| {
            let base = status_panel::attr_value(s, index)?;
            let bonus = s.bonus.get(index).copied().unwrap_or(0);
            Some(if bonus != 0 {
                format!("{base} {bonus:+}")
            } else {
                base.to_string()
            })
        }),
        ProfileValue::PlayTime => Some(play_time_text(snap.play_time_s)),
    };
    text.unwrap_or_else(|| NO_VALUE.to_string())
}

fn spawn_section_rows(section: &mut ChildSpawnerCommands, rows: &[StatusPageRow]) {
    if rows.is_empty() {
        section.spawn(label(EMPTY_TEXT));
        return;
    }
    for row in rows {
        section.spawn(row_node()).with_children(|line| {
            line.spawn(label(&row.label));
            let colour = if row.capped {
                status_panel::PAGE_CAPPED
            } else {
                palette::TEXT
            };
            line.spawn(value(&row.value, colour));
        });
    }
}

/// Shows the window. A profile value changes in place. The rows of a section are made again only
/// when the data of the section changes.
pub fn update_character_window(
    open: Res<CharacterWindowOpen>,
    state: Res<SceneState>,
    overlay: Res<ActiveOverlay>,
    mut layers: ResMut<window::HudWindowStack>,
    mut window_q: Query<(Entity, &mut Node), With<CharacterWindow>>,
    mut title_q: Query<&mut Text, (With<CharacterTitle>, Without<ProfileValue>)>,
    mut values: Query<(&ProfileValue, &mut Text), Without<CharacterTitle>>,
    sections: Query<(Entity, &CharacterSection)>,
    mut shown: Local<Vec<(StatusPage, Vec<StatusPageRow>)>>,
    mut commands: Commands,
) {
    let Ok((window, mut node)) = window_q.single_mut() else {
        shown.clear();
        return;
    };
    if !open.0 {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    }
    if node.display != Display::Flex {
        node.display = Display::Flex;
        commands.entity(window).insert(GlobalZIndex(layers.raise()));
    }
    let snap = &state.snapshot;
    if let Ok(mut title) = title_q.single_mut() {
        let me = crate::snapshot::resolve_self(&snap.party, snap.self_char_id);
        let want = status_panel::profile_header(snap, me);
        if **title != want {
            **title = want;
        }
    }
    for (part, mut text) in &mut values {
        let want = profile_text(*part, snap);
        if **text != want {
            **text = want;
        }
    }
    for (entity, section) in &sections {
        let rows = status_panel::status_page_rows(section.0, &overlay, snap);
        let built = shown.iter_mut().find(|(page, _)| *page == section.0);
        match built {
            Some((_, built)) if *built == rows => continue,
            Some((_, built)) => built.clone_from(&rows),
            None => shown.push((section.0, rows.clone())),
        }
        commands
            .entity(entity)
            .despawn_related::<Children>()
            .with_children(|section| spawn_section_rows(section, &rows));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_time_text_uses_the_largest_unit_that_is_not_zero() {
        assert_eq!(play_time_text(59), "0m");
        assert_eq!(play_time_text(3_660), "1h 1m");
        assert_eq!(play_time_text(90_061), "1d 1h 1m");
    }
}
