//! The grouped Root command panel: every Root command on one centred page, in
//! columns by purpose. It replaces the paged Root pane while
//! `menu::root_grouped` is on. Tier: client-only. Each entry starts the action
//! that the paged pane starts for the same label.

use bevy::picking::events::PointerPress;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button;

use crate::hud::menu::{self, MenuRowActivated};
use crate::hud::style::{self, theme};
use crate::hud::window::{self, palette, HudWindow, HudWindowCloseRequested};
use crate::input_mode::{InputMode, MenuKind};
use crate::ui_font::Typeface;

const PANEL_TITLE: &str = "Menu";
const TITLE_FONT_PX: f32 = 16.0;
const HEADER_FONT_PX: f32 = 13.0;
const ENTRY_FONT_PX: f32 = 14.0;
const COLUMN_WIDTH_PX: f32 = 150.0;
const COLUMN_GAP_PX: f32 = 18.0;
const HEADER_GAP_PX: f32 = 3.0;
const HEADER_BOTTOM_PX: f32 = 4.0;
const ENTRY_PAD_X_PX: f32 = 8.0;
const ENTRY_PAD_Y_PX: f32 = 3.0;
const ENTRY_RADIUS_PX: f32 = 5.0;
const COLUMNS_PAD_PX: f32 = 6.0;

#[derive(Component)]
pub struct CommandMenuRoot;

#[derive(Component)]
pub struct CommandMenuPanel;

/// One command; `index` is its place in the Root entry list.
#[derive(Component)]
pub struct CommandMenuEntry {
    pub index: usize,
}

pub fn spawn_command_menu(mut commands: Commands) {
    commands
        .spawn((
            crate::components::InGameEntity,
            CommandMenuRoot,
            window::top_anchored_container(),
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    CommandMenuPanel,
                    HudWindow::default(),
                    window::HudWindowName("menu"),
                    window::window_frame(),
                ))
                .with_children(|panel| {
                    window::spawn_title_bar(
                        panel,
                        (
                            Text::new(PANEL_TITLE),
                            style::text_font(TITLE_FONT_PX),
                            TextColor(theme::TITLE),
                        ),
                    );
                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(COLUMN_GAP_PX),
                            padding: UiRect::all(Val::Px(COLUMNS_PAD_PX)),
                            ..default()
                        })
                        .with_children(spawn_columns);
                });
        });
}

fn spawn_columns(row: &mut ChildSpawnerCommands) {
    for group in menu::ROOT_GROUPS {
        let entries: Vec<(usize, &str)> = group
            .labels
            .iter()
            .filter_map(|label| menu::root_index(label).map(|index| (index, *label)))
            .collect();
        if entries.is_empty() {
            continue;
        }
        row.spawn(Node {
            flex_direction: FlexDirection::Column,
            width: Val::Px(COLUMN_WIDTH_PX),
            row_gap: Val::Px(HEADER_GAP_PX),
            ..default()
        })
        .with_children(|column| {
            column.spawn((
                Text::new(group.header.to_uppercase()),
                style::text_font(HEADER_FONT_PX),
                Typeface::Heading,
                TextColor(palette::HEADING),
                Node {
                    margin: UiRect::bottom(Val::Px(HEADER_BOTTOM_PX)),
                    ..default()
                },
            ));
            for (index, label) in entries {
                column
                    .spawn((
                        CommandMenuEntry { index },
                        Button,
                        Hovered::default(),
                        BackgroundColor(Color::NONE),
                        Node {
                            padding: UiRect::axes(Val::Px(ENTRY_PAD_X_PX), Val::Px(ENTRY_PAD_Y_PX)),
                            border_radius: BorderRadius::all(Val::Px(ENTRY_RADIUS_PX)),
                            ..default()
                        },
                    ))
                    .with_children(|entry| {
                        entry.spawn((
                            Text::new(label),
                            style::text_font(ENTRY_FONT_PX),
                            Typeface::Body,
                            TextColor(palette::TEXT),
                            Pickable::IGNORE,
                        ));
                    });
            }
        });
    }
}

/// The Root cursor while the grouped panel owns the screen.
fn grouped_root_cursor(mode: &InputMode) -> Option<usize> {
    if !menu::root_grouped() {
        return None;
    }
    let InputMode::Menu(stack) = mode else {
        return None;
    };
    stack
        .current()
        .filter(|level| level.kind == MenuKind::Root)
        .map(|level| level.cursor)
}

pub fn update_command_menu(
    mode: Res<InputMode>,
    mut root_q: Query<&mut Node, With<CommandMenuRoot>>,
    mut entry_q: Query<(&CommandMenuEntry, &mut BackgroundColor, &Children)>,
    mut text_q: Query<&mut TextColor>,
) {
    let cursor = grouped_root_cursor(&mode);
    let want = if cursor.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in root_q.iter_mut() {
        if node.display != want {
            node.display = want;
        }
    }
    let Some(cursor) = cursor else {
        return;
    };
    for (entry, mut bg, children) in entry_q.iter_mut() {
        let selected = entry.index == cursor;
        let built = menu::root_entries()
            .get(entry.index)
            .is_some_and(|label| menu::root_entry_built(label));
        let want_bg = if selected {
            palette::SELECT_BG
        } else {
            Color::NONE
        };
        if bg.0 != want_bg {
            bg.0 = want_bg;
        }
        let want_text = match (selected, built) {
            (true, _) => palette::SELECT_TEXT,
            (false, true) => palette::TEXT,
            (false, false) => palette::FAINT,
        };
        for child in children.iter() {
            if let Ok(mut color) = text_q.get_mut(child) {
                if color.0 != want_text {
                    color.0 = want_text;
                }
            }
        }
    }
}

pub fn command_menu_hover_system(
    mut mode: ResMut<InputMode>,
    entries: Query<(&Hovered, &CommandMenuEntry), Changed<Hovered>>,
) {
    if grouped_root_cursor(&mode).is_none() {
        return;
    }
    let Some(index) = entries
        .iter()
        .find(|(hovered, _)| hovered.0)
        .map(|(_, entry)| entry.index)
    else {
        return;
    };
    if let InputMode::Menu(stack) = &mut *mode {
        if let Some(level) = stack.current_mut() {
            if level.cursor != index {
                level.cursor = index;
            }
        }
    }
}

pub fn command_menu_click_system(
    mode: Res<InputMode>,
    entries: Query<&CommandMenuEntry>,
    mut out: MessageWriter<MenuRowActivated>,
    mut presses: MessageReader<PointerPress>,
    parents: Query<&ChildOf>,
) {
    let pressed = super::primary_pressed_rows(&mut presses, &entries, &parents);
    if grouped_root_cursor(&mode).is_none() {
        return;
    }
    for entry in pressed {
        out.write(MenuRowActivated { slot: entry.index });
    }
}

/// The close button of the panel closes the menu.
pub fn command_menu_close_system(
    mut requests: MessageReader<HudWindowCloseRequested>,
    panels: Query<(), With<CommandMenuPanel>>,
    mut mode: ResMut<InputMode>,
) {
    if !requests
        .read()
        .any(|request| panels.contains(request.window))
    {
        return;
    }
    if grouped_root_cursor(&mode).is_some() {
        *mode = InputMode::World;
    }
}
