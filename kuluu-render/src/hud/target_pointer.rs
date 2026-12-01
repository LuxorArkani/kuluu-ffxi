//! The target pointer of the grouped HUD: a small mark that points down at the
//! target, above its name. Tier: client-only.
//!
//! The pointer is a part of the interface, not of the world, so a wall or a
//! door does not hide it.

use bevy::prelude::*;

use crate::camera::{nameplate_anchor, OperatorCamera};
use crate::components::WorldEntity;
use crate::entity_table::EntityTable;
use crate::graphics_settings::GraphicsSettings;
use crate::hud::menu::root_grouped;
use crate::scene::{NameplateLocator, Target};
use crate::target_ring::{arrow_bob_offset, engaged_on, target_ring_color};

const BOX_WIDTH_PX: f32 = 22.0;
const BOX_HEIGHT_PX: f32 = 24.0;
const WING_LENGTH_PX: f32 = 12.0;
const WING_THICKNESS_PX: f32 = 5.0;
const WING_TOP_PX: f32 = 3.0;
const WING_ANGLE_RAD: f32 = 0.70;
const GEM_SIZE_PX: f32 = 10.0;
const GEM_BOTTOM_PX: f32 = 2.0;
const EDGE_PX: f32 = 1.0;
const EDGE: Color = Color::srgb(0.05, 0.04, 0.03);
/// The tip of the pointer is this far over the name anchor, in yalms.
const TIP_ABOVE_ANCHOR: f32 = 0.30;
/// An entity with no name anchor, such as a door, has the pointer this far over its origin.
const RISE_WITHOUT_ANCHOR: f32 = 1.6;
/// One yalm of the bob of the world arrow is this many pixels for the pointer.
const BOB_PX_PER_YALM: f32 = 40.0;
const QUARTER_TURN_RAD: f32 = std::f32::consts::FRAC_PI_4;

#[derive(Component)]
pub struct TargetPointer;

/// A part of the pointer that takes the colour of the pointer.
#[derive(Component)]
pub struct TargetPointerPart;

fn part(node: Node, rotation: f32) -> impl Bundle {
    (
        TargetPointerPart,
        node,
        BackgroundColor(target_ring_color(false)),
        BorderColor::all(EDGE),
        UiTransform::from_rotation(Rot2::radians(rotation)),
        Pickable::IGNORE,
    )
}

pub fn spawn_target_pointer(mut commands: Commands) {
    if !root_grouped() {
        return;
    }
    commands
        .spawn((
            crate::components::InGameEntity,
            TargetPointer,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(BOX_WIDTH_PX),
                height: Val::Px(BOX_HEIGHT_PX),
                display: Display::None,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|pointer| {
            let middle = BOX_WIDTH_PX / 2.0;
            // The two wings make a V over the gem.
            // The two dark wings come first and the two fills come after them, so that the edge
            // of one wing does not make a line across the fill of the other wing.
            let wings = [(-1.0, WING_ANGLE_RAD), (1.0, -WING_ANGLE_RAD)];
            let reach = WING_LENGTH_PX / 2.0 * WING_ANGLE_RAD.cos();
            let wing = |side: f32, inset: f32| Node {
                position_type: PositionType::Absolute,
                left: Val::Px(middle + side * reach - WING_LENGTH_PX / 2.0 + inset),
                top: Val::Px(WING_TOP_PX + inset),
                width: Val::Px(WING_LENGTH_PX - 2.0 * inset),
                height: Val::Px(WING_THICKNESS_PX - 2.0 * inset),
                ..default()
            };
            for (side, angle) in wings {
                pointer.spawn((
                    wing(side, 0.0),
                    BackgroundColor(EDGE),
                    UiTransform::from_rotation(Rot2::radians(angle)),
                    Pickable::IGNORE,
                ));
            }
            for (side, angle) in wings {
                pointer.spawn(part(wing(side, EDGE_PX), angle));
            }
            pointer.spawn(part(
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(middle - GEM_SIZE_PX / 2.0),
                    bottom: Val::Px(GEM_BOTTOM_PX),
                    width: Val::Px(GEM_SIZE_PX),
                    height: Val::Px(GEM_SIZE_PX),
                    border: UiRect::all(Val::Px(EDGE_PX)),
                    ..default()
                },
                QUARTER_TURN_RAD,
            ));
        });
}

/// Puts the pointer over the target, and gives it the colour of the target ring.
pub fn update_target_pointer(
    target: Res<Target>,
    table: Res<EntityTable>,
    time: Res<Time>,
    settings: Res<GraphicsSettings>,
    ui_scale: Res<UiScale>,
    cam_q: Query<(&Camera, &Transform), With<OperatorCamera>>,
    world_q: Query<(
        &Transform,
        &WorldEntity,
        Option<&NameplateLocator>,
        Has<crate::components::MountedRider>,
    )>,
    mut pointer_q: Query<&mut Node, With<TargetPointer>>,
    mut parts: Query<&mut BackgroundColor, With<TargetPointerPart>>,
) {
    let Ok(mut node) = pointer_q.single_mut() else {
        return;
    };
    let tip = target.id.and_then(|id| {
        let (camera, cam_t) = cam_q.single().ok()?;
        let (transform, _, locator, mounted) = world_q.iter().find(|(_, w, _, _)| w.id == id)?;
        let world = match nameplate_anchor(transform, locator, mounted) {
            Some(anchor) => anchor + Vec3::Y * TIP_ABOVE_ANCHOR,
            None => transform.translation + Vec3::Y * RISE_WITHOUT_ANCHOR,
        };
        let screen = camera
            .world_to_viewport(&GlobalTransform::from(*cam_t), world)
            .ok()?;
        // The camera gives a place in the pixels of its render target. A node has its place in
        // interface pixels, which the interface scale makes larger or smaller.
        Some((
            id,
            screen / settings.render_scale() / ui_scale.0.max(f32::EPSILON),
        ))
    });
    let Some((id, tip)) = tip else {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    };
    if node.display != Display::Flex {
        node.display = Display::Flex;
    }
    let bob = arrow_bob_offset(time.elapsed_secs()) * BOB_PX_PER_YALM;
    let left = Val::Px(tip.x - BOX_WIDTH_PX / 2.0);
    let top = Val::Px(tip.y - BOX_HEIGHT_PX - bob);
    if node.left != left || node.top != top {
        node.left = left;
        node.top = top;
    }
    let fill = target_ring_color(engaged_on(&table, id));
    for mut colour in &mut parts {
        if colour.0 != fill {
            colour.0 = fill;
        }
    }
}
