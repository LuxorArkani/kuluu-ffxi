//! Footstep sounds for the character of the player and for each character near it. Tier: client-only.
//!
//! The sound of a step is data: `ffxi_dat::footstep` gives the sound id from
//! the terrain under the character and from two bytes of the model.
//!
//! A step sounds on the frame a foot lands
//! (research/xi-tools/docs/sounds/footsteps.md, "Gating in `emitFootSteps`").
//! That document does not give the test for a landing, so the test here is an
//! inference: a foot lands when it comes down to the low part of its own swing
//! after it was in the high part.

use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use kuluu_snapshot::EntityKind;

use crate::audio::SfxEvent;
use crate::combat_stance::WalkMode;
use crate::components::{IsSelf, WorldEntity};
use crate::dat_mzb::MzbCollisionGeometry;
use crate::ffxi_actor_render::FfxiRenderActor;
use crate::zone_sfx::ZoneSfx;
use ffxi_dat::footstep::{footstep_dat_id, FOOTSTEP_NONE};
use ffxi_dat::skel::standard_position::{LEFT_FOOT, RIGHT_FOOT};

/// The distance between two steps of a run, in yalms. Only for a model with no foot references.
const RUN_STRIDE_YALMS: f32 = 1.5;
/// The distance between two steps of a walk, in yalms. Only for a model with no foot references.
const WALK_STRIDE_YALMS: f32 = 0.8;
/// A move that is shorter than this in one frame is no move.
const MIN_FRAME_MOVE_YALMS: f32 = 0.001;
/// The stride starts again when the character has not moved for this time.
const STILL_RESET_SECS: f32 = 0.25;
/// A move that is longer than this in one frame is a warp, not a step.
const MAX_FRAME_MOVE_YALMS: f32 = 3.0;
/// The material and the size for a player whose equipment gives no footstep bytes. 1 is the first
/// material in each shipped table, and 1 is the middle size.
const FALLBACK_MATERIAL: u8 = 1;
const FALLBACK_SIZE: u8 = 1;
/// A character that is farther than this from the character of the player makes no step sound.
const HEARING_RANGE_YALMS: f32 = 25.0;
/// A character other than the character of the player runs above this speed. The walk of a
/// player is 1.67 yalms each second and the run is 5.
const RUN_SPEED_MIN_YALMS_PER_SEC: f32 = 3.0;
/// A foot is in the high part of its swing above this fraction of the swing.
const LIFT_FRACTION: f32 = 0.5;
/// A foot lands when it comes down to this fraction of the swing.
const LAND_FRACTION: f32 = 0.2;
/// A swing that is smaller than this is not a step: the idle pose moves the feet a little.
const MIN_SWING: f32 = 0.03;
/// In one second the remembered top and bottom of the swing come this fraction of the way to the
/// foot, so that a new gait gives a new swing.
const SWING_DECAY_PER_SEC: f32 = 0.6;
const FEET: [usize; 2] = [RIGHT_FOOT, LEFT_FOOT];

/// The swing of one foot: its lowest and highest height, and where the foot is in it.
#[derive(Default, Clone, Copy)]
struct FootSwing {
    range: Option<(f32, f32)>,
    lifted: bool,
}

impl FootSwing {
    /// Takes the height of the foot on this frame. Gives `true` on the frame the foot lands.
    fn landed(&mut self, height: f32, dt: f32) -> bool {
        let (mut low, mut high) = self.range.unwrap_or((height, height));
        let pull = (SWING_DECAY_PER_SEC * dt).clamp(0.0, 1.0);
        low = (low + (height - low) * pull).min(height);
        high = (high + (height - high) * pull).max(height);
        self.range = Some((low, high));
        let swing = high - low;
        if swing < MIN_SWING {
            return false;
        }
        let at = (height - low) / swing;
        if at > LIFT_FRACTION {
            self.lifted = true;
            return false;
        }
        if self.lifted && at <= LAND_FRACTION {
            self.lifted = false;
            return true;
        }
        false
    }
}

#[derive(Default)]
pub struct Stride {
    last: Option<Vec3>,
    travelled: f32,
    still_secs: f32,
    feet: [FootSwing; 2],
}

/// The footstep bytes that pick the sound of this character. A model with no value is silent,
/// but a player with no value has the fallback bytes: a player always makes a step sound.
fn sound_bytes(bytes: Option<(u8, u8)>, player: bool) -> Option<(u8, u8)> {
    let (material, size) = bytes.unwrap_or((FOOTSTEP_NONE, FOOTSTEP_NONE));
    let or_fallback = |byte: u8, fallback: u8| match (byte == FOOTSTEP_NONE, player) {
        (false, _) => Some(byte),
        (true, true) => Some(fallback),
        (true, false) => None,
    };
    Some((
        or_fallback(material, FALLBACK_MATERIAL)?,
        or_fallback(size, FALLBACK_SIZE)?,
    ))
}

/// The footsteps of the character of the player and of each character near it.
#[allow(clippy::type_complexity)]
pub fn footstep_system(
    time: Res<Time>,
    walk: Res<WalkMode>,
    zone: Res<ZoneSfx>,
    collision: Res<MzbCollisionGeometry>,
    q_actors: Query<
        (Entity, &Transform, Option<&WorldEntity>, Has<IsSelf>),
        Or<(With<WorldEntity>, With<IsSelf>)>,
    >,
    q_children: Query<&Children>,
    q_render: Query<&FfxiRenderActor>,
    mut strides: Local<HashMap<Entity, Stride>>,
    mut sounds: MessageWriter<SfxEvent>,
) {
    let Some(listener) = q_actors
        .iter()
        .find(|(_, _, _, own)| *own)
        .map(|(_, transform, _, _)| transform.translation)
    else {
        strides.clear();
        return;
    };
    let dt = time.delta_secs();
    let mut seen: HashSet<Entity> = HashSet::with_capacity(strides.len());
    for (entity, transform, world, own) in &q_actors {
        let at = transform.translation;
        if !own && at.distance(listener) > HEARING_RANGE_YALMS {
            continue;
        }
        seen.insert(entity);
        let stride = strides.entry(entity).or_default();
        let moved = stride.last.map_or(0.0, |last| last.xz().distance(at.xz()));
        stride.last = Some(at);
        if moved > MAX_FRAME_MOVE_YALMS {
            stride.travelled = 0.0;
            continue;
        }
        if moved < MIN_FRAME_MOVE_YALMS {
            stride.still_secs += dt;
            if stride.still_secs > STILL_RESET_SECS {
                stride.travelled = 0.0;
                stride.feet = Default::default();
            }
            continue;
        }
        stride.still_secs = 0.0;
        // The walk mode is the gait of the character of the player. Each other character runs
        // when it moves faster than a walk.
        let running = if own {
            !walk.walking
        } else {
            dt > 0.0 && moved / dt > RUN_SPEED_MIN_YALMS_PER_SEC
        };

        let actor = q_children
            .iter_descendants(entity)
            .find_map(|child| q_render.get(child).ok());
        // The pose space has its Y axis down: the neck of a standing model is at a negative Y.
        // The height of a foot is the negative of its Y.
        let heights = actor.and_then(|actor| {
            Some([
                -actor.standard_point(FEET[0])?.y,
                -actor.standard_point(FEET[1])?.y,
            ])
        });
        let steps = match heights {
            Some(heights) => {
                let mut landed = 0;
                for (foot, height) in stride.feet.iter_mut().zip(heights) {
                    if foot.landed(height, dt) {
                        landed += 1;
                    }
                }
                landed
            }
            None => {
                stride.travelled += moved;
                let length = if running {
                    RUN_STRIDE_YALMS
                } else {
                    WALK_STRIDE_YALMS
                };
                if stride.travelled < length {
                    0
                } else {
                    stride.travelled -= length;
                    1
                }
            }
        };
        if steps == 0 || zone.footsteps.is_empty() {
            continue;
        }
        let player = own || world.is_some_and(|world| world.kind == EntityKind::Pc);
        let Some((material, size)) =
            sound_bytes(actor.map(FfxiRenderActor::footstep_bytes), player)
        else {
            continue;
        };
        let Some(terrain) = collision.terrain_nibble_nearest(at.xz(), at.y) else {
            continue;
        };
        let sound = footstep_dat_id(terrain, material, size)
            .and_then(|id| zone.footsteps.sound_id(&id, running));
        if let Some(se_id) = sound {
            for _ in 0..steps {
                sounds.write(SfxEvent::at(se_id, at));
            }
        }
    }
    strides.retain(|entity, _| seen.contains(entity));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A foot that goes up and comes down lands one time, and a foot that stays down does not.
    #[test]
    fn a_foot_lands_once_for_each_swing() {
        const FRAME_SECS: f32 = 1.0 / 60.0;
        let mut foot = FootSwing::default();
        let mut landings = 0;
        for cycle in 0..3 {
            for step in 0..40 {
                let phase = step as f32 / 40.0 * std::f32::consts::TAU;
                let height = 0.15 * (1.0 - phase.cos()) / 2.0;
                if foot.landed(height, FRAME_SECS) {
                    landings += 1;
                }
            }
            assert_eq!(landings, cycle + 1);
        }
        let mut still = FootSwing::default();
        assert!((0..120).all(|_| !still.landed(0.01, FRAME_SECS)));
    }
}
