//! The target frame: the name, the health and the distance of the target. For an enemy it also has
//! the level, the difficulty and a button for the details. Tier: enhanced.
//!
//! The frame is made one time. Each value changes in its place, so nothing flickers.

use bevy::prelude::*;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState, Target};
use kuluu_snapshot::{Entity, EntityKind};

use crate::foe::difficulty_words;
use crate::library::Library;
use crate::marks::sign_of;
use crate::panel::LookAsk;
use crate::targeting::Notice;
use crate::ui::{palette, Movable, UiBlock, UnderPointer};

const FRAME_WIDTH_PX: f32 = 290.0;
const FRAME_TOP_PX: f32 = 28.0;
const FRAME_PAD_PX: f32 = 8.0;
const FRAME_GAP_PX: f32 = 5.0;
const FRAME_BORDER_PX: f32 = 1.0;
const FRAME_RADIUS_PX: f32 = 6.0;
const NAME_FONT_PX: f32 = 16.0;
const DETAIL_FONT_PX: f32 = 12.0;
const BAR_HEIGHT_PX: f32 = 14.0;
const BAR_RADIUS_PX: f32 = 3.0;
const LOOK_LABEL: &str = "Details";
const LOOK_PAD_X_PX: f32 = 7.0;
const LOOK_PAD_Y_PX: f32 = 2.0;
const LOOK_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const LOOK_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.22);
const NOTICE_TOP_PX: f32 = 120.0;
const NOTICE_FONT_PX: f32 = 14.0;
const PERCENT_FULL: f32 = 100.0;
const HALF_PERCENT: f32 = 50.0;

#[derive(Component)]
pub struct TargetFrame;

#[derive(Component)]
pub struct TargetName;

#[derive(Component)]
pub struct TargetDetail;

/// The row of the health bar. An entity with no health value has no bar.
#[derive(Component)]
pub struct TargetHealthRow;

#[derive(Component)]
pub struct TargetHealthFill;

#[derive(Component)]
pub struct TargetHealthText;

/// The level and the difficulty of an enemy, with the button for the details.
#[derive(Component)]
pub struct TargetFoeRow;

#[derive(Component)]
pub struct TargetFoeText;

#[derive(Component)]
pub struct TargetLook;

#[derive(Component)]
pub struct NoticeText;

pub fn spawn_target_frame(mut commands: Commands) {
    let home = Vec2::new(-FRAME_WIDTH_PX / 2.0, FRAME_TOP_PX);
    commands
        .spawn((
            TargetFrame,
            UiBlock,
            Movable::at("target", home),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Px(0.0),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                width: Val::Px(FRAME_WIDTH_PX),
                display: Display::None,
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
                TargetName,
                Text::new(""),
                text_font(NAME_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
            frame
                .spawn((
                    TargetFoeRow,
                    Node {
                        display: Display::None,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    row.spawn((
                        TargetFoeText,
                        Text::new(""),
                        text_font(DETAIL_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                    row.spawn((
                        TargetLook,
                        UiBlock,
                        Node {
                            padding: UiRect::axes(Val::Px(LOOK_PAD_X_PX), Val::Px(LOOK_PAD_Y_PX)),
                            border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX)),
                            ..default()
                        },
                        BackgroundColor(LOOK_IDLE),
                        Text::new(LOOK_LABEL),
                        text_font(DETAIL_FONT_PX),
                        TextColor(palette::TEXT),
                    ));
                });
            frame
                .spawn((
                    TargetHealthRow,
                    Node {
                        width: Val::Percent(PERCENT_FULL),
                        height: Val::Px(BAR_HEIGHT_PX),
                        border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX)),
                        overflow: Overflow::clip(),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(palette::WELL),
                    Pickable::IGNORE,
                ))
                .with_children(|bar| {
                    bar.spawn((
                        TargetHealthFill,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(0.0),
                            width: Val::Percent(PERCENT_FULL),
                            height: Val::Percent(PERCENT_FULL),
                            ..default()
                        },
                        BackgroundColor(palette::HEALTH),
                        Pickable::IGNORE,
                    ));
                    bar.spawn((
                        TargetHealthText,
                        Text::new(""),
                        text_font(DETAIL_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                });
            frame.spawn((
                TargetDetail,
                Text::new(""),
                text_font(DETAIL_FONT_PX),
                TextColor(palette::MUTED),
                Pickable::IGNORE,
            ));
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(NOTICE_TOP_PX),
                width: Val::Percent(PERCENT_FULL),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn((
                NoticeText,
                Text::new(""),
                text_font(NOTICE_FONT_PX),
                TextColor(palette::NOTICE),
                Pickable::IGNORE,
            ));
        });
}

fn kind_label(entity: &Entity, is_self: bool) -> &'static str {
    if is_self {
        return "You";
    }
    match entity.kind {
        EntityKind::Mob => "Enemy",
        EntityKind::Pc => "Player",
        EntityKind::Npc => "NPC",
        EntityKind::Pet => "Pet",
        _ if entity.is_door() => "Door",
        _ => "Object",
    }
}

/// The health of an object, a door or a person in a town is always full and tells nothing.
fn health(entity: &Entity) -> Option<u8> {
    let fights = matches!(
        entity.kind,
        EntityKind::Mob | EntityKind::Pc | EntityKind::Pet
    );
    entity
        .hp_pct
        .filter(|percent| fights || f32::from(*percent) < PERCENT_FULL)
}

fn name_colour(kind: EntityKind) -> Color {
    match kind {
        EntityKind::Mob => palette::ENEMY,
        EntityKind::Pc => palette::PLAYER,
        _ => palette::NPC,
    }
}

fn set_text(text: &mut Text, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

fn set_display(node: &mut Node, display: Display) {
    if node.display != display {
        node.display = display;
    }
}

#[allow(clippy::type_complexity)]
pub fn update_target_frame(
    target: Res<Target>,
    scene: Res<SceneState>,
    mut frame: Query<&mut Node, With<TargetFrame>>,
    mut name: Query<(&mut Text, &mut TextColor), With<TargetName>>,
    mut detail: Query<&mut Text, (With<TargetDetail>, Without<TargetName>)>,
    mut health_row: Query<&mut Node, (With<TargetHealthRow>, Without<TargetFrame>)>,
    mut health_fill: Query<
        &mut Node,
        (
            With<TargetHealthFill>,
            Without<TargetFrame>,
            Without<TargetHealthRow>,
        ),
    >,
    mut health_text: Query<
        &mut Text,
        (
            With<TargetHealthText>,
            Without<TargetName>,
            Without<TargetDetail>,
        ),
    >,
) {
    let Ok(mut frame) = frame.single_mut() else {
        return;
    };
    let snap = &scene.snapshot;
    let entity = target
        .id
        .and_then(|id| snap.entities.iter().find(|e| e.id == id));
    let Some(entity) = entity else {
        set_display(&mut frame, Display::None);
        return;
    };
    set_display(&mut frame, Display::Flex);
    let is_self = Some(entity.id) == snap.self_char_id;
    if let Ok((mut text, mut colour)) = name.single_mut() {
        set_text(&mut text, entity.name.clone().unwrap_or_default());
        let wanted = name_colour(entity.kind);
        if colour.0 != wanted {
            colour.0 = wanted;
        }
    }
    if let Ok(mut text) = detail.single_mut() {
        let label = kind_label(entity, is_self);
        let line = if is_self {
            label.to_string()
        } else {
            let self_pos = snap.self_pos.pos;
            let (dx, dy, dz) = (
                entity.pos.x - self_pos.x,
                entity.pos.y - self_pos.y,
                entity.pos.z - self_pos.z,
            );
            let yalms = (dx * dx + dy * dy + dz * dz).sqrt();
            format!("{label}  -  {yalms:.1} yalms")
        };
        set_text(&mut text, line);
    }
    if let Ok(mut row) = health_row.single_mut() {
        set_display(
            &mut row,
            if health(entity).is_some() {
                Display::Flex
            } else {
                Display::None
            },
        );
    }
    if let Some(percent) = health(entity) {
        if let Ok(mut fill) = health_fill.single_mut() {
            let width = Val::Percent(f32::from(percent).min(PERCENT_FULL));
            if fill.width != width {
                fill.width = width;
            }
        }
        if let Ok(mut text) = health_text.single_mut() {
            set_text(&mut text, format!("{percent}%"));
        }
    }
}

/// Shows what the server says about the enemy, and opens its details at a click.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_target_foe(
    target: Res<Target>,
    library: Res<Library>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    mut look: ResMut<LookAsk>,
    mut row: Query<&mut Node, With<TargetFoeRow>>,
    mut text: Query<(&mut Text, &mut TextColor), With<TargetFoeText>>,
    mut button: Query<(bevy::prelude::Entity, &mut BackgroundColor), With<TargetLook>>,
) {
    let (Ok(mut row), Ok((mut text, mut tint)), Ok((button, mut fill))) =
        (row.single_mut(), text.single_mut(), button.single_mut())
    else {
        return;
    };
    let foe = target
        .id
        .and_then(|id| library.foes.get(&id).map(|foe| (id, foe)));
    let Some((id, foe)) = foe else {
        set_display(&mut row, Display::None);
        return;
    };
    set_display(&mut row, Display::Flex);
    let (words, colour) = difficulty_words(foe.difficulty);
    let sign = sign_of(&library, id).map_or_else(String::new, |(name, _)| format!("  [{name}]"));
    set_text(&mut text, format!("{}  {words}{sign}", foe.level));
    if tint.0 != colour {
        tint.0 = colour;
    }
    let over = under.0.contains(&button);
    let wanted = if over { LOOK_HOVER } else { LOOK_IDLE };
    if fill.0 != wanted {
        fill.0 = wanted;
    }
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    if over && clicked {
        look.0 = Some(id);
    }
}

pub fn update_notice(
    notice: Res<Notice>,
    time: Res<Time<Real>>,
    mut text: Query<&mut Text, With<NoticeText>>,
) {
    let Ok(mut text) = text.single_mut() else {
        return;
    };
    let shown = if time.elapsed_secs_f64() < notice.until {
        notice.text.clone()
    } else {
        String::new()
    };
    set_text(&mut text, shown);
}
