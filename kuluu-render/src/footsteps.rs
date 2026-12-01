//! Footstep sounds for the character of the player. Tier: client-only.
//!
//! The sound of a step is data: `ffxi_dat::footstep` gives the sound id from
//! the terrain under the character and from two bytes of the model. The time of
//! a step is not data that this client has. Here a step comes each time the
//! character has moved one stride on the ground. This is an inference, not the
//! rule of the retail client.

use bevy::prelude::*;

use crate::audio::SfxEvent;
use crate::combat_stance::WalkMode;
use crate::components::IsSelf;
use crate::dat_mzb::MzbCollisionGeometry;
use crate::zone_sfx::ZoneSfx;
use ffxi_dat::footstep::footstep_dat_id;

/// The distance between two steps of a run, in yalms.
const RUN_STRIDE_YALMS: f32 = 1.5;
/// The distance between two steps of a walk, in yalms.
const WALK_STRIDE_YALMS: f32 = 0.8;
/// A move that is shorter than this in one frame is no move.
const MIN_FRAME_MOVE_YALMS: f32 = 0.001;
/// The stride starts again when the character has not moved for this time.
const STILL_RESET_SECS: f32 = 0.25;
/// A move that is longer than this in one frame is a warp, not a step.
const MAX_FRAME_MOVE_YALMS: f32 = 3.0;
/// The material and the size of each step. The tables also take the two footstep bytes of the
/// equipped feet, which the render actor does not keep. 1 is the first material in each shipped
/// table, and 1 is the middle size.
const MATERIAL: u8 = 1;
const SIZE: u8 = 1;

#[derive(Default)]
pub struct Stride {
    last: Option<Vec3>,
    travelled: f32,
    still_secs: f32,
}

pub fn self_footstep_system(
    time: Res<Time>,
    walk: Res<WalkMode>,
    zone: Res<ZoneSfx>,
    collision: Res<MzbCollisionGeometry>,
    q_self: Query<&Transform, With<IsSelf>>,
    mut stride: Local<Stride>,
    mut sounds: MessageWriter<SfxEvent>,
) {
    let Ok(transform) = q_self.single() else {
        stride.last = None;
        return;
    };
    let at = transform.translation;
    let moved = stride.last.map_or(0.0, |last| last.xz().distance(at.xz()));
    stride.last = Some(at);
    if moved > MAX_FRAME_MOVE_YALMS {
        stride.travelled = 0.0;
        return;
    }
    if moved < MIN_FRAME_MOVE_YALMS {
        stride.still_secs += time.delta_secs();
        if stride.still_secs > STILL_RESET_SECS {
            stride.travelled = 0.0;
        }
        return;
    }
    stride.still_secs = 0.0;
    stride.travelled += moved;
    let length = if walk.walking {
        WALK_STRIDE_YALMS
    } else {
        RUN_STRIDE_YALMS
    };
    if stride.travelled < length {
        return;
    }
    stride.travelled -= length;
    if zone.footsteps.is_empty() {
        return;
    }
    let Some(terrain) = collision.terrain_nibble_nearest(at.xz(), at.y) else {
        return;
    };
    let sound = footstep_dat_id(terrain, MATERIAL, SIZE)
        .and_then(|id| zone.footsteps.sound_id(&id, !walk.walking));
    if let Some(se_id) = sound {
        sounds.write(SfxEvent::at(se_id, at));
    }
}
