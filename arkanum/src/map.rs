//! The minimap and the map window. Tier: client-only.
//!
//! The minimap is at the top right of the screen. It shows the area near the
//! character, with a marker for each player, NPC and enemy. The wheel on it
//! changes its scale and a drag moves it. The M key, or the button below the
//! minimap, opens the map of the full area. The engine makes the pictures and
//! the markers: this module gives them their windows.

use std::collections::HashMap;

use bevy::prelude::*;
use kuluu_render::components::{IsSelf, WorldEntity};
use kuluu_render::hud::style::text_font;
use kuluu_render::minimap::overlay::{
    sync_marker_layer, MarkerCategory, MarkerContext, MarkerFilters, MarkerNode, MinimapDot,
};
use kuluu_render::minimap::{
    spawn_minimap_as_child, MinimapMode, MinimapState, MinimapVisible, MINIMAP_UI_SIZE_PX,
};
use kuluu_render::nameplate_color::NameColorTable;
use kuluu_render::{EntityTable, LockOn, MousePointer, SceneState, Target};

use crate::options::{WindowInput, WindowKey};
use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const FRAME_EDGE_PX: f32 = 16.0;
const FRAME_PAD_PX: f32 = 6.0;
const FRAME_GAP_PX: f32 = 4.0;
const FRAME_BORDER_PX: f32 = 1.0;
const FRAME_RADIUS_PX: f32 = 6.0;
const MAP_SIDE_PX: f32 = 600.0;
const WINDOW_PAD_PX: f32 = 10.0;
const WINDOW_GAP_PX: f32 = 8.0;
const HALF_PERCENT: f32 = 50.0;
const FULL_PERCENT: f32 = 100.0;
const TITLE_FONT_PX: f32 = 15.0;
const TEXT_FONT_PX: f32 = 13.0;
const BUTTON_PAD_X_PX: f32 = 10.0;
const BUTTON_PAD_Y_PX: f32 = 4.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const OPEN_LABEL: &str = "Map (M)";
const NO_PICTURE: &str = "There is no map of this area.";
const UNKNOWN_AREA: &str = "Unknown area";

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MapUi {
    pub open: bool,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapButton {
    Open,
    Close,
}

#[derive(Component)]
pub struct MapWindow;

/// The name of the area. The minimap and the map window each have one.
#[derive(Component)]
pub struct AreaName;

/// The square of the map grid that the character is in.
#[derive(Component)]
pub struct GridPlace;

#[derive(Component)]
pub struct MapPicture;

#[derive(Component)]
pub struct MapLayer;

#[derive(Component)]
pub struct MapEmptyLine;

fn button(kind: MapButton, label: &str) -> impl Bundle {
    (
        kind,
        Node {
            padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(BUTTON_IDLE),
        Text::new(label),
        text_font(TEXT_FONT_PX),
        TextColor(palette::TEXT),
    )
}

fn fill_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(FULL_PERCENT),
        height: Val::Percent(FULL_PERCENT),
        ..default()
    }
}

fn line_between() -> Node {
    Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        column_gap: Val::Px(WINDOW_GAP_PX),
        ..default()
    }
}

pub fn spawn_map(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands
        .spawn((
            UiBlock,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(FRAME_EDGE_PX),
                top: Val::Px(FRAME_EDGE_PX),
                width: Val::Px(MINIMAP_UI_SIZE_PX + 2.0 * (FRAME_PAD_PX + FRAME_BORDER_PX)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(FRAME_GAP_PX),
                padding: UiRect::all(Val::Px(FRAME_PAD_PX)),
                border: UiRect::all(Val::Px(FRAME_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(FRAME_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::PANEL),
            BorderColor::all(palette::EDGE),
        ))
        .with_children(|frame| {
            frame.spawn((
                AreaName,
                Text::new(""),
                text_font(TEXT_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
            spawn_minimap_as_child(frame, &mut images);
            frame
                .spawn((line_between(), Pickable::IGNORE))
                .with_children(|foot| {
                    foot.spawn((
                        GridPlace,
                        Text::new(""),
                        text_font(TEXT_FONT_PX),
                        TextColor(palette::MUTED),
                        Pickable::IGNORE,
                    ));
                    foot.spawn(button(MapButton::Open, OPEN_LABEL));
                });
        });

    let side = MAP_SIDE_PX + 2.0 * WINDOW_PAD_PX;
    let home = Vec2::new(-side / 2.0, -side / 2.0 - TITLE_FONT_PX);
    commands
        .spawn((
            MapWindow,
            UiBlock,
            Movable::at("map", home),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Percent(HALF_PERCENT),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(WINDOW_GAP_PX),
                padding: UiRect::all(Val::Px(WINDOW_PAD_PX)),
                border: UiRect::all(Val::Px(FRAME_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(FRAME_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::WINDOW),
            BorderColor::all(palette::EDGE),
            GlobalZIndex(1),
        ))
        .with_children(|window| {
            window
                .spawn((line_between(), Pickable::IGNORE))
                .with_children(|header| {
                    header.spawn((
                        AreaName,
                        Text::new(""),
                        text_font(TITLE_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                    header.spawn((
                        GridPlace,
                        Text::new(""),
                        text_font(TEXT_FONT_PX),
                        TextColor(palette::NOTICE),
                        Node {
                            flex_grow: 1.0,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    header.spawn(button(MapButton::Close, "X"));
                });
            window
                .spawn((
                    Node {
                        width: Val::Px(MAP_SIDE_PX),
                        height: Val::Px(MAP_SIDE_PX),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(palette::WELL),
                    Pickable::IGNORE,
                ))
                .with_children(|surface| {
                    surface.spawn((
                        MapEmptyLine,
                        Text::new(NO_PICTURE),
                        text_font(TEXT_FONT_PX),
                        TextColor(palette::MUTED),
                        Pickable::IGNORE,
                    ));
                    surface.spawn((
                        MapPicture,
                        ImageNode {
                            color: Color::NONE,
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                        fill_node(),
                        Pickable::IGNORE,
                    ));
                    surface.spawn((MapLayer, fill_node(), Pickable::IGNORE));
                });
        });
}

pub fn map_input_system(
    mut input: WindowInput,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    buttons: Query<&MapButton>,
    mut ui: ResMut<MapUi>,
    mut focus: ResMut<TextFocus>,
) {
    let mut open = ui.open;
    if input.wants(WindowKey::Map, &focus) {
        open = !open;
    } else if open && input.escapes(&focus) {
        // Escape closes the window, and that press does nothing else.
        open = false;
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
        Some(MapButton::Open) => open = !open,
        Some(MapButton::Close) => open = false,
        None => {}
    }
    if ui.open != open {
        ui.open = open;
    }
}

/// The name of the area for the player.
pub(crate) fn area_name(zone: Option<u16>) -> String {
    zone.and_then(kuluu_nav::zone_name)
        .map_or_else(|| UNKNOWN_AREA.to_string(), readable_name)
}

/// The names that have an apostrophe at the end of a word.
const POSSESSIVES: [(&str, &str); 5] = [
    ("Delkfutts ", "Delkfutt's "),
    ("Carpenters ", "Carpenters' "),
    ("Sealions ", "Sealion's "),
    ("Dragons ", "Dragon's "),
    ("Crawlers ", "Crawlers' "),
];

/// The names of the engine have no apostrophe and no space. A lower-case letter before a capital
/// letter in one word is where the apostrophe goes, as in "San d'Oria" and "Pso'Xja".
pub(crate) fn readable_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 2);
    let mut last = ' ';
    for letter in name.chars() {
        if letter == '_' {
            out.push(' ');
        } else {
            if last.is_lowercase() && letter.is_uppercase() {
                out.push('\'');
            }
            out.push(letter);
        }
        last = letter;
    }
    for (plain, owned) in POSSESSIVES {
        out = out.replace(plain, owned);
    }
    out
}

pub(crate) fn grid_label(column: char, row: u8) -> String {
    format!("({column}-{row})")
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_map(
    scene: Res<SceneState>,
    ui: Res<MapUi>,
    state: Res<MinimapState>,
    mode: Res<MinimapMode>,
    under: Res<UnderPointer>,
    own: Query<&Transform, With<IsSelf>>,
    mut visible: ResMut<MinimapVisible>,
    mut filters: ResMut<MarkerFilters>,
    mut texts: ParamSet<(
        Query<&mut Text, With<AreaName>>,
        Query<&mut Text, With<GridPlace>>,
    )>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<MapWindow>>,
        Query<&mut Node, With<MapEmptyLine>>,
    )>,
    mut picture: Query<&mut ImageNode, With<MapPicture>>,
    mut fills: Query<(Entity, &mut BackgroundColor), With<MapButton>>,
) {
    // The engine starts with the minimap off and with markers for the party only.
    if !visible.0 {
        visible.0 = true;
    }
    for category in MarkerCategory::ALL {
        if !filters.is_visible(category) {
            filters.set(category, true);
        }
    }
    let name = area_name(scene.snapshot.zone_id);
    for mut text in &mut texts.p0() {
        if text.0 != name {
            text.0 = name.clone();
        }
    }
    // The grid is that of the map of the game. A picture that the engine made has no grid.
    let place = match (
        state.retail_image.is_some(),
        state.retail_aabb,
        own.single(),
    ) {
        (true, Some(area), Ok(at)) => {
            let (column, row) = area.world_to_grid(at.translation);
            grid_label(column, row)
        }
        _ => String::new(),
    };
    for mut text in &mut texts.p1() {
        if text.0 != place {
            text.0 = place.clone();
        }
    }
    for (entity, mut fill) in &mut fills {
        let wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    if let Ok(mut window) = nodes.p0().single_mut() {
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
    let handle = match state.resolved_mode(*mode) {
        MinimapMode::Retail => state.retail_image.clone(),
        _ => state.topdown_image.clone(),
    };
    if let Ok(mut line) = nodes.p1().single_mut() {
        let display = if handle.is_some() {
            Display::None
        } else {
            Display::Flex
        };
        if line.display != display {
            line.display = display;
        }
    }
    if let Ok(mut image) = picture.single_mut() {
        let tint = if handle.is_some() {
            Color::WHITE
        } else {
            Color::NONE
        };
        if image.color != tint {
            image.color = tint;
        }
        if let Some(handle) = handle {
            if image.image != handle {
                image.image = handle;
            }
        }
    }
}

/// The markers of the map window. The engine puts a marker on each entity, as on the minimap.
#[allow(clippy::too_many_arguments)]
pub fn update_map_markers(
    scene: Res<SceneState>,
    ui: Res<MapUi>,
    state: Res<MinimapState>,
    mode: Res<MinimapMode>,
    table: Res<EntityTable>,
    target: Res<Target>,
    lock_on: Res<LockOn>,
    filters: Res<MarkerFilters>,
    name_colors: Res<NameColorTable>,
    layer: Query<Entity, With<MapLayer>>,
    own: Query<&Transform, With<IsSelf>>,
    others: Query<(&Transform, &WorldEntity), Without<IsSelf>>,
    mut dots: Query<MarkerNode, With<MinimapDot>>,
    mut by_id: Local<HashMap<u32, Entity>>,
    mut commands: Commands,
) {
    if !ui.open {
        return;
    }
    let (Some(area), Ok(layer)) = (state.active_aabb(*mode), layer.single()) else {
        return;
    };
    let context = MarkerContext::new(&scene, &table, &target, &lock_on, &filters, &name_colors);
    sync_marker_layer(
        area,
        layer,
        &context,
        &own,
        &others,
        &mut by_id,
        &mut commands,
        &mut dots,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_has_a_name_for_the_player() {
        assert_eq!(area_name(None), UNKNOWN_AREA);
        let name = area_name(Some(230));
        assert_eq!(name, "Southern San d'Oria");
        assert_eq!(readable_name("PsoXja"), "Pso'Xja");
        assert_eq!(readable_name("Crawlers_Nest_[S]"), "Crawlers' Nest [S]");
        assert_eq!(readable_name("West_Ronfaure"), "West Ronfaure");
        assert_eq!(grid_label('H', 9), "(H-9)");
    }
}
