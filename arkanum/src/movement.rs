//! The movement of the character of the player. Tier: client-only.
//!
//! The rules are in `INTERACTION-RULES.md`: W, A, S and D move, both mouse
//! buttons run forward, and the character stops when the key comes up. The
//! direction is from the camera. The collision step, the speed and the server
//! command are the ones of the engine. While the character attacks and stands,
//! it turns to its enemy, because the server refuses an attack on an enemy that
//! the character does not face.

use bevy::prelude::*;
use kuluu::view_native::input::{camera_relative_motion_heading, CommandTx, LocalPlayerPrediction};
use kuluu::view_native::walker::obstacles::ObstacleSet;
use kuluu::view_native::walker::{self, Walker};
use kuluu_render::camera::{heading_for_yaw, ChaseCamera};
use kuluu_render::combat_stance::SelfMoveIntent;
use kuluu_render::dat_mzb::MzbCollisionGeometry;
use kuluu_render::scene::ZoneFloorGate;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::state::{move_speed_yps, AgentCommand};
use kuluu_snapshot::{ReactorGoal, SceneSnapshot};

/// The prediction takes the place of the server when the two are farther apart than this.
const RESYNC_YALMS: f32 = 5.0;
/// A change of height smaller than this is not sent while the character stands.
const STANDING_Z_EPSILON: f32 = 0.01;
const HEADING_STEPS: f32 = 256.0;
/// The character does not turn for a difference smaller than this, in steps of the heading.
const FACE_TOLERANCE_STEPS: u8 = 3;
/// The character does not turn to an enemy that is nearer than this: the direction is not stable.
const FACE_MIN_YALMS: f32 = 0.2;

/// The state of the mover that lives from one tick to the next.
#[derive(Default)]
pub struct Mover {
    walker: Walker,
    /// The character, the zone and the load of the zone that the state belongs to.
    identity: Option<(Option<u32>, Option<u16>, Option<u32>, u64)>,
    /// The last heading that the mover sent. The snapshot can have an older heading.
    faced: Option<u8>,
}

/// The unit vector of a heading on the wire X and Y axes.
pub(crate) fn heading_to_forward(heading: u8) -> (f32, f32) {
    let angle = f32::from(heading) * std::f32::consts::TAU / HEADING_STEPS;
    (angle.cos(), -angle.sin())
}

/// The heading from one point to a different point on the wire X and Y axes.
fn heading_toward(from: (f32, f32), to: (f32, f32)) -> u8 {
    let angle = (-(to.1 - from.1)).atan2(to.0 - from.0);
    let steps = (angle / std::f32::consts::TAU * HEADING_STEPS).round();
    steps.rem_euclid(HEADING_STEPS) as u8
}

/// The smallest number of steps between two headings.
fn heading_gap(a: u8, b: u8) -> u8 {
    let gap = a.wrapping_sub(b);
    gap.min(gap.wrapping_neg())
}

/// The heading to the enemy that the character attacks.
fn heading_to_enemy(snap: &SceneSnapshot, from: Vec3) -> Option<u8> {
    let target_id = match snap.current_goal {
        Some(ReactorGoal::Engaged { target_id, .. })
        | Some(ReactorGoal::Engaging { target_id, .. }) => target_id,
        _ => return None,
    };
    let enemy = snap.entities.iter().find(|e| e.id == target_id)?;
    let (dx, dy) = (enemy.pos.x - from.x, enemy.pos.y - from.y);
    (dx * dx + dy * dy > FACE_MIN_YALMS * FACE_MIN_YALMS)
        .then(|| heading_toward((from.x, from.y), (enemy.pos.x, enemy.pos.y)))
}

/// The forward and the sideways input, each -1, 0 or 1.
fn move_axes(keys: &ButtonInput<KeyCode>, pointer: &MousePointer) -> (f32, f32) {
    let axis = |positive: bool, negative: bool| match (positive, negative) {
        (true, false) => 1.0,
        (false, true) => -1.0,
        _ => 0.0,
    };
    let mouse_run = pointer.left && pointer.right;
    (
        axis(
            keys.pressed(KeyCode::KeyW) || mouse_run,
            keys.pressed(KeyCode::KeyS),
        ),
        axis(keys.pressed(KeyCode::KeyD), keys.pressed(KeyCode::KeyA)),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn move_self_system(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    pointer: Res<MousePointer>,
    focus: Res<crate::ui::TextFocus>,
    state: Res<SceneState>,
    chase: Option<Res<ChaseCamera>>,
    collision: Res<MzbCollisionGeometry>,
    obstacles: Res<ObstacleSet>,
    floor_gate: ZoneFloorGate,
    cmd_tx: Option<Res<CommandTx>>,
    mut prediction: ResMut<LocalPlayerPrediction>,
    mut intent: ResMut<SelfMoveIntent>,
    ask: Res<crate::control::ControlAsk>,
    mut mover: Local<Mover>,
) {
    *intent = SelfMoveIntent::default();
    let (Some(chase), Some(cmd_tx)) = (chase, cmd_tx) else {
        return;
    };
    let snap = &state.snapshot;
    let zone_file = kuluu_render::snapshot::effective_zone_file_id(snap);
    let identity = (
        snap.self_char_id,
        snap.zone_id,
        zone_file,
        snap.zone_generation,
    );
    if mover.identity != Some(identity) {
        *mover = Mover {
            identity: Some(identity),
            ..default()
        };
        *prediction = LocalPlayerPrediction::default();
    }
    if !floor_gate.ready() {
        *prediction = LocalPlayerPrediction::default();
        mover.walker = Walker::default();
        return;
    }
    let self_present = snap
        .self_char_id
        .is_some_and(|id| snap.entities.iter().any(|e| e.id == id));
    if !self_present {
        prediction.initialized = false;
        return;
    }

    let self_pos = snap.self_pos;
    let server = Vec3::new(self_pos.pos.x, self_pos.pos.y, self_pos.pos.z);
    if !prediction.initialized || (server - prediction.pos).length() > RESYNC_YALMS {
        prediction.pos = server;
        prediction.initialized = true;
        mover.walker = Walker::default();
    }
    let from = prediction.pos;

    // The walker has the height only when the collision of this zone is loaded.
    let geometry_ready = zone_file.is_some_and(|file| collision.source_file_id() == Some(file));
    let speed = move_speed_yps(self_pos.speed, snap.self_mount.is_some());
    let dt = time.delta_secs();

    // The keys go to the text box while the player types. The mouse run does not stop.
    // The character does not move while the server changes the control: the server gives the
    // next position of the client to the new character.
    let (forward, sideways) = if ask.pending() {
        (0.0, 0.0)
    } else if !focus.world_has_keys() {
        move_axes(&ButtonInput::default(), &pointer)
    } else {
        move_axes(&keys, &pointer)
    };
    let moving = forward != 0.0 || sideways != 0.0;
    // The last heading that the character has: the one that the mover sent, or that of the server.
    let current = mover.faced.unwrap_or(self_pos.heading);
    let to_enemy = heading_to_enemy(snap, from)
        .filter(|wanted| heading_gap(*wanted, current) > FACE_TOLERANCE_STEPS);
    let heading = if moving {
        camera_relative_motion_heading(heading_for_yaw(chase.yaw), forward, sideways)
    } else {
        to_enemy.unwrap_or(current)
    };
    let turned = !moving && to_enemy.is_some();
    if moving || turned {
        mover.faced = Some(heading);
    }
    let (dx, dy) = if moving {
        let (x, y) = heading_to_forward(heading);
        (x * speed * dt, y * speed * dt)
    } else {
        (0.0, 0.0)
    };
    let step = walker::step(
        &collision,
        &obstacles,
        &mut mover.walker,
        from.x,
        from.y,
        from.z,
        dx,
        dy,
        speed,
        dt,
        false,
        geometry_ready,
    );
    let to = Vec3::new(from.x + step.dx, from.y + step.dy, step.feet_z);
    prediction.pos = to;

    if moving {
        *intent = SelfMoveIntent {
            moving: true,
            forward: 1.0,
            ..default()
        };
    }
    if moving || turned || (to.z - from.z).abs() > STANDING_Z_EPSILON {
        let _ = cmd_tx.0.try_send(AgentCommand::Move {
            x: to.x,
            y: to.y,
            z: to.z,
            heading,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heading_to_a_point_is_the_heading_that_goes_forward_to_it() {
        for (to, wanted) in [((10.0, 0.0), 0), ((0.0, -10.0), 64), ((-10.0, 0.0), 128)] {
            let heading = heading_toward((0.0, 0.0), to);
            assert_eq!(heading, wanted, "{to:?}");
            let (x, y) = heading_to_forward(heading);
            assert!((x * 10.0 - to.0).abs() < 0.01 && (y * 10.0 - to.1).abs() < 0.01);
        }
        assert_eq!(heading_gap(2, 254), 4);
        assert_eq!(heading_gap(254, 2), 4);
        assert_eq!(heading_gap(100, 90), 10);
    }

    #[test]
    fn both_mouse_buttons_run_forward_and_opposite_keys_cancel() {
        let mut keys = ButtonInput::<KeyCode>::default();
        let mut pointer = MousePointer::default();
        assert_eq!(move_axes(&keys, &pointer), (0.0, 0.0));
        pointer.left = true;
        pointer.right = true;
        assert_eq!(move_axes(&keys, &pointer), (1.0, 0.0));
        keys.press(KeyCode::KeyS);
        assert_eq!(move_axes(&keys, &pointer), (0.0, 0.0));
        keys.press(KeyCode::KeyD);
        assert_eq!(move_axes(&keys, &pointer), (0.0, 1.0));
    }
}
