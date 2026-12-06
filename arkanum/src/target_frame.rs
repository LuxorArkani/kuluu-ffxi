//! The target frame: the name, the health and the distance of the target. For an enemy it also has
//! the level, the difficulty and a button for the details. Tier: enhanced.
//!
//! The frame is made one time. Each value changes in its place, so nothing flickers.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::action_bar::{SlotIcon, SlotIconLoader};
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState, Target};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{Entity, EntityKind};

use crate::foe::difficulty_words;
use crate::library::{Document, Library};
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
const EFFECT_ICONS: usize = 16;
const EFFECT_ICON_PX: f32 = 18.0;
const EFFECT_GAP_PX: f32 = 2.0;
/// The enmity list shows this many names.
const HATE_LINES: usize = 4;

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

/// The icon of one effect of the enemy, by its place.
#[derive(Component)]
pub struct TargetEffectIcon(usize);

/// The name and the time of the effect under the pointer, then whom the enemy attacks and the
/// enmity list.
#[derive(Component)]
pub struct TargetWatchText;

/// One effect on the enemy that the client watches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WatchedEffect {
    pub effect: u16,
    pub icon: u16,
    /// The seconds that it had when the document came. 0 is no end.
    pub seconds: f64,
}

/// What the server says about the enemy that the client watches: its effects, whom it attacks,
/// and its enmity list. The document is "foefx", see `modules/arkanum/lua/foes.lua`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Watched {
    pub enemy: u32,
    /// The id and the name of the entity that the enemy attacks.
    pub attacks: Option<(u32, String)>,
    pub effects: Vec<WatchedEffect>,
    /// The id, the name and the share of the enmity, the highest first.
    pub hate: Vec<(u32, String, f64)>,
}

impl Watched {
    pub fn read(document: &Document) -> Self {
        let head = &document.head;
        let attacks = (head.id(2) != 0).then(|| (head.id(2), head.text(3).to_string()));
        let mut effects = Vec::new();
        let mut hate = Vec::new();
        for row in &document.rows {
            match row.text(0) {
                "effect" => effects.push(WatchedEffect {
                    effect: row.whole(1) as u16,
                    icon: row.whole(2) as u16,
                    seconds: row.number(4),
                }),
                "hate" => hate.push((
                    row.id(1),
                    row.text(2).to_string(),
                    row.number(3) + row.number(4),
                )),
                _ => {}
            }
        }
        let total: f64 = hate.iter().map(|(_, _, amount)| amount).sum();
        if total > 0.0 {
            for entry in &mut hate {
                entry.2 /= total;
            }
        }
        Self {
            enemy: head.id(1),
            attacks,
            effects,
            hate,
        }
    }
}

/// The enemy that the client told the server to watch, and the character that told it.
#[derive(Resource, Debug, Default)]
pub struct WatchState {
    sent: Option<(u32, Option<u32>)>,
}

/// Tells the server which enemy the target frame shows, so that the "foefx" document comes for it.
/// After a change of control the new character tells it again.
pub fn watch_target_system(
    target: Res<Target>,
    scene: Res<SceneState>,
    library: Res<Library>,
    cmd_tx: Option<Res<CommandTx>>,
    mut state: ResMut<WatchState>,
) {
    let (Some(cmd_tx), true) = (cmd_tx, library.known) else {
        return;
    };
    let snap = &scene.snapshot;
    let enemy = target
        .id
        .and_then(|id| snap.entities.iter().find(|e| e.id == id))
        .filter(|entity| entity.kind == EntityKind::Mob)
        .map_or(0, |entity| entity.id);
    let wanted = (enemy, snap.self_char_id);
    if state.sent == Some(wanted) || (enemy == 0 && state.sent.is_none_or(|(id, _)| id == 0)) {
        return;
    }
    state.sent = Some(wanted);
    let request = CompanionRequest::Line {
        text: format!("watch {enemy}"),
    };
    let _ = cmd_tx.0.try_send(AgentCommand::Companion { request });
}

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
            frame
                .spawn((
                    Node {
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(EFFECT_GAP_PX),
                        row_gap: Val::Px(EFFECT_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|strip| {
                    for place in 0..EFFECT_ICONS {
                        strip.spawn((
                            TargetEffectIcon(place),
                            ImageNode::default(),
                            Node {
                                display: Display::None,
                                width: Val::Px(EFFECT_ICON_PX),
                                height: Val::Px(EFFECT_ICON_PX),
                                ..default()
                            },
                        ));
                    }
                });
            frame.spawn((
                TargetDetail,
                Text::new(""),
                text_font(DETAIL_FONT_PX),
                TextColor(palette::MUTED),
                Pickable::IGNORE,
            ));
            frame.spawn((
                TargetWatchText,
                Node {
                    display: Display::None,
                    ..default()
                },
                Text::new(""),
                text_font(DETAIL_FONT_PX),
                TextColor(palette::TEXT),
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

/// The text for one effect of the enemy: its name, and the time that it has left.
fn effect_line(effect: WatchedEffect, came_at: f64, now: f64) -> String {
    let name = ffxi_vocab::status_names::lookup(effect.icon)
        .map_or_else(|| format!("Effect {}", effect.effect), str::to_string);
    if effect.seconds <= 0.0 {
        return name;
    }
    let left = (effect.seconds - (now - came_at)).max(0.0);
    format!("{name}  {left:.0} s")
}

/// The lines under the frame: the effect under the pointer, whom the enemy attacks, and who has
/// the most enmity.
fn watch_lines(watched: &Watched, hovered: Option<String>) -> Vec<String> {
    let mut lines: Vec<String> = hovered.into_iter().collect();
    if let Some((_, name)) = &watched.attacks {
        lines.push(format!("Attacks: {name}"));
    }
    for (place, (_, name, share)) in watched.hate.iter().take(HATE_LINES).enumerate() {
        let percent = share * f64::from(PERCENT_FULL);
        lines.push(format!("{}. {name}  {percent:.0}%", place + 1));
    }
    lines
}

/// The effects on the enemy, whom it attacks, and its enmity list, from the "foefx" document.
#[allow(clippy::type_complexity)]
pub fn update_target_watch(
    target: Res<Target>,
    library: Res<Library>,
    time: Res<Time<Real>>,
    under: Res<UnderPointer>,
    mut loader: SlotIconLoader,
    mut icons: Query<(
        bevy::prelude::Entity,
        &TargetEffectIcon,
        &mut ImageNode,
        &mut Node,
    )>,
    mut text: Query<(&mut Text, &mut Node), (With<TargetWatchText>, Without<TargetEffectIcon>)>,
) {
    let document = library.get("foefx");
    let watched = document
        .map(Watched::read)
        .filter(|watched| watched.enemy != 0 && target.id == Some(watched.enemy))
        .unwrap_or_default();
    let came_at = document.map_or(0.0, |document| document.came_at);
    let now = time.elapsed_secs_f64();
    let mut hovered = None;
    for (entity, icon, mut image, mut node) in &mut icons {
        let effect = watched.effects.get(icon.0).copied();
        set_display(
            &mut node,
            if effect.is_some() {
                Display::Flex
            } else {
                Display::None
            },
        );
        let Some(effect) = effect else {
            continue;
        };
        if let Some(handle) = loader.image(SlotIcon::Status(effect.icon)) {
            if image.image != handle {
                image.image = handle;
            }
        }
        if under.0.contains(&entity) {
            hovered = Some(effect_line(effect, came_at, now));
        }
    }
    if let Ok((mut text, mut node)) = text.single_mut() {
        let lines = watch_lines(&watched, hovered);
        set_display(
            &mut node,
            if lines.is_empty() {
                Display::None
            } else {
                Display::Flex
            },
        );
        set_text(&mut text, lines.join("\n"));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_watch_document_gives_the_effects_the_attacked_and_the_shares_of_enmity() {
        let document = Document::parse(
            "foefx\t17\t4001\tEmbers\neffect\t134\t134\t1\t12\nhate\t4001\tEmbers\t300\t100\t1\nhate\t4002\tSmokey\t50\t50\t1",
        );
        let watched = Watched::read(&document);
        assert_eq!(watched.enemy, 17);
        assert_eq!(watched.attacks, Some((4001, "Embers".to_string())));
        assert_eq!(watched.effects.len(), 1);
        assert_eq!(watched.effects[0].icon, 134);
        assert!((watched.effects[0].seconds - 12.0).abs() < f64::EPSILON);
        assert_eq!(watched.hate[0].0, 4001);
        assert!((watched.hate[0].2 - 0.8).abs() < 1e-9);
        let lines = watch_lines(&watched, None);
        assert_eq!(lines[0], "Attacks: Embers");
        assert_eq!(lines[1], "1. Embers  80%");
    }

    #[test]
    fn a_gone_enemy_has_no_rows() {
        let watched = Watched::read(&Document::parse("foefx\t0\t0\t"));
        assert_eq!(watched.enemy, 0);
        assert!(watched.attacks.is_none());
        assert!(watch_lines(&watched, None).is_empty());
    }
}
