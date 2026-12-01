use bevy::prelude::*;
use ffxi_proto::decode::animation;
use kuluu_snapshot::{Entity as SnapEntity, EntityKind, SceneSnapshot};

use crate::hud::menu::root_grouped;
use crate::hud::style::{self, theme};
use crate::hud::window::palette;
use crate::mouse::MousePointer;
use crate::picking::HoveredEntity;
use crate::scene::Target;
use crate::snapshot::SceneState;
use crate::ui_font::Typeface;

#[derive(Component)]
pub struct EntityHoverCard;

#[derive(Component)]
pub struct EntityHoverCardName;

#[derive(Component)]
pub struct EntityHoverCardHp;

/// The kind of the entity in words, at the right of the name. Grouped HUD only.
#[derive(Component)]
pub struct EntityHoverCardKind;

/// The HP bar of the grouped HUD card, and its fill.
#[derive(Component)]
pub struct EntityHoverCardBar;

#[derive(Component)]
pub struct EntityHoverCardFill;

const CARD_OFFSET_PX: Vec2 = Vec2::new(18.0, 18.0);
const CARD_MIN_WIDTH_PX: f32 = 140.0;
const GROUPED_WIDTH_PX: f32 = 200.0;
const GROUPED_RADIUS_PX: f32 = 6.0;
const GROUPED_OPACITY: f32 = 0.92;
const GROUPED_PAD_X_PX: f32 = 8.0;
const GROUPED_PAD_Y_PX: f32 = 5.0;
const GROUPED_ROW_GAP_PX: f32 = 3.0;
const GROUPED_NAME_GAP_PX: f32 = 10.0;
const NAME_FONT_PX: f32 = 13.0;
const DETAIL_FONT_PX: f32 = 11.0;
const BAR_HEIGHT_PX: f32 = 6.0;
const BAR_RADIUS_PX: f32 = 2.0;
const LOW_HP_PCT: u8 = 25;
const MID_HP_PCT: u8 = 50;
const HP_HIGH: Color = Color::srgb(0.30, 0.72, 0.36);
const HP_MID: Color = Color::srgb(0.85, 0.72, 0.25);
const HP_LOW: Color = Color::srgb(0.82, 0.28, 0.25);
const FLAG_SEPARATOR: &str = ", ";
/// The card of the grouped HUD is over each window and over the context menu.
const GROUPED_Z: i32 = 200_000;

pub fn spawn_entity_hover_card(mut commands: Commands) {
    if root_grouped() {
        spawn_grouped_card(&mut commands);
        return;
    }
    commands
        .spawn((
            crate::components::InGameEntity,
            EntityHoverCard,
            bevy::picking::Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-1000.0),
                top: Val::Px(-1000.0),
                min_width: Val::Px(CARD_MIN_WIDTH_PX),
                padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
                border: UiRect::all(Val::Px(1.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                display: Display::None,
                ..default()
            },
            BackgroundColor(theme::FRAME_BG),
            BorderColor::all(theme::FRAME_EDGE),
            ZIndex(i32::MAX - 1),
        ))
        .with_children(|p| {
            p.spawn((
                EntityHoverCardName,
                bevy::picking::Pickable::IGNORE,
                Text::new(""),
                style::text_font(13.0),
                TextColor(theme::TEXT),
            ));
            p.spawn((
                EntityHoverCardHp,
                bevy::picking::Pickable::IGNORE,
                Text::new(""),
                style::text_font(12.0),
                TextColor(theme::MUTED),
            ));
        });
}

/// The card of the grouped HUD: the name and the kind, an HP bar, and the facts of the entity.
fn spawn_grouped_card(commands: &mut Commands) {
    use bevy::picking::Pickable;
    commands
        .spawn((
            crate::components::InGameEntity,
            EntityHoverCard,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-1000.0),
                top: Val::Px(-1000.0),
                width: Val::Px(GROUPED_WIDTH_PX),
                padding: UiRect::axes(Val::Px(GROUPED_PAD_X_PX), Val::Px(GROUPED_PAD_Y_PX)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(GROUPED_RADIUS_PX)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(GROUPED_ROW_GAP_PX),
                display: Display::None,
                ..default()
            },
            BackgroundColor(palette::PANEL_BG.with_alpha(GROUPED_OPACITY)),
            BorderColor::all(palette::EDGE),
            ZIndex(i32::MAX - 1),
            GlobalZIndex(GROUPED_Z),
        ))
        .with_children(|card| {
            card.spawn((
                Pickable::IGNORE,
                Node {
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(GROUPED_NAME_GAP_PX),
                    ..default()
                },
            ))
            .with_children(|line| {
                line.spawn((
                    EntityHoverCardName,
                    Pickable::IGNORE,
                    Text::new(""),
                    Typeface::BodyStrong,
                    style::text_font(NAME_FONT_PX),
                    TextColor(palette::TEXT),
                ));
                line.spawn((
                    EntityHoverCardKind,
                    Pickable::IGNORE,
                    Text::new(""),
                    Typeface::Body,
                    style::text_font(DETAIL_FONT_PX),
                    TextColor(palette::HEADING),
                ));
            });
            card.spawn((
                EntityHoverCardBar,
                Pickable::IGNORE,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(BAR_HEIGHT_PX),
                    border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(palette::WELL),
            ))
            .with_children(|bar| {
                bar.spawn((
                    EntityHoverCardFill,
                    Pickable::IGNORE,
                    Node {
                        width: Val::Percent(0.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(HP_HIGH),
                ));
            });
            card.spawn((
                EntityHoverCardHp,
                Pickable::IGNORE,
                Text::new(""),
                Typeface::Body,
                style::text_font(DETAIL_FONT_PX),
                TextColor(palette::MUTED),
            ));
        });
}

fn hp_colour(pct: u8) -> Color {
    if pct <= LOW_HP_PCT {
        HP_LOW
    } else if pct <= MID_HP_PCT {
        HP_MID
    } else {
        HP_HIGH
    }
}

fn kind_word(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::Pc => "Player",
        EntityKind::Npc => "NPC",
        EntityKind::Mob => "Enemy",
        EntityKind::Pet => "Pet",
        EntityKind::Other => "Object",
    }
}

/// The name of the entity with this id. `You` is the character of the player.
fn name_of(snap: &SceneSnapshot, id: u32) -> Option<String> {
    if snap.self_char_id == Some(id) {
        return Some("You".to_string());
    }
    snap.party
        .iter()
        .find(|member| member.id == id)
        .and_then(|member| member.name.clone())
        .or_else(|| {
            snap.entities
                .iter()
                .find(|entity| entity.id == id)
                .and_then(|entity| entity.name.clone())
        })
}

/// The facts that the grouped card shows below the HP bar, one fact for each line. Each fact is
/// data that the client has for an entity in view. The server sends the level of an enemy and
/// the job of a player outside the party only as the answer to a check.
pub fn detail_lines(snap: &SceneSnapshot, ent: &SnapEntity) -> Vec<String> {
    let mut lines = Vec::new();
    let me = snap.self_pos.pos;
    let (dx, dy, dz) = (ent.pos.x - me.x, ent.pos.y - me.y, ent.pos.z - me.z);
    let distance = (dx * dx + dy * dy + dz * dz).sqrt();
    let hp = ent.hp_pct.map(|pct| format!("HP {pct}%"));
    lines.push(match hp {
        Some(hp) => format!("{hp}   {distance:.1}y"),
        None => format!("{distance:.1}y"),
    });
    if let Some(member) = snap.party.iter().find(|member| member.id == ent.id) {
        let main = crate::hud::status_panel::job_abbrev(member.main_job);
        let jobs = if member.sub_job != 0 {
            let sub = crate::hud::status_panel::job_abbrev(member.sub_job);
            format!("{main}{}/{sub}{}", member.main_job_lv, member.sub_job_lv)
        } else {
            format!("{main}{}", member.main_job_lv)
        };
        lines.push(format!("{jobs}   MP {}   TP {}", member.mp, member.tp));
    }
    let state = if ent.hp_pct == Some(0) {
        Some("Defeated")
    } else {
        match ent.animation {
            animation::ATTACK => Some("Engaged"),
            animation::HEALING => Some("Resting"),
            animation::SIT => Some("Sitting"),
            animation::CHOCOBO | animation::MOUNT => Some("Mounted"),
            _ => None,
        }
    };
    if let Some(state) = state {
        lines.push(state.to_string());
    }
    if ent.kind == EntityKind::Mob && ent.claim_id != 0 {
        let owner = name_of(snap, ent.claim_id).unwrap_or_else(|| "another player".to_string());
        lines.push(format!("Claimed by {owner}"));
    }
    if ent.bt_target_id != 0 && ent.bt_target_id != ent.id {
        if let Some(name) = name_of(snap, ent.bt_target_id) {
            lines.push(format!("Fighting {name}"));
        }
    }
    if ent.kind == EntityKind::Pc {
        let flags = ent.char_flags;
        let words: Vec<&str> = [
            (flags.gm_icon, "GM"),
            (flags.away, "Away"),
            (flags.lfg, "Seeking party"),
            (flags.bazaar, "Bazaar open"),
            (flags.linkdead, "Disconnected"),
            (flags.mentor, "Mentor"),
            (flags.new_character, "New player"),
        ]
        .into_iter()
        .filter_map(|(set, word)| set.then_some(word))
        .collect();
        if !words.is_empty() {
            lines.push(words.join(FLAG_SEPARATOR));
        }
    }
    lines
}

fn set_text(text: &mut Text, want: String) {
    if **text != want {
        **text = want;
    }
}

#[allow(clippy::type_complexity)]
pub fn update_entity_hover_card_system(
    hovered: Res<HoveredEntity>,
    target: Res<Target>,
    state: Res<SceneState>,
    pointer: Res<MousePointer>,
    ui_scale: Res<UiScale>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut card_q: Query<(&mut Node, &ComputedNode), With<EntityHoverCard>>,
    mut name_q: Query<
        &mut Text,
        (
            With<EntityHoverCardName>,
            Without<EntityHoverCardHp>,
            Without<EntityHoverCardKind>,
        ),
    >,
    mut hp_q: Query<
        &mut Text,
        (
            With<EntityHoverCardHp>,
            Without<EntityHoverCardName>,
            Without<EntityHoverCardKind>,
        ),
    >,
    mut kind_q: Query<
        &mut Text,
        (
            With<EntityHoverCardKind>,
            Without<EntityHoverCardName>,
            Without<EntityHoverCardHp>,
        ),
    >,
    mut bar_q: Query<
        &mut Node,
        (
            With<EntityHoverCardBar>,
            Without<EntityHoverCard>,
            Without<EntityHoverCardFill>,
        ),
    >,
    mut fill_q: Query<
        (&mut Node, &mut BackgroundColor),
        (
            With<EntityHoverCardFill>,
            Without<EntityHoverCard>,
            Without<EntityHoverCardBar>,
        ),
    >,
) {
    let Ok((mut card, computed)) = card_q.single_mut() else {
        return;
    };

    let id = match hover_card_id(hovered.id, target.id, state.snapshot.self_char_id) {
        Some(id) => id,
        None => {
            if card.display != Display::None {
                card.display = Display::None;
            }
            return;
        }
    };

    let Some(ent) = state.snapshot.entities.iter().find(|e| e.id == id) else {
        if card.display != Display::None {
            card.display = Display::None;
        }
        return;
    };

    if card.display == Display::None {
        card.display = Display::Flex;
    }
    if let Some(pos) = pointer.cursor_pos {
        let mut ui_pos = (pos + CARD_OFFSET_PX) / ui_scale.0;
        // A card that does not fit below and to the right of the pointer goes to the other side
        // of the pointer, so that the full card stays in the window.
        if let Ok(window) = windows.single() {
            let size = computed.size() * computed.inverse_scale_factor();
            let limit = window.size() / ui_scale.0 - size;
            let other_side = (pos - CARD_OFFSET_PX) / ui_scale.0 - size;
            if ui_pos.x > limit.x {
                ui_pos.x = other_side.x.max(0.0);
            }
            if ui_pos.y > limit.y {
                ui_pos.y = other_side.y.max(0.0);
            }
        }
        let want_left = Val::Px(ui_pos.x);
        let want_top = Val::Px(ui_pos.y);
        if card.left != want_left {
            card.left = want_left;
        }
        if card.top != want_top {
            card.top = want_top;
        }
    }

    // Only the card of the grouped HUD has the kind text.
    let Ok(mut kind) = kind_q.single_mut() else {
        if let Ok(mut text) = name_q.single_mut() {
            set_text(&mut text, format_name(ent.name.as_deref(), ent.kind));
        }
        if let Ok(mut text) = hp_q.single_mut() {
            let want = match ent.hp_pct {
                Some(p) => format!("HP {p}%"),
                None => String::new(),
            };
            set_text(&mut text, want);
        }
        return;
    };
    set_text(&mut kind, kind_word(ent.kind).to_string());
    if let Ok(mut text) = name_q.single_mut() {
        set_text(
            &mut text,
            ent.name.clone().unwrap_or_else(|| "?".to_string()),
        );
    }
    if let Ok(mut text) = hp_q.single_mut() {
        set_text(&mut text, detail_lines(&state.snapshot, ent).join("\n"));
    }
    if let Ok(mut bar) = bar_q.single_mut() {
        let display = if ent.hp_pct.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if bar.display != display {
            bar.display = display;
        }
    }
    if let (Some(pct), Ok((mut fill, mut colour))) = (ent.hp_pct, fill_q.single_mut()) {
        let width = Val::Percent(f32::from(pct.min(100)));
        if fill.width != width {
            fill.width = width;
        }
        let tint = hp_colour(pct);
        if colour.0 != tint {
            colour.0 = tint;
        }
    }
}

/// Hovering your own body still click-targets it, but retail draws no
/// mouse-over card for yourself; the current target's card is likewise
/// suppressed in favor of the target frame.
fn hover_card_id(hovered: Option<u32>, target: Option<u32>, self_id: Option<u32>) -> Option<u32> {
    let id = hovered?;
    if target == Some(id) || self_id == Some(id) {
        return None;
    }
    Some(id)
}

fn format_name(name: Option<&str>, kind: EntityKind) -> String {
    let n = name.unwrap_or("?");
    format!("{n}  [{}]", kind_tag(kind))
}

fn kind_tag(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::Pc => "pc",
        EntityKind::Npc => "npc",
        EntityKind::Mob => "mob",
        EntityKind::Pet => "pet",
        EntityKind::Other => "obj",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_card_cannot_intercept_its_own_world_hover() {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::picking::{
            backend::{HitData, PointerHits},
            hover::{generate_hovermap, HoverMap, PointerCaptureMap, PreviousHoverMap},
            pointer::{PointerId, PointerInput, PointerMap},
        };

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<PointerHits>()
            .add_message::<PointerInput>()
            .init_resource::<PointerMap>()
            .init_resource::<PointerCaptureMap>()
            .init_resource::<HoverMap>()
            .init_resource::<PreviousHoverMap>()
            .init_resource::<HoveredEntity>()
            .init_resource::<crate::picking::PickBridgePointer>()
            .init_resource::<Target>()
            .init_resource::<UiScale>()
            .insert_resource(MousePointer {
                cursor_pos: Some(Vec2::new(600.0, 300.0)),
                ..default()
            })
            .init_resource::<SceneState>()
            .add_systems(
                Update,
                (
                    generate_hovermap,
                    crate::picking::update_hovered_entity_system,
                    update_entity_hover_card_system,
                )
                    .chain(),
            );
        app.world_mut()
            .resource_mut::<SceneState>()
            .snapshot
            .entities
            .push(
                serde_json::from_value(serde_json::json!({
                    "id":42, "act_index":1, "kind":"npc", "name":"Guide",
                    "pos":{"x":0.0,"y":0.0,"z":0.0}, "heading":0, "hp_pct":100, "bt_target_id":0
                }))
                .unwrap(),
            );
        app.world_mut().spawn(PointerId::Mouse);
        let plate = app
            .world_mut()
            .spawn(crate::components::Nameplate {
                entity_id: 42,
                kind: EntityKind::Npc,
            })
            .id();
        app.world_mut()
            .run_system_once(spawn_entity_hover_card)
            .unwrap();
        let card = app
            .world_mut()
            .query_filtered::<Entity, With<EntityHoverCard>>()
            .single(app.world())
            .unwrap();
        let mut surfaces = vec![card];
        surfaces.extend(app.world().get::<Children>(card).unwrap().iter());
        for _ in 0..6 {
            if app.world().get::<Node>(card).unwrap().display != Display::None {
                for surface in &surfaces {
                    app.world_mut().write_message(PointerHits::new(
                        PointerId::Mouse,
                        vec![(*surface, HitData::new(Entity::PLACEHOLDER, 0.0, None, None))],
                        0.5,
                    ));
                }
            }
            app.world_mut().write_message(PointerHits::new(
                PointerId::Mouse,
                vec![(plate, HitData::new(Entity::PLACEHOLDER, 5.0, None, None))],
                0.0,
            ));
            app.update();
            assert_eq!(app.world().resource::<HoveredEntity>().id, Some(42));
            assert_eq!(
                app.world().get::<Node>(card).unwrap().display,
                Display::Flex
            );
        }
        for scale in [0.5, 1.0, 1.5] {
            app.world_mut().resource_mut::<UiScale>().0 = scale;
            app.world_mut()
                .run_system_once(update_entity_hover_card_system)
                .unwrap();
            let card = app.world().get::<Node>(card).unwrap();
            assert_eq!(card.left, Val::Px(618.0 / scale));
            assert_eq!(card.top, Val::Px(318.0 / scale));
        }
    }

    #[test]
    fn self_hover_shows_no_card() {
        assert_eq!(hover_card_id(Some(7), None, Some(7)), None);
        assert_eq!(hover_card_id(Some(42), None, Some(7)), Some(42));
        assert_eq!(hover_card_id(Some(42), Some(42), Some(7)), None);
        assert_eq!(hover_card_id(None, None, Some(7)), None);
    }

    #[test]
    fn name_format_uses_kind_tag() {
        assert_eq!(format_name(Some("Mandy"), EntityKind::Mob), "Mandy  [mob]");
        assert_eq!(format_name(None, EntityKind::Pc), "?  [pc]");
    }
}
