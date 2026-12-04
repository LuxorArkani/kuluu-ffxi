//! The base of the windows of Arkanum. Tier: client-only.
//!
//! A click on a window is never a click on the world behind it, and a window
//! moves when the player drags it. The rules are in `INTERACTION-RULES.md`.

use std::collections::HashMap;

use bevy::picking::events::{PointerDrag, PointerDragStart};
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use kuluu_render::graphics_settings::GraphicsSettings;
use kuluu_render::mouse::HudDragCapture;

pub mod palette {
    use bevy::prelude::Color;

    pub const PANEL: Color = Color::srgba(0.09, 0.10, 0.12, 0.88);
    /// A window that the player reads lists in. The world does not show through it.
    pub const WINDOW: Color = Color::srgba(0.09, 0.10, 0.12, 0.97);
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
    /// The name of the window in the file of saved places.
    pub key: &'static str,
    /// The margin of the window with no offset.
    pub home: Vec2,
    pub offset: Vec2,
    drag_origin: Vec2,
}

impl Movable {
    pub fn at(key: &'static str, home: Vec2) -> Self {
        Self {
            key,
            home,
            ..default()
        }
    }
}

const PLACES_FILE: &str = "arkanum-windows.txt";
/// The interface is not smaller than this fraction of its size on a screen of 1080 lines.
const MIN_UI_SCALE: f32 = 0.75;
const BASE_SCREEN: Vec2 = Vec2::new(1920.0, 1080.0);

/// The place of each window that the player moved. The program saves the places and uses them at
/// the next start.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Places {
    offsets: HashMap<String, Vec2>,
    unsaved: bool,
}

/// One line for each window: the name, then the two parts of the offset.
fn parse_places(text: &str) -> HashMap<String, Vec2> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let key = parts.next()?;
            let x = parts.next()?.parse::<f32>().ok()?;
            let y = parts.next()?.parse::<f32>().ok()?;
            (x.is_finite() && y.is_finite()).then(|| (key.to_string(), Vec2::new(x, y)))
        })
        .collect()
}

fn format_places(offsets: &HashMap<String, Vec2>) -> String {
    let mut lines: Vec<String> = offsets
        .iter()
        .map(|(key, at)| format!("{key} {} {}\n", at.x, at.y))
        .collect();
    lines.sort();
    lines.concat()
}

fn places_path() -> Option<std::path::PathBuf> {
    kuluu_session::config_dir::config_file(PLACES_FILE).ok()
}

impl Places {
    fn load() -> Self {
        let text = places_path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        Self {
            offsets: parse_places(&text),
            unsaved: false,
        }
    }
}

/// The offset of a window is not larger than one half of the screen, so that a saved place from a
/// large screen does not put the window off a small screen.
fn offset_on_screen(offset: Vec2, screen: Vec2) -> Vec2 {
    let limit = screen / 2.0;
    offset.clamp(-limit, limit)
}

fn place(movable: &Movable, node: &mut Node) {
    node.margin.left = Val::Px(movable.home.x + movable.offset.x);
    node.margin.top = Val::Px(movable.home.y + movable.offset.y);
}

/// A new window goes to its saved place.
pub fn restore_places_system(
    places: Res<Places>,
    ui_scale: Res<UiScale>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut windows: Query<(&mut Movable, &mut Node), Added<Movable>>,
) {
    let Ok(window) = window.single() else {
        return;
    };
    let screen = Vec2::new(window.width(), window.height()) / ui_scale.0.max(f32::EPSILON);
    for (mut movable, mut node) in &mut windows {
        if let Some(saved) = places.offsets.get(movable.key) {
            movable.offset = offset_on_screen(*saved, screen);
            place(&movable, &mut node);
        }
    }
}

/// The places go to the file when the drag is done.
pub fn save_places_system(buttons: Res<ButtonInput<MouseButton>>, mut places: ResMut<Places>) {
    if !places.unsaved || buttons.pressed(MouseButton::Left) {
        return;
    }
    places.unsaved = false;
    let Some(path) = places_path() else {
        return;
    };
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Err(error) = std::fs::write(&path, format_places(&places.offsets)) {
        tracing::warn!(%error, "the window places were not saved");
    }
}

/// The engine makes the interface smaller with the window. This system stops that at a size that
/// the player can read.
pub fn scale_floor_system(
    window: Query<&Window, With<PrimaryWindow>>,
    mut settings: ResMut<GraphicsSettings>,
) {
    let Ok(window) = window.single() else {
        return;
    };
    let fit = (Vec2::new(window.width(), window.height()) / BASE_SCREEN).min_element();
    if fit <= 0.0 {
        return;
    }
    let wanted = (MIN_UI_SCALE / fit).max(1.0);
    if (settings.ui_scale - wanted).abs() > 0.001 {
        settings.ui_scale = wanted;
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

/// Each entity under the pointer, with each of its ancestors.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct UnderPointer(pub Vec<Entity>);

/// A text box has the keyboard. Each key goes to the text box and to nothing else.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TextFocus {
    pub active: bool,
    /// The text box is in a window, and is not the chat line.
    pub in_window: bool,
    /// The text box closed on this frame. The key that closed it does nothing else.
    pub closed_this_frame: bool,
}

impl TextFocus {
    /// The keyboard is free for the world on this frame.
    pub fn world_has_keys(&self) -> bool {
        !self.active && !self.closed_this_frame
    }
}

pub fn pointer_on_ui_system(
    hover_map: Res<HoverMap>,
    parents: Query<&ChildOf>,
    blocks: Query<(), With<UiBlock>>,
    mut on_ui: ResMut<PointerOnUi>,
    mut under: ResMut<UnderPointer>,
) {
    let mut chain = Vec::new();
    if let Some(hits) = hover_map.get(&PointerId::Mouse) {
        for entity in hits.keys() {
            chain.push(*entity);
            chain.extend(parents.iter_ancestors(*entity));
        }
    }
    let now = chain.iter().any(|e| blocks.contains(*e));
    if on_ui.0 != now {
        on_ui.0 = now;
    }
    if under.0 != chain {
        under.0 = chain;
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
    mut places: ResMut<Places>,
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
            place(&movable, &mut node);
            places.offsets.insert(movable.key.to_string(), offset);
            places.unsaved = true;
        }
    }
}

/// The layers of the windows. The last window that the player used is on top.
const FIRST_WINDOW_LAYER: i32 = 1;
const LAST_WINDOW_LAYER: i32 = 45;

/// A window goes over the other windows when it opens and when the player pushes a button on it.
pub fn raise_window_system(
    buttons: Res<ButtonInput<MouseButton>>,
    under: Res<UnderPointer>,
    mut windows: Query<(Entity, &Node, &mut GlobalZIndex), With<Movable>>,
    mut shown: Local<Vec<Entity>>,
) {
    let pushed =
        buttons.just_pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Right);
    let mut open = Vec::new();
    let mut raised = None;
    for (entity, node, layer) in &windows {
        if node.display == Display::None || layer.0 > LAST_WINDOW_LAYER {
            continue;
        }
        open.push((layer.0, entity));
        if !shown.contains(&entity) || (pushed && under.0.contains(&entity)) {
            raised = Some(entity);
        }
    }
    open.sort();
    let mut order: Vec<Entity> = open.into_iter().map(|(_, entity)| entity).collect();
    if let Some(top) = raised {
        order.retain(|entity| *entity != top);
        order.push(top);
        for (place, entity) in order.iter().enumerate() {
            let layer = (FIRST_WINDOW_LAYER + place as i32).min(LAST_WINDOW_LAYER);
            if let Ok((_, _, mut old)) = windows.get_mut(*entity) {
                if old.0 != layer {
                    old.0 = layer;
                }
            }
        }
    }
    if *shown != order {
        *shown = order;
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PointerOnUi>()
            .init_resource::<UnderPointer>()
            .init_resource::<TextFocus>()
            .init_resource::<HudDragCapture>()
            .insert_resource(Places::load())
            .add_systems(
                Update,
                (
                    pointer_on_ui_system,
                    restore_places_system,
                    move_window_system,
                    raise_window_system,
                    save_places_system,
                    drag_capture_system,
                    scale_floor_system,
                )
                    .chain(),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saved_places_are_the_same_after_the_file() {
        let mut offsets = HashMap::new();
        offsets.insert("bag".to_string(), Vec2::new(120.5, -40.0));
        offsets.insert("chat".to_string(), Vec2::new(0.0, 12.0));
        let text = format_places(&offsets);
        assert_eq!(parse_places(&text), offsets);
        // A line that is not a place is ignored.
        assert!(parse_places("bag one two\nmap 4\n").is_empty());
    }

    #[test]
    fn a_saved_place_stays_on_a_small_screen() {
        let screen = Vec2::new(1000.0, 600.0);
        assert_eq!(
            offset_on_screen(Vec2::new(900.0, -700.0), screen),
            Vec2::new(500.0, -300.0)
        );
        assert_eq!(
            offset_on_screen(Vec2::new(10.0, 20.0), screen),
            Vec2::new(10.0, 20.0)
        );
    }
}
