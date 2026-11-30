//! The HUD window layer: a window moves by its title bar, comes to the front
//! on a press, and asks to close from its close button. Tier: client-only.
//!
//! A window is a relative node inside a container that centres it. The drag
//! offset is that node's `left` and `top`, so a window opens in the centre and
//! keeps the place the player gives it while its entity lives.

use bevy::picking::events::{PointerDrag, PointerDragStart, PointerPress};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerButton;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::ui_widgets::Button;

use crate::hud::style::{self, theme};
use crate::mouse::{HudDragCapture, MousePointer};

/// Windows stack above the grouped command panel.
const WINDOW_BASE_Z: i32 = 30;
const TITLE_BAR_GAP_PX: f32 = 12.0;
const TITLE_BAR_BOTTOM_PX: f32 = 4.0;
const CLOSE_PAD_X_PX: f32 = 6.0;
const CLOSE_FONT_PX: f32 = 14.0;
const CLOSE_LABEL: &str = "x";

#[derive(Component, Debug, Default, Clone, Copy)]
pub struct HudWindow {
    /// Distance from the centred position, in UI pixels.
    pub offset: Vec2,
    drag_origin: Vec2,
}

impl HudWindow {
    /// A window that opens `offset` away from the centre. Its node needs the same `left` and `top`.
    pub fn at(offset: Vec2) -> Self {
        Self {
            offset,
            drag_origin: offset,
        }
    }
}

/// The part of a window that moves it.
#[derive(Component)]
pub struct HudWindowTitleBar;

#[derive(Component)]
pub struct HudWindowClose;

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudWindowCloseRequested {
    pub window: Entity,
}

#[derive(Resource, Debug)]
pub struct HudWindowStack {
    top: i32,
}

impl Default for HudWindowStack {
    fn default() -> Self {
        Self { top: WINDOW_BASE_Z }
    }
}

/// The full-screen node that centres a window. It takes no pointer input itself.
pub fn centring_container() -> (Node, Pickable) {
    (
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            display: Display::None,
            ..default()
        },
        Pickable::IGNORE,
    )
}

/// A title bar: the caller's title on the left, the close button on the right.
pub fn spawn_title_bar(parent: &mut ChildSpawnerCommands, title: impl Bundle) {
    parent
        .spawn((
            HudWindowTitleBar,
            Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(TITLE_BAR_GAP_PX),
                margin: UiRect::bottom(Val::Px(TITLE_BAR_BOTTOM_PX)),
                ..default()
            },
        ))
        .with_children(|bar| {
            bar.spawn((title, Pickable::IGNORE));
            bar.spawn((
                HudWindowClose,
                Button,
                Hovered::default(),
                Node {
                    padding: UiRect::horizontal(Val::Px(CLOSE_PAD_X_PX)),
                    ..default()
                },
            ))
            .with_children(|close| {
                close.spawn((
                    Text::new(CLOSE_LABEL),
                    style::text_font(CLOSE_FONT_PX),
                    TextColor(theme::MUTED),
                    Pickable::IGNORE,
                ));
            });
        });
}

fn self_and_ancestors(entity: Entity, parents: &Query<&ChildOf>) -> Vec<Entity> {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .collect()
}

pub fn hud_window_press_system(
    mut presses: MessageReader<PointerPress>,
    parents: Query<&ChildOf>,
    windows: Query<(), With<HudWindow>>,
    close_buttons: Query<(), With<HudWindowClose>>,
    mut stack: ResMut<HudWindowStack>,
    mut capture: ResMut<HudDragCapture>,
    mut close: MessageWriter<HudWindowCloseRequested>,
    mut commands: Commands,
) {
    let mut raised = HashSet::<Entity>::default();
    let mut closed = HashSet::<Entity>::default();
    for press in presses.read() {
        if press.button != PointerButton::Primary {
            continue;
        }
        let Some(window) = self_and_ancestors(press.entity, &parents)
            .into_iter()
            .find(|e| windows.contains(*e))
        else {
            continue;
        };
        capture.0 = true;
        if raised.insert(window) {
            stack.top += 1;
            commands.entity(window).insert(GlobalZIndex(stack.top));
        }
        let on_close = self_and_ancestors(press.entity, &parents)
            .into_iter()
            .any(|e| close_buttons.contains(e));
        if on_close && closed.insert(window) {
            close.write(HudWindowCloseRequested { window });
        }
    }
}

pub fn hud_window_drag_system(
    mut starts: MessageReader<PointerDragStart>,
    mut drags: MessageReader<PointerDrag>,
    parents: Query<&ChildOf>,
    title_bars: Query<(), With<HudWindowTitleBar>>,
    mut windows: Query<(&mut HudWindow, &mut Node)>,
    ui_scale: Option<Res<UiScale>>,
) {
    let scale = ui_scale.map_or(1.0, |s| s.0).max(f32::EPSILON);
    let dragged_window = |entity: Entity| {
        let mut on_bar = false;
        for e in self_and_ancestors(entity, &parents) {
            on_bar |= title_bars.contains(e);
            if on_bar && windows.contains(e) {
                return Some(e);
            }
        }
        None
    };
    let started: Vec<Entity> = starts
        .read()
        .filter(|start| start.button == PointerButton::Primary)
        .filter_map(|start| dragged_window(start.entity))
        .collect();
    let moved: Vec<(Entity, Vec2)> = drags
        .read()
        .filter(|drag| drag.button == PointerButton::Primary)
        .filter_map(|drag| dragged_window(drag.entity).map(|w| (w, drag.distance)))
        .collect();
    for window in started {
        if let Ok((mut state, _)) = windows.get_mut(window) {
            state.drag_origin = state.offset;
        }
    }
    for (window, distance) in moved {
        if let Ok((mut state, mut node)) = windows.get_mut(window) {
            let offset = state.drag_origin + distance / scale;
            if state.offset != offset {
                state.offset = offset;
                node.left = Val::Px(offset.x);
                node.top = Val::Px(offset.y);
            }
        }
    }
}

/// The capture ends when the primary button comes up.
pub fn hud_drag_capture_release_system(
    pointer: Res<MousePointer>,
    mut capture: ResMut<HudDragCapture>,
) {
    if capture.0 && !pointer.left {
        capture.0 = false;
    }
}
