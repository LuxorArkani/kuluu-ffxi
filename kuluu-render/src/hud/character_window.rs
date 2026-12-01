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
const COLUMN_WIDTH_PX: f32 = 198.0;
const COLUMN_GAP_PX: f32 = 10.0;
const WINDOW_PAD_PX: f32 = 30.0;
const CARD_PAD_PX: f32 = 10.0;
const CARD_RADIUS_PX: f32 = 6.0;
const CARD_GAP_PX: f32 = 10.0;
const HEADING_FONT_PX: f32 = 13.0;
const HEADING_PAD_BOTTOM_PX: f32 = 3.0;
const HEADING_BOTTOM_PX: f32 = 6.0;
const ROW_FONT_PX: f32 = 13.0;
const ROW_PAD_X_PX: f32 = 4.0;
const ROW_PAD_Y_PX: f32 = 1.0;
const ROW_RADIUS_PX: f32 = 3.0;
const BANNER_BOTTOM_PX: f32 = 10.0;
const BANNER_GAP_PX: f32 = 18.0;
const JOB_FONT_PX: f32 = 18.0;
const SUB_JOB_FONT_PX: f32 = 12.0;
const VITAL_HEIGHT_PX: f32 = 14.0;
const VITAL_GAP_PX: f32 = 4.0;
const VITAL_FONT_PX: f32 = 10.0;
const VITAL_RADIUS_PX: f32 = 3.0;
const VITAL_LABEL_WIDTH_PX: f32 = 24.0;
const HP_FILL: Color = Color::srgb(0.30, 0.66, 0.34);
const MP_FILL: Color = Color::srgb(0.28, 0.46, 0.84);
const TP_FILL: Color = Color::srgb(0.78, 0.62, 0.22);
const BONUS: Color = Color::srgb(0.50, 0.86, 0.52);
/// The fill of each second row of a list, so that the eye follows a row to its value.
const ROW_STRIPE: Color = Color::srgba(1.0, 1.0, 1.0, 0.035);
const TP_FULL: f32 = 3000.0;
const FULL_PCT: f32 = 100.0;
const EMPTY_TEXT: &str = "None";
const NO_VALUE: &str = "-";
const NO_SUB_JOB: &str = "No support job";
const MAIN_TAG: &str = "Main";
const SUB_TAG: &str = "Sub";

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

/// A text of the window that shows one value. Each text stays while the window lives.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileValue {
    MainJob,
    SubJob,
    Hp,
    Mp,
    Tp,
    ItemLevel,
    Attr(usize),
    PlayTime,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum VitalFill {
    Hp,
    Mp,
    Tp,
}

/// The rows of one section.
#[derive(Component)]
pub struct CharacterSection(StatusPage);

fn card() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(CARD_PAD_PX)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(CARD_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(palette::WELL),
        BorderColor::all(palette::SLOT_EDGE),
    )
}

fn heading(text: &str) -> impl Bundle {
    (
        Text::new(text),
        Typeface::Heading,
        style::text_font(HEADING_FONT_PX),
        TextColor(palette::HEADING),
        Node {
            padding: UiRect::bottom(Val::Px(HEADING_PAD_BOTTOM_PX)),
            margin: UiRect::bottom(Val::Px(HEADING_BOTTOM_PX)),
            border: UiRect::bottom(Val::Px(1.0)),
            ..default()
        },
        BorderColor::all(palette::SLOT_EDGE),
    )
}

fn row_node() -> Node {
    Node {
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        padding: UiRect::axes(Val::Px(ROW_PAD_X_PX), Val::Px(ROW_PAD_Y_PX)),
        border_radius: BorderRadius::all(Val::Px(ROW_RADIUS_PX)),
        ..default()
    }
}

fn stripe(index: usize) -> BackgroundColor {
    BackgroundColor(if index % 2 == 1 {
        ROW_STRIPE
    } else {
        Color::NONE
    })
}

fn row_text(text: &str, typeface: Typeface, colour: Color) -> impl Bundle {
    (
        Text::new(text),
        typeface,
        style::text_font(ROW_FONT_PX),
        TextColor(colour),
    )
}

fn column() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(CARD_GAP_PX),
        width: Val::Px(COLUMN_WIDTH_PX),
        flex_shrink: 0.0,
        ..default()
    }
}

fn spawn_profile_row(col: &mut ChildSpawnerCommands, index: usize, name: &str, part: ProfileValue) {
    col.spawn((row_node(), stripe(index))).with_children(|row| {
        row.spawn(row_text(name, Typeface::Body, palette::MUTED));
        row.spawn((
            part,
            row_text(NO_VALUE, Typeface::BodyStrong, palette::TEXT),
        ));
    });
}

fn spawn_vital(col: &mut ChildSpawnerCommands, name: &str, part: ProfileValue, fill: VitalFill) {
    let colour = match fill {
        VitalFill::Hp => HP_FILL,
        VitalFill::Mp => MP_FILL,
        VitalFill::Tp => TP_FILL,
    };
    col.spawn(Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|line| {
        line.spawn(Node {
            width: Val::Px(VITAL_LABEL_WIDTH_PX),
            ..default()
        })
        .with_children(|slot| {
            slot.spawn(row_text(name, Typeface::Body, palette::MUTED));
        });
        line.spawn((
            Node {
                flex_grow: 1.0,
                height: Val::Px(VITAL_HEIGHT_PX),
                border_radius: BorderRadius::all(Val::Px(VITAL_RADIUS_PX)),
                overflow: Overflow::clip(),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(palette::WELL),
        ))
        .with_children(|bar| {
            bar.spawn((
                fill,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    height: Val::Percent(FULL_PCT),
                    width: Val::Percent(0.0),
                    ..default()
                },
                BackgroundColor(colour),
            ));
            bar.spawn((
                part,
                Text::new(NO_VALUE),
                Typeface::BodyStrong,
                style::text_font(VITAL_FONT_PX),
                TextColor(palette::TEXT),
            ));
        });
    });
}

fn spawn_banner(window: &mut ChildSpawnerCommands) {
    window
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(BANNER_GAP_PX),
            margin: UiRect::bottom(Val::Px(BANNER_BOTTOM_PX)),
            ..default()
        })
        .with_children(|banner| {
            banner
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    width: Val::Px(COLUMN_WIDTH_PX),
                    flex_shrink: 0.0,
                    ..default()
                })
                .with_children(|jobs| {
                    jobs.spawn((
                        ProfileValue::MainJob,
                        Text::new(NO_VALUE),
                        Typeface::Title,
                        style::text_font(JOB_FONT_PX),
                        TextColor(palette::TITLE_TEXT),
                    ));
                    jobs.spawn((
                        ProfileValue::SubJob,
                        Text::new(""),
                        Typeface::Body,
                        style::text_font(SUB_JOB_FONT_PX),
                        TextColor(palette::MUTED),
                    ));
                });
            banner
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(VITAL_GAP_PX),
                    flex_grow: 1.0,
                    ..default()
                })
                .with_children(|vitals| {
                    spawn_vital(vitals, "HP", ProfileValue::Hp, VitalFill::Hp);
                    spawn_vital(vitals, "MP", ProfileValue::Mp, VitalFill::Mp);
                    spawn_vital(vitals, "TP", ProfileValue::Tp, VitalFill::Tp);
                });
        });
}

fn spawn_profile_column(body: &mut ChildSpawnerCommands) {
    body.spawn(column()).with_children(|col| {
        col.spawn(card()).with_children(|attrs| {
            attrs.spawn(heading("Attributes"));
            for (index, name) in PRIMARY_ATTRS.iter().enumerate() {
                spawn_profile_row(attrs, index, name, ProfileValue::Attr(index));
            }
        });
        col.spawn(card()).with_children(|profile| {
            profile.spawn(heading("Profile"));
            spawn_profile_row(profile, 0, "Item Level", ProfileValue::ItemLevel);
            spawn_profile_row(profile, 1, "Play Time", ProfileValue::PlayTime);
        });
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
                    spawn_banner(p);
                    p.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(COLUMN_GAP_PX),
                        ..default()
                    })
                    .with_children(|body| {
                        spawn_profile_column(body);
                        for sections in COLUMNS {
                            body.spawn(column()).with_children(|col| {
                                for (page, title) in sections.iter() {
                                    col.spawn(card()).with_children(|section| {
                                        section.spawn(heading(title));
                                        section.spawn((
                                            CharacterSection(*page),
                                            Node {
                                                flex_direction: FlexDirection::Column,
                                                ..default()
                                            },
                                        ));
                                    });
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

fn job_name(job: u8) -> Option<&'static str> {
    ffxi_vocab::job_names::lookup(u16::from(job))
}

/// The text and the colour of a value.
fn profile_text(part: ProfileValue, snap: &kuluu_snapshot::SceneSnapshot) -> (String, Color) {
    let me = crate::snapshot::resolve_self(&snap.party, snap.self_char_id);
    let stats = snap.stats.as_ref();
    let plain =
        |text: Option<String>| (text.unwrap_or_else(|| NO_VALUE.to_string()), palette::TEXT);
    match part {
        ProfileValue::MainJob => (
            me.and_then(|m| Some(format!("{} {}", job_name(m.main_job)?, m.main_job_lv)))
                .unwrap_or_else(|| NO_VALUE.to_string()),
            palette::TITLE_TEXT,
        ),
        ProfileValue::SubJob => (
            me.filter(|m| m.sub_job != 0)
                .and_then(|m| Some(format!("{} {}", job_name(m.sub_job)?, m.sub_job_lv)))
                .unwrap_or_else(|| NO_SUB_JOB.to_string()),
            palette::MUTED,
        ),
        ProfileValue::Hp => plain(me.map(|m| m.hp.to_string())),
        ProfileValue::Mp => plain(me.map(|m| m.mp.to_string())),
        ProfileValue::Tp => plain(me.map(|m| m.tp.to_string())),
        ProfileValue::ItemLevel => plain(
            stats
                .filter(|s| s.item_level > 0)
                .map(|s| s.item_level.to_string()),
        ),
        ProfileValue::Attr(index) => {
            let base = stats.and_then(|s| status_panel::attr_value(s, index));
            let bonus = stats.and_then(|s| s.bonus.get(index).copied()).unwrap_or(0);
            match base {
                Some(base) if bonus != 0 => (format!("{base} {bonus:+}"), BONUS),
                Some(base) => (base.to_string(), palette::TEXT),
                None => (NO_VALUE.to_string(), palette::TEXT),
            }
        }
        ProfileValue::PlayTime => (play_time_text(snap.play_time_s), palette::TEXT),
    }
}

/// The names of the main job and the support job, to mark their rows in the job list.
type OwnJobs = (Option<&'static str>, Option<&'static str>);

fn own_jobs(snap: &kuluu_snapshot::SceneSnapshot) -> OwnJobs {
    let me = crate::snapshot::resolve_self(&snap.party, snap.self_char_id);
    (
        me.and_then(|m| job_name(m.main_job)),
        me.filter(|m| m.sub_job != 0)
            .and_then(|m| job_name(m.sub_job)),
    )
}

fn spawn_section_rows(section: &mut ChildSpawnerCommands, rows: &[StatusPageRow], jobs: OwnJobs) {
    if rows.is_empty() {
        section.spawn(row_text(EMPTY_TEXT, Typeface::Body, palette::FAINT));
        return;
    }
    for (index, row) in rows.iter().enumerate() {
        let tag = if jobs.0 == Some(row.label.as_str()) {
            Some(MAIN_TAG)
        } else if jobs.1 == Some(row.label.as_str()) {
            Some(SUB_TAG)
        } else {
            None
        };
        let fill = match tag {
            Some(MAIN_TAG) => BackgroundColor(palette::SELECT_BG),
            Some(_) => BackgroundColor(palette::TITLE_BAR_BG),
            None => stripe(index),
        };
        section.spawn((row_node(), fill)).with_children(|line| {
            let name = match tag {
                Some(tag) => format!("{}  ({tag})", row.label),
                None => row.label.clone(),
            };
            let name_colour = if tag.is_some() {
                palette::SELECT_TEXT
            } else {
                palette::MUTED
            };
            line.spawn(row_text(&name, Typeface::Body, name_colour));
            let colour = if row.capped {
                status_panel::PAGE_CAPPED
            } else if row.value == "0" {
                palette::FAINT
            } else {
                palette::TEXT
            };
            line.spawn(row_text(&row.value, Typeface::BodyStrong, colour));
        });
    }
}

/// Shows the window. A value changes in place. The rows of a section are made again only when
/// the data of the section changes.
#[allow(clippy::type_complexity)]
pub fn update_character_window(
    open: Res<CharacterWindowOpen>,
    state: Res<SceneState>,
    overlay: Res<ActiveOverlay>,
    mut layers: ResMut<window::HudWindowStack>,
    mut window_q: Query<(Entity, &mut Node), With<CharacterWindow>>,
    mut title_q: Query<&mut Text, (With<CharacterTitle>, Without<ProfileValue>)>,
    mut values: Query<(&ProfileValue, &mut Text, &mut TextColor), Without<CharacterTitle>>,
    mut fills: Query<(&VitalFill, &mut Node), Without<CharacterWindow>>,
    sections: Query<(Entity, &CharacterSection)>,
    mut shown: Local<Vec<(StatusPage, Vec<StatusPageRow>, OwnJobs)>>,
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
    let me = crate::snapshot::resolve_self(&snap.party, snap.self_char_id);
    if let Ok(mut title) = title_q.single_mut() {
        let want = me
            .and_then(|m| m.name.clone())
            .or_else(|| snap.char_name.clone())
            .unwrap_or_else(|| WINDOW_TITLE.to_string());
        if **title != want {
            **title = want;
        }
    }
    for (part, mut text, mut colour) in &mut values {
        let (want, tint) = profile_text(*part, snap);
        if **text != want {
            **text = want;
        }
        if colour.0 != tint {
            colour.0 = tint;
        }
    }
    for (fill, mut node) in &mut fills {
        let pct = me.map_or(0.0, |m| match fill {
            VitalFill::Hp => f32::from(m.hp_pct),
            VitalFill::Mp => f32::from(m.mp_pct),
            VitalFill::Tp => m.tp as f32 / TP_FULL * FULL_PCT,
        });
        let width = Val::Percent(pct.clamp(0.0, FULL_PCT));
        if node.width != width {
            node.width = width;
        }
    }
    let jobs = own_jobs(snap);
    for (entity, section) in &sections {
        let rows = status_panel::status_page_rows(section.0, &overlay, snap);
        let marks = if section.0 == StatusPage::JobLevels {
            jobs
        } else {
            (None, None)
        };
        let built = shown.iter_mut().find(|(page, _, _)| *page == section.0);
        match built {
            Some((_, built, marked)) if *built == rows && *marked == marks => continue,
            Some((_, built, marked)) => {
                built.clone_from(&rows);
                *marked = marks;
            }
            None => shown.push((section.0, rows.clone(), marks)),
        }
        commands
            .entity(entity)
            .despawn_related::<Children>()
            .with_children(|section| spawn_section_rows(section, &rows, marks));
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
