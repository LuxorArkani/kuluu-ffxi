//! The map window of the grouped HUD. Tier: client-only.
//!
//! The window holds the map surface of `map_screen`, so each map system draws
//! on it. This module adds the frame, the pointer on the map, the grid, the
//! names, and the buttons.

use bevy::input::mouse::MouseWheel;
use bevy::picking::events::{PointerClick, PointerDrag};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

use crate::components::{IsSelf, WorldEntity};
use crate::graphics_settings::{GraphicsSettings, MapWindowSettings};
use crate::hud::map_screen::{
    self, change_map_targets, map_open, ChangeMapCatalog, MapGridLabel, MapPanelRoot, MapPanelRow,
    MapPanelTitle, MapScreenImage, MapScreenOverlayLayer, MapScreenRoot, MapScreenState,
    MapSubMode, MapTitleLabel, MapView, COMMAND_ROWS, PANEL_ROWS,
};
use crate::hud::style;
use crate::hud::window::{
    self, palette, HudWindow, HudWindowCloseRequested, HudWindowName, HudWindowStack,
};
use crate::hud_hide::HudHideExempt;
use crate::input_mode::InputMode;
use crate::minimap::overlay::{MarkerCategory, MarkerFilters};
use crate::minimap::{MinimapMode, MinimapState};
use crate::mouse::MousePointer;
use crate::snapshot::SceneState;
use crate::ui_font::Typeface;

const WINDOW_NAME: &str = "map";
const WINDOW_TITLE: &str = "Map";
const PANEL_WIDTH_PX: f32 = 180.0;
const BODY_GAP_PX: f32 = 8.0;
const FOOTER_TOP_PX: f32 = 8.0;
const FOOTER_GAP_PX: f32 = 6.0;
const BUTTON_FONT_PX: f32 = 12.0;
const BUTTON_PAD_X_PX: f32 = 8.0;
const BUTTON_PAD_Y_PX: f32 = 2.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const ROW_FONT_PX: f32 = 13.0;
const TITLE_FONT_PX: f32 = 14.0;
const CELL_FONT_PX: f32 = 13.0;
const NAME_FONT_PX: f32 = 11.0;
const NAME_OFFSET_PX: Vec2 = Vec2::new(6.0, -14.0);
const NAME_BG: Color = Color::srgba(0.1, 0.1, 0.12, 0.8);
const MAX_PARTY_NAMES: usize = 6;
/// The pointer shows the name of a marker that is not farther than this.
const HOVER_REACH_PX: f32 = 10.0;
const HANDLE_SIZE_PX: f32 = 14.0;
const SELF_NAME: &str = "You";
const FULL_PCT: f32 = 100.0;

#[derive(Component)]
pub struct MapWindow;

/// The thumb of the scrollbar of the list.
#[derive(Component)]
pub struct MapListThumb;

/// The name of the marker under the pointer on the minimap.
#[derive(Component)]
pub struct MinimapHoverName;

/// The player selected a row of the list with the pointer. The client crate does what the
/// confirm key does on that row.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapRowActivated {
    pub mode: MapSubMode,
    pub index: usize,
}

const HANDLE_FILL: Color = Color::srgba(0.710, 0.639, 0.478, 0.55);
const SCROLL_TRACK_WIDTH_PX: f32 = 5.0;
const SCROLL_RADIUS_PX: f32 = 2.0;
/// The rows that one step of the wheel moves the list.
const WHEEL_ROWS: usize = 3;

/// The corner of the map that changes the size of the map.
#[derive(Component)]
pub struct MapResizeHandle;

#[derive(Component)]
pub struct MapPartyName(usize);

#[derive(Component)]
pub struct MapHoverName;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapButton {
    /// Puts the character in the middle of the map of this zone.
    Centre,
    /// Shows the full zone.
    Fit,
    /// Opens and closes the list of maps.
    Maps,
    Filter(MarkerCategory),
}

const BUTTONS: [(MapButton, &str); 6] = [
    (MapButton::Centre, "Centre"),
    (MapButton::Fit, "Fit"),
    (MapButton::Maps, "Maps"),
    (MapButton::Filter(MarkerCategory::Pc), "Players"),
    (MapButton::Filter(MarkerCategory::Npc), "NPCs"),
    (MapButton::Filter(MarkerCategory::Mob), "Enemies"),
];

fn fill() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(FULL_PCT),
        height: Val::Percent(FULL_PCT),
        ..default()
    }
}

fn name_tag(marker: impl Bundle) -> impl Bundle {
    (
        marker,
        Text::new(""),
        Typeface::BodyStrong,
        style::text_font(NAME_FONT_PX),
        TextColor(palette::TEXT),
        BackgroundColor(NAME_BG),
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            ..default()
        },
        Pickable::IGNORE,
    )
}

fn spawn_surface(body: &mut ChildSpawnerCommands, placeholder: Handle<Image>, size_px: f32) {
    body.spawn((
        MapScreenRoot,
        HudHideExempt,
        RelativeCursorPosition::default(),
        Node {
            width: Val::Px(size_px),
            height: Val::Px(size_px),
            flex_shrink: 0.0,
            overflow: Overflow::clip(),
            display: Display::None,
            ..default()
        },
    ))
    .with_children(|surface| {
        surface.spawn((
            MapScreenImage,
            ImageNode {
                image: placeholder,
                image_mode: NodeImageMode::Stretch,
                ..default()
            },
            fill(),
            Pickable::IGNORE,
        ));
        surface
            .spawn((MapScreenOverlayLayer, fill(), Pickable::IGNORE))
            .with_children(map_screen::spawn_map_overlay_children);
        for slot in 0..MAX_PARTY_NAMES {
            surface.spawn(name_tag(MapPartyName(slot)));
        }
        surface.spawn(name_tag(MapHoverName));
        surface.spawn((
            MapResizeHandle,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Px(HANDLE_SIZE_PX),
                height: Val::Px(HANDLE_SIZE_PX),
                border: UiRect {
                    right: Val::Px(2.0),
                    bottom: Val::Px(2.0),
                    ..default()
                },
                ..default()
            },
            BorderColor::all(palette::EDGE),
            BackgroundColor(HANDLE_FILL),
        ));
    });
}

fn spawn_panel(body: &mut ChildSpawnerCommands) {
    body.spawn((
        MapPanelRoot,
        HudHideExempt,
        RelativeCursorPosition::default(),
        Node {
            width: Val::Px(PANEL_WIDTH_PX),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            overflow: Overflow::clip_y(),
            ..default()
        },
    ))
    .with_children(|col| {
        col.spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(SCROLL_TRACK_WIDTH_PX),
                height: Val::Percent(FULL_PCT),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|track| {
            track.spawn((
                MapListThumb,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    width: Val::Percent(FULL_PCT),
                    border_radius: BorderRadius::all(Val::Px(SCROLL_RADIUS_PX)),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(palette::SCROLL_THUMB),
                Pickable::IGNORE,
            ));
        });
        col.spawn((
            MapPanelTitle,
            Text::new(WINDOW_TITLE),
            Typeface::Heading,
            style::text_font(TITLE_FONT_PX),
            TextColor(palette::HEADING),
        ));
        for slot in 0..PANEL_ROWS {
            col.spawn((
                MapPanelRow { slot },
                Hovered::default(),
                Text::new(""),
                Typeface::Body,
                style::text_font(ROW_FONT_PX),
                TextColor(palette::TEXT),
                Node {
                    display: Display::None,
                    ..default()
                },
            ));
        }
    });
}

fn spawn_footer(window: &mut ChildSpawnerCommands) {
    window
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(FOOTER_GAP_PX),
            margin: UiRect::top(Val::Px(FOOTER_TOP_PX)),
            ..default()
        })
        .with_children(|footer| {
            footer.spawn((
                MapGridLabel,
                Text::new(""),
                Typeface::BodyStrong,
                style::text_font(CELL_FONT_PX),
                TextColor(palette::TITLE_TEXT),
                Node {
                    margin: UiRect::right(Val::Px(FOOTER_GAP_PX)),
                    ..default()
                },
            ));
            for (button, label) in BUTTONS {
                footer
                    .spawn((
                        button,
                        Hovered::default(),
                        Node {
                            padding: UiRect::axes(
                                Val::Px(BUTTON_PAD_X_PX),
                                Val::Px(BUTTON_PAD_Y_PX),
                            ),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
                            ..default()
                        },
                        BackgroundColor(palette::TITLE_BAR_BG),
                        BorderColor::all(palette::SLOT_EDGE),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new(label),
                            Typeface::Body,
                            style::text_font(BUTTON_FONT_PX),
                            TextColor(palette::TEXT),
                            Pickable::IGNORE,
                        ));
                    });
            }
            footer.spawn((
                Node {
                    flex_grow: 1.0,
                    ..default()
                },
                Pickable::IGNORE,
            ));
            footer.spawn((
                MapResizeHandle,
                Node {
                    width: Val::Px(HANDLE_SIZE_PX),
                    height: Val::Px(HANDLE_SIZE_PX),
                    border: UiRect {
                        right: Val::Px(2.0),
                        bottom: Val::Px(2.0),
                        ..default()
                    },
                    ..default()
                },
                BorderColor::all(palette::EDGE),
                BackgroundColor(HANDLE_FILL),
            ));
        });
}

/// The map window. `map_screen::spawn_map_screen` calls this for the grouped HUD.
pub(crate) fn spawn_map_window(commands: &mut Commands, placeholder: Handle<Image>) {
    let (mut container, pick) = window::top_anchored_container();
    container.display = Display::Flex;
    commands
        .spawn((crate::components::InGameEntity, container, pick))
        .with_children(|screen| {
            let (mut frame, bg, border) = window::window_frame();
            frame.display = Display::None;
            screen
                .spawn((
                    MapWindow,
                    HudHideExempt,
                    HudWindow::at(Vec2::ZERO),
                    HudWindowName(WINDOW_NAME),
                    frame,
                    bg,
                    border,
                ))
                .with_children(|p| {
                    window::spawn_title_bar(p, (MapTitleLabel, Text::new(WINDOW_TITLE)));
                    p.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(BODY_GAP_PX),
                        ..default()
                    })
                    .with_children(|body| {
                        spawn_surface(body, placeholder, MapWindowSettings::default().size_px);
                        spawn_panel(body);
                    });
                    spawn_footer(p);
                });
        });
}

/// Shows the window while the map is open, and gives the map the size and the opacity of the
/// settings. The close button closes the map.
pub fn map_window_show_system(
    mut mode: ResMut<InputMode>,
    graphics: Res<GraphicsSettings>,
    mut closes: MessageReader<HudWindowCloseRequested>,
    mut layers: ResMut<HudWindowStack>,
    mut window_q: Query<(Entity, &mut Node, &mut BackgroundColor), With<MapWindow>>,
    mut surface_q: Query<&mut Node, (With<MapScreenRoot>, Without<MapWindow>)>,
    mut image_q: Query<&mut ImageNode, With<MapScreenImage>>,
    mut commands: Commands,
) {
    let Ok((window, mut node, mut panel)) = window_q.single_mut() else {
        return;
    };
    let closed = closes.read().any(|close| close.window == window);
    if closed && map_open(&mode) {
        *mode = InputMode::World;
    }
    let open = map_open(&mode);
    let display = if open { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
        if open {
            commands.entity(window).insert(GlobalZIndex(layers.raise()));
        }
    }
    if !open {
        return;
    }
    let settings = graphics.map_window.clamped();
    // The opacity is for the panel also, so that the world shows through the full window.
    let fill = palette::PANEL_BG.with_alpha(palette::PANEL_BG.alpha() * settings.opacity);
    if panel.0 != fill {
        panel.0 = fill;
    }
    if let Ok(mut surface) = surface_q.single_mut() {
        let side = Val::Px(settings.size_px);
        if surface.width != side {
            surface.width = side;
            surface.height = side;
        }
    }
    if let Ok(mut image) = image_q.single_mut() {
        let tint = Color::srgba(1.0, 1.0, 1.0, settings.opacity);
        if image.color != tint {
            image.color = tint;
        }
    }
}

fn chain(entity: Entity, parents: &Query<&ChildOf>) -> Vec<Entity> {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .collect()
}

/// The wheel over the map changes the zoom. A drag on the map moves a zoomed map. A drag on the
/// corner changes the size of the map.
#[allow(clippy::too_many_arguments)]
pub fn map_window_pointer_system(
    mode: Res<InputMode>,
    mut wheel: MessageReader<MouseWheel>,
    mut drags: MessageReader<PointerDrag>,
    mut pointer: ResMut<MousePointer>,
    parents: Query<&ChildOf>,
    surfaces: Query<&RelativeCursorPosition, With<MapScreenRoot>>,
    surface_marks: Query<(), With<MapScreenRoot>>,
    panels: Query<&RelativeCursorPosition, (With<MapPanelRoot>, Without<MapScreenRoot>)>,
    extent: Res<map_screen::MapPanelExtent>,
    handles: Query<(), With<MapResizeHandle>>,
    minimap_state: Res<MinimapState>,
    minimap_mode: Res<MinimapMode>,
    ui_scale: Option<Res<UiScale>>,
    mut map_state: ResMut<MapScreenState>,
    mut graphics: ResMut<GraphicsSettings>,
    mut resized: Local<bool>,
) {
    let wheel_delta: f32 = wheel.read().map(|event| event.y).sum();
    let dragged: Vec<(Entity, Vec2)> = drags
        .read()
        .filter(|drag| drag.button == PointerButton::Primary)
        .map(|drag| (drag.entity, drag.delta))
        .collect();
    if *resized && !pointer.left {
        *resized = false;
        graphics.set_changed();
    }
    if !crate::hud::menu::root_grouped() || !map_open(&mode) {
        return;
    }
    let Ok(cursor) = surfaces.single() else {
        return;
    };
    let scale = ui_scale.map_or(1.0, |s| s.0).max(f32::EPSILON);
    if cursor.cursor_over() && wheel_delta != 0.0 {
        let half_span = crate::minimap::zone_half_span(minimap_state.active_aabb(*minimap_mode));
        let factor = if wheel_delta > 0.0 {
            1.0 / crate::minimap::ZOOM_STEP_FACTOR
        } else {
            crate::minimap::ZOOM_STEP_FACTOR
        };
        map_state.zoom_by(factor, half_span);
        if map_state.zoom_radius.is_none() {
            map_state.pan = Vec2::ZERO;
        }
        pointer.wheel = 0.0;
    }
    let over_list = panels.single().is_ok_and(|panel| panel.cursor_over());
    if over_list && wheel_delta != 0.0 && extent.total > 0 {
        let last = extent.total - 1;
        map_state.cursor = if wheel_delta > 0.0 {
            map_state.cursor.saturating_sub(WHEEL_ROWS)
        } else {
            (map_state.cursor + WHEEL_ROWS).min(last)
        };
        pointer.wheel = 0.0;
    }
    let size_px = graphics.map_window.clamped().size_px;
    for (entity, delta) in dragged {
        let hit = chain(entity, &parents);
        if hit.iter().any(|e| handles.contains(*e)) {
            let (low, high) = MapWindowSettings::SIZE_RANGE_PX;
            let grow = (delta.x + delta.y) / 2.0 / scale;
            let next = (graphics.map_window.size_px + grow).clamp(low, high);
            if graphics.map_window.size_px != next {
                graphics.bypass_change_detection().map_window.size_px = next;
                *resized = true;
            }
        } else if hit.iter().any(|e| surface_marks.contains(*e)) {
            if let Some(radius) = map_state.zoom_radius {
                let yalms_per_px = 2.0 * radius / size_px;
                map_state.pan -= delta / scale * yalms_per_px;
            }
        }
    }
}

/// A click on a button or on a row of the list.
pub fn map_window_click_system(
    mode: Res<InputMode>,
    mut clicks: MessageReader<PointerClick>,
    parents: Query<&ChildOf>,
    buttons: Query<&MapButton>,
    rows: Query<&MapPanelRow>,
    state: Res<SceneState>,
    catalog: Res<ChangeMapCatalog>,
    mut map_state: ResMut<MapScreenState>,
    mut filters: ResMut<MarkerFilters>,
    mut activated: MessageWriter<MapRowActivated>,
) {
    let clicked: Vec<Entity> = clicks
        .read()
        .filter(|click| click.button == PointerButton::Primary)
        .map(|click| click.entity)
        .collect();
    if !crate::hud::menu::root_grouped() || !map_open(&mode) {
        return;
    }
    for entity in clicked {
        let hit = chain(entity, &parents);
        if let Some(button) = hit.iter().find_map(|e| buttons.get(*e).ok()) {
            match button {
                MapButton::Centre => {
                    map_state.pan = Vec2::ZERO;
                    map_state.viewed = None;
                }
                MapButton::Fit => {
                    map_state.zoom_radius = None;
                    map_state.pan = Vec2::ZERO;
                }
                MapButton::Maps => {
                    let list = map_state.mode != MapSubMode::ChangeMap;
                    map_state.mode = if list {
                        MapSubMode::ChangeMap
                    } else {
                        MapSubMode::Command
                    };
                    map_state.cursor = 0;
                }
                MapButton::Filter(category) => filters.toggle(*category),
            }
            continue;
        }
        let Some(row) = hit.iter().find_map(|e| rows.get(*e).ok()) else {
            continue;
        };
        let index = map_screen::panel_scroll_start(map_state.cursor) + row.slot;
        match map_state.mode {
            MapSubMode::ChangeMap => {
                let targets = change_map_targets(&map_state, &state.snapshot, &catalog);
                if let Some(target) = targets.get(index).copied() {
                    map_state.viewed = Some(target);
                    map_state.zoom_radius = None;
                    map_state.pan = Vec2::ZERO;
                    map_state.cursor = index;
                }
            }
            MapSubMode::Command => {
                if index < COMMAND_ROWS.len() {
                    map_state.cursor = index;
                    activated.write(MapRowActivated {
                        mode: MapSubMode::Command,
                        index,
                    });
                }
            }
            MapSubMode::WideScan => {
                map_state.cursor = index;
                activated.write(MapRowActivated {
                    mode: MapSubMode::WideScan,
                    index,
                });
            }
            MapSubMode::Markers => map_state.cursor = index,
        }
    }
}

fn place(node: &mut Node, at: Option<Vec2>) {
    let display = if at.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
    if let Some(at) = at {
        let (left, top) = (Val::Px(at.x), Val::Px(at.y));
        if node.left != left {
            node.left = left;
        }
        if node.top != top {
            node.top = top;
        }
    }
}

/// Shows the state of each button.
pub fn map_window_buttons_system(
    mode: Res<InputMode>,
    filters: Res<MarkerFilters>,
    map_state: Res<MapScreenState>,
    mut buttons: Query<(&MapButton, &Hovered, &mut BackgroundColor, &mut BorderColor)>,
    extent: Res<map_screen::MapPanelExtent>,
    mut thumbs: Query<&mut Node, With<MapListThumb>>,
) {
    if !crate::hud::menu::root_grouped() || !map_open(&mode) {
        return;
    }
    if let Ok(mut thumb) = thumbs.single_mut() {
        let long = extent.total > PANEL_ROWS;
        let display = if long { Display::Flex } else { Display::None };
        if thumb.display != display {
            thumb.display = display;
        }
        if long {
            let total = extent.total as f32;
            let start = map_screen::panel_scroll_start(map_state.cursor) as f32;
            let height = Val::Percent(PANEL_ROWS as f32 / total * FULL_PCT);
            let top = Val::Percent((start / total * FULL_PCT).min(FULL_PCT));
            if thumb.height != height {
                thumb.height = height;
            }
            if thumb.top != top {
                thumb.top = top;
            }
        }
    }
    for (button, hovered, mut background, mut border) in &mut buttons {
        let on = match button {
            MapButton::Filter(category) => filters.is_visible(*category),
            MapButton::Maps => map_state.mode == MapSubMode::ChangeMap,
            MapButton::Centre | MapButton::Fit => false,
        };
        let fill = if on {
            palette::SELECT_BG
        } else if hovered.0 {
            palette::SLOT_EDGE
        } else {
            palette::TITLE_BAR_BG
        };
        if background.0 != fill {
            background.0 = fill;
        }
        let edge = BorderColor::all(if on {
            palette::EDGE
        } else {
            palette::SLOT_EDGE
        });
        if *border != edge {
            *border = edge;
        }
    }
}

/// Shows the name of each party member on the map, and the name of the marker under the pointer.
#[allow(clippy::type_complexity)]
pub fn map_window_names_system(
    mode: Res<InputMode>,
    graphics: Res<GraphicsSettings>,
    state: Res<SceneState>,
    map_state: Res<MapScreenState>,
    map_view: Res<MapView>,
    filters: Res<MarkerFilters>,
    surfaces: Query<&RelativeCursorPosition, With<MapScreenRoot>>,
    q_self: Query<&Transform, With<IsSelf>>,
    q_entities: Query<(&Transform, &WorldEntity), Without<IsSelf>>,
    mut party_q: Query<(&MapPartyName, &mut Text, &mut Node), Without<MapHoverName>>,
    mut hover_q: Query<(&mut Text, &mut Node), (With<MapHoverName>, Without<MapPartyName>)>,
) {
    if !crate::hud::menu::root_grouped() || !map_open(&mode) {
        return;
    }
    let snap = &state.snapshot;
    let size_px = graphics.map_window.clamped().size_px;
    let live = map_state
        .viewed_override(snap.zone_id.unwrap_or(0))
        .is_none();
    let aabb = map_view.visible_aabb.filter(|_| live);
    let on_map = |world: Vec3| {
        aabb.and_then(|aabb| aabb.world_to_uv_or_offscreen(world))
            .map(|uv| uv * size_px)
    };
    let others: Vec<u32> = snap
        .party
        .iter()
        .map(|member| member.id)
        .filter(|id| snap.self_char_id != Some(*id))
        .collect();
    for (slot, mut text, mut node) in &mut party_q {
        let member = others.get(slot.0).and_then(|id| {
            let at = q_entities
                .iter()
                .find(|(_, entity)| entity.id == *id)
                .and_then(|(transform, _)| on_map(transform.translation))?;
            let name = snap
                .party
                .iter()
                .find(|member| member.id == *id)
                .and_then(|member| member.name.clone())?;
            Some((name, at))
        });
        if let Some((name, _)) = &member {
            if **text != *name {
                **text = name.clone();
            }
        }
        place(&mut node, member.map(|(_, at)| at + NAME_OFFSET_PX));
    }
    let Ok((mut text, mut node)) = hover_q.single_mut() else {
        return;
    };
    let cursor = surfaces
        .single()
        .ok()
        .filter(|cursor| cursor.cursor_over())
        .and_then(|cursor| cursor.normalized)
        .map(|centred| (centred + Vec2::splat(0.5)) * size_px);
    let nearest = cursor.and_then(|cursor| {
        let own = q_self
            .single()
            .ok()
            .and_then(|transform| on_map(transform.translation))
            .map(|at| (SELF_NAME.to_string(), at));
        let seen = q_entities.iter().filter_map(|(transform, entity)| {
            let record = snap.entities.iter().find(|e| e.id == entity.id)?;
            let category = match record.kind {
                kuluu_snapshot::EntityKind::Pc if others.contains(&record.id) => {
                    MarkerCategory::Party
                }
                kuluu_snapshot::EntityKind::Pc => MarkerCategory::Pc,
                kuluu_snapshot::EntityKind::Npc => MarkerCategory::Npc,
                kuluu_snapshot::EntityKind::Mob => MarkerCategory::Mob,
                kuluu_snapshot::EntityKind::Pet => MarkerCategory::Pet,
                kuluu_snapshot::EntityKind::Other => return None,
            };
            if !filters.is_visible(category) {
                return None;
            }
            Some((record.name.clone()?, on_map(transform.translation)?))
        });
        own.into_iter()
            .chain(seen)
            .map(|(name, at)| (name, at, at.distance(cursor)))
            .filter(|(_, _, distance)| *distance <= HOVER_REACH_PX)
            .min_by(|a, b| a.2.total_cmp(&b.2))
    });
    if let Some((name, _, _)) = &nearest {
        if **text != *name {
            **text = name.clone();
        }
    }
    place(&mut node, nearest.map(|(_, at, _)| at + NAME_OFFSET_PX));
}

/// The minimap gets a text for the name of the marker under the pointer.
pub fn spawn_minimap_hover_name(
    roots: Query<Entity, Added<crate::minimap::MinimapRoot>>,
    mut commands: Commands,
) {
    for root in &roots {
        commands.spawn((name_tag(MinimapHoverName), ChildOf(root)));
    }
}

/// Shows the name of the marker under the pointer on the minimap.
pub fn minimap_hover_name_system(
    state: Res<SceneState>,
    view: Res<crate::minimap::MinimapView>,
    filters: Res<MarkerFilters>,
    roots: Query<&RelativeCursorPosition, With<crate::minimap::MinimapRoot>>,
    q_self: Query<&Transform, With<IsSelf>>,
    q_entities: Query<(&Transform, &WorldEntity), Without<IsSelf>>,
    mut hover_q: Query<(&mut Text, &mut Node), With<MinimapHoverName>>,
) {
    let Ok((mut text, mut node)) = hover_q.single_mut() else {
        return;
    };
    let size_px = crate::minimap::MINIMAP_UI_SIZE_PX;
    let snap = &state.snapshot;
    let on_map = |world: Vec3| {
        view.visible_aabb
            .and_then(|aabb| aabb.world_to_uv_or_offscreen(world))
            .map(|uv| uv * size_px)
    };
    let cursor = roots
        .single()
        .ok()
        .filter(|cursor| cursor.cursor_over())
        .and_then(|cursor| cursor.normalized)
        .map(|centred| (centred + Vec2::splat(0.5)) * size_px);
    let nearest = cursor.and_then(|cursor| {
        let own = q_self
            .single()
            .ok()
            .and_then(|transform| on_map(transform.translation))
            .map(|at| (SELF_NAME.to_string(), at));
        let seen = q_entities.iter().filter_map(|(transform, entity)| {
            let record = snap.entities.iter().find(|e| e.id == entity.id)?;
            let category = match record.kind {
                kuluu_snapshot::EntityKind::Pc
                    if snap.party.iter().any(|member| member.id == record.id) =>
                {
                    MarkerCategory::Party
                }
                kuluu_snapshot::EntityKind::Pc => MarkerCategory::Pc,
                kuluu_snapshot::EntityKind::Npc => MarkerCategory::Npc,
                kuluu_snapshot::EntityKind::Mob => MarkerCategory::Mob,
                kuluu_snapshot::EntityKind::Pet => MarkerCategory::Pet,
                kuluu_snapshot::EntityKind::Other => return None,
            };
            if !filters.is_visible(category) {
                return None;
            }
            Some((record.name.clone()?, on_map(transform.translation)?))
        });
        own.into_iter()
            .chain(seen)
            .map(|(name, at)| (name, at, at.distance(cursor)))
            .filter(|(_, _, distance)| *distance <= HOVER_REACH_PX)
            .min_by(|a, b| a.2.total_cmp(&b.2))
    });
    if let Some((name, _, _)) = &nearest {
        if **text != *name {
            **text = name.clone();
        }
    }
    place(&mut node, nearest.map(|(_, at, _)| at + NAME_OFFSET_PX));
}
