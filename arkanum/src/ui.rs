//! The base of the windows of Arkanum. Tier: client-only.
//!
//! A click on a window is never a click on the world behind it, and a window
//! moves when the player drags it. The rules are in `INTERACTION-RULES.md`.

use bevy::picking::events::{PointerDrag, PointerDragStart};
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use kuluu_render::mouse::HudDragCapture;

pub mod palette {
    use bevy::prelude::Color;

    pub const PANEL: Color = Color::srgba(0.09, 0.10, 0.12, 0.88);
    pub const EDGE: Color = Color::srgb(0.71, 0.64, 0.48);
    pub const TEXT: Color = Color::srgb(0.93, 0.92, 0.88);
    pub const MUTED: Color = Color::srgb(0.66, 0.67, 0.70);
    pub const WELL: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
    pub const HEALTH: Color = Color::srgb(0.78, 0.25, 0.22);
    pub const ENEMY: Color = Color::srgb(0.96, 0.60, 0.55);
    pub const PLAYER: Color = Color::srgb(0.62, 0.80, 0.98);
    pub const NPC: Color = Color::srgb(0.66, 0.90, 0.62);
    pub const NOTICE: Color = Color::srgb(0.98, 0.86, 0.52);
}

/// The root of a window. The pointer on it, or on a part of it, is not on the world.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct UiBlock;

/// A window that the player can drag. The offset is from the place the window had at the start.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Movable {
    /// The margin of the window with no offset.
    pub home: Vec2,
    pub offset: Vec2,
    drag_origin: Vec2,
}

impl Movable {
    pub fn at(home: Vec2) -> Self {
        Self { home, ..default() }
    }
}

/// The pointer is on a window.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PointerOnUi(pub bool);

fn window_of(
    entity: Entity,
    parents: &Query<&ChildOf>,
    blocks: &Query<(), With<UiBlock>>,
) -> Option<Entity> {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find(|e| blocks.contains(*e))
}

pub fn pointer_on_ui_system(
    hover_map: Res<HoverMap>,
    parents: Query<&ChildOf>,
    blocks: Query<(), With<UiBlock>>,
    mut on_ui: ResMut<PointerOnUi>,
) {
    let now = hover_map.get(&PointerId::Mouse).is_some_and(|hits| {
        hits.keys()
            .any(|entity| window_of(*entity, &parents, &blocks).is_some())
    });
    if on_ui.0 != now {
        on_ui.0 = now;
    }
}

/// A press that starts on a window does not turn the camera, until each button is up.
pub fn drag_capture_system(
    buttons: Res<ButtonInput<MouseButton>>,
    on_ui: Res<PointerOnUi>,
    mut capture: ResMut<HudDragCapture>,
) {
    let pressed_now =
        buttons.just_pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Right);
    let held = buttons.pressed(MouseButton::Left) || buttons.pressed(MouseButton::Right);
    if pressed_now && on_ui.0 && !capture.0 {
        capture.0 = true;
    } else if capture.0 && !held {
        capture.0 = false;
    }
}

pub fn move_window_system(
    mut starts: MessageReader<PointerDragStart>,
    mut drags: MessageReader<PointerDrag>,
    parents: Query<&ChildOf>,
    blocks: Query<(), With<UiBlock>>,
    mut windows: Query<(&mut Movable, &mut Node)>,
    ui_scale: Res<UiScale>,
) {
    let scale = ui_scale.0.max(f32::EPSILON);
    for start in starts.read() {
        if start.button != PointerButton::Primary {
            continue;
        }
        let Some(window) = window_of(start.entity, &parents, &blocks) else {
            continue;
        };
        if let Ok((mut movable, _)) = windows.get_mut(window) {
            movable.drag_origin = movable.offset;
        }
    }
    for drag in drags.read() {
        if drag.button != PointerButton::Primary {
            continue;
        }
        let Some(window) = window_of(drag.entity, &parents, &blocks) else {
            continue;
        };
        let Ok((mut movable, mut node)) = windows.get_mut(window) else {
            continue;
        };
        let offset = movable.drag_origin + drag.distance / scale;
        if movable.offset != offset {
            movable.offset = offset;
            node.margin.left = Val::Px(movable.home.x + offset.x);
            node.margin.top = Val::Px(movable.home.y + offset.y);
        }
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PointerOnUi>()
            .init_resource::<HudDragCapture>()
            .add_systems(
                Update,
                (
                    pointer_on_ui_system,
                    move_window_system,
                    drag_capture_system,
                )
                    .chain(),
            );
    }
}
