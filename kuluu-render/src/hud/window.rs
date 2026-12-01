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

use crate::hud::style;
use crate::mouse::{HudDragCapture, MousePointer};
use crate::ui_font::Typeface;

/// The colors of a window: charcoal panels with a pale gold edge.
pub mod palette {
    use bevy::prelude::Color;

    pub const PANEL_BG: Color = Color::srgba(0.169, 0.176, 0.192, 0.97);
    pub const EDGE: Color = Color::srgb(0.710, 0.639, 0.478);
    pub const TITLE_BAR_BG: Color = Color::srgb(0.251, 0.263, 0.290);
    pub const TITLE_TEXT: Color = Color::srgb(0.945, 0.906, 0.776);
    pub const TEXT: Color = Color::srgb(0.925, 0.933, 0.949);
    pub const MUTED: Color = Color::srgb(0.788, 0.796, 0.820);
    pub const FAINT: Color = Color::srgb(0.604, 0.616, 0.651);
    pub const HEADING: Color = Color::srgb(0.839, 0.780, 0.588);
    pub const SELECT_BG: Color = Color::srgb(0.341, 0.322, 0.247);
    pub const SELECT_TEXT: Color = Color::srgb(1.0, 0.953, 0.769);
    /// The fill of a value pill, an item slot and the scrollbar track.
    pub const WELL: Color = Color::srgb(0.122, 0.129, 0.141);
    pub const SCROLL_THUMB: Color = Color::srgb(0.553, 0.565, 0.600);
    /// The edge of an item slot, and the rule between the parts of a window.
    pub const SLOT_EDGE: Color = Color::srgb(0.333, 0.345, 0.373);
}

/// Windows stack above the grouped command panel.
const WINDOW_BASE_Z: i32 = 30;
const TITLE_BAR_GAP_PX: f32 = 12.0;
const TITLE_BAR_BOTTOM_PX: f32 = 8.0;
const TITLE_BAR_PAD_Y_PX: f32 = 3.0;
const TITLE_FONT_PX: f32 = 22.0;
const FRAME_PAD_X_PX: f32 = 14.0;
const FRAME_PAD_Y_PX: f32 = 12.0;
const FRAME_RADIUS_PX: f32 = 8.0;
/// The width of the edge that `style::window_frame` gives a window.
const FRAME_BORDER_PX: f32 = 1.0;
const CLOSE_SIZE_PX: f32 = 22.0;
const CLOSE_RADIUS_PX: f32 = 3.0;
const CLOSE_FONT_PX: f32 = 13.0;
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

impl HudWindow {
    /// Put the window `offset` away from the centre. The caller sets the node's `left` and `top`.
    pub fn move_to(&mut self, offset: Vec2) {
        self.offset = offset;
        self.drag_origin = offset;
    }
}

/// The name a window's place is kept under between sessions.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudWindowName(pub &'static str);

/// The part of a window that moves it.
#[derive(Component)]
pub struct HudWindowTitleBar;

#[derive(Component)]
pub struct HudWindowClose;

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudWindowCloseRequested {
    pub window: Entity,
}

/// The primary button went down on this window.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudWindowPressed {
    pub window: Entity,
}

#[derive(Resource, Debug)]
pub struct HudWindowStack {
    top: i32,
}

impl HudWindowStack {
    /// The layer that puts a window in front of each other window.
    pub fn raise(&mut self) -> i32 {
        self.top += 1;
        self.top
    }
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

/// The distance from the top of the screen to a window in a `top_anchored_container`, in percent
/// of the screen height.
const TOP_ANCHOR_VH: f32 = 14.0;

/// A full-screen node that puts a window in the middle of the screen width, below the top edge.
/// The top of the window stays where it is when the content of the window changes its height. A
/// window in a `centring_container` moves up and down when its height changes, and a part under
/// the pointer can then move away from the pointer.
pub fn top_anchored_container() -> (Node, Pickable) {
    let (mut node, pick) = centring_container();
    node.align_items = AlignItems::FlexStart;
    node.padding = UiRect::top(Val::Vh(TOP_ANCHOR_VH));
    (node, pick)
}

/// The outer chrome of a window: a charcoal panel with a gold edge and round corners.
pub fn window_frame() -> (Node, BackgroundColor, BorderColor) {
    let (mut node, _, _) = style::window_frame();
    node.padding = UiRect::axes(Val::Px(FRAME_PAD_X_PX), Val::Px(FRAME_PAD_Y_PX));
    node.border_radius = BorderRadius::all(Val::Px(FRAME_RADIUS_PX));
    node.row_gap = Val::Px(0.0);
    (
        node,
        BackgroundColor(palette::PANEL_BG),
        BorderColor::all(palette::EDGE),
    )
}

/// A title bar: the caller's title on the left, the close button on the right. It covers the top
/// of a `window_frame` from edge to edge, with a gold line under it. The title takes the window
/// title font, size and color, whatever the caller's bundle sets.
pub fn spawn_title_bar(parent: &mut ChildSpawnerCommands, title: impl Bundle) {
    parent
        .spawn((
            HudWindowTitleBar,
            BackgroundColor(palette::TITLE_BAR_BG),
            BorderColor::all(palette::EDGE),
            Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(TITLE_BAR_GAP_PX),
                margin: UiRect {
                    left: Val::Px(-FRAME_PAD_X_PX),
                    right: Val::Px(-FRAME_PAD_X_PX),
                    top: Val::Px(-FRAME_PAD_Y_PX),
                    bottom: Val::Px(TITLE_BAR_BOTTOM_PX),
                },
                padding: UiRect::axes(Val::Px(FRAME_PAD_X_PX), Val::Px(TITLE_BAR_PAD_Y_PX)),
                border: UiRect::bottom(Val::Px(1.0)),
                border_radius: BorderRadius::top(Val::Px(FRAME_RADIUS_PX - FRAME_BORDER_PX)),
                ..default()
            },
        ))
        .with_children(|bar| {
            bar.spawn((title, Pickable::IGNORE)).insert((
                Typeface::Title,
                style::text_font(TITLE_FONT_PX),
                TextColor(palette::TITLE_TEXT),
            ));
            bar.spawn((
                HudWindowClose,
                Button,
                Hovered::default(),
                BackgroundColor(palette::PANEL_BG),
                BorderColor::all(palette::EDGE),
                Node {
                    width: Val::Px(CLOSE_SIZE_PX),
                    height: Val::Px(CLOSE_SIZE_PX),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(CLOSE_RADIUS_PX)),
                    ..default()
                },
            ))
            .with_children(|close| {
                close.spawn((
                    Text::new(CLOSE_LABEL),
                    Typeface::BodyStrong,
                    style::text_font(CLOSE_FONT_PX),
                    TextColor(palette::TITLE_TEXT),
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
    mut pressed: MessageWriter<HudWindowPressed>,
    mut commands: Commands,
) {
    let mut raised = HashSet::<Entity>::default();
    let mut closed = HashSet::<Entity>::default();
    for press in presses.read() {
        if press.button != PointerButton::Primary {
            continue;
        }
        let chain = self_and_ancestors(press.entity, &parents);
        let Some(window) = chain.iter().copied().find(|e| windows.contains(*e)) else {
            continue;
        };
        capture.0 = true;
        if raised.insert(window) {
            stack.top += 1;
            commands.entity(window).insert(GlobalZIndex(stack.top));
            pressed.write(HudWindowPressed { window });
        }
        let on_close = chain.iter().any(|e| close_buttons.contains(*e));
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
