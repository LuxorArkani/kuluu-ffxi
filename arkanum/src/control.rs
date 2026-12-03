//! Enhanced (Arkanum companions): the change of control between the characters of the player.
//!
//! Tier: enhanced. A key takes control of the character of a row of the party frame. The
//! camera goes to that character at once, and the server makes the change a moment later.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::camera::AnchorShift;
use kuluu_render::components::{IsSelf, WorldEntity};
use kuluu_render::SceneState;
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::SceneSnapshot;

use crate::frames::shown_members;
use crate::party::name_of;
use crate::ui::TextFocus;

/// The key of each row of the party frame.
const CONTROL_KEYS: [KeyCode; 6] = [
    KeyCode::F1,
    KeyCode::F2,
    KeyCode::F3,
    KeyCode::F4,
    KeyCode::F5,
    KeyCode::F6,
];

/// The program waits this long for the server to change the control.
const ASK_TIMEOUT_SECS: f64 = 2.0;

/// The part of the distance to the character that the camera goes each second, as a rate.
const GLIDE_RATE: f32 = 18.0;

/// The camera is at the character when it is nearer than this.
const GLIDE_DONE_YALMS: f32 = 0.02;

/// The character that the player asked for the control of, until the server answers.
#[derive(Resource, Default)]
pub struct ControlAsk {
    wanted: Option<(u32, f64)>,
}

impl ControlAsk {
    pub fn pending(&self) -> bool {
        self.wanted.is_some()
    }

    /// Ask the server for the control of a member of the party.
    pub fn take_control(
        &mut self,
        snap: &SceneSnapshot,
        member: u32,
        now: f64,
        cmd_tx: &CommandTx,
    ) {
        if self.pending() || Some(member) == snap.self_char_id {
            return;
        }
        let Some(name) = name_of(snap, member) else {
            return;
        };
        let command = AgentCommand::SwapControl {
            char_id: member,
            name,
        };
        if cmd_tx.0.try_send(command).is_ok() {
            self.wanted = Some((member, now));
        }
    }
}

/// The row of the party frame for each key that the player pressed.
fn pressed_row(keys: &ButtonInput<KeyCode>) -> Option<usize> {
    CONTROL_KEYS.iter().position(|key| keys.just_pressed(*key))
}

pub fn control_keys_system(
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<TextFocus>,
    scene: Res<SceneState>,
    time: Res<Time<Real>>,
    cmd_tx: Option<Res<CommandTx>>,
    mut ask: ResMut<ControlAsk>,
) {
    let snap = &scene.snapshot;
    let now = time.elapsed_secs_f64();
    if let Some((id, since)) = ask.wanted {
        if snap.self_char_id == Some(id) || now - since > ASK_TIMEOUT_SECS {
            ask.wanted = None;
        }
    }
    let Some(cmd_tx) = cmd_tx else {
        return;
    };
    if !focus.world_has_keys() || ask.pending() {
        return;
    }
    let Some(row) = pressed_row(&keys) else {
        return;
    };
    let shown = shown_members(snap);
    if let Some(member) = shown.get(row) {
        ask.take_control(snap, member.id, now, &cmd_tx);
    }
}

/// The point that the camera looks at while it goes from one character to the next.
#[derive(Default)]
pub struct Glide {
    own: Option<u32>,
    focus: Option<Vec3>,
    last_own_place: Vec3,
}

/// The next point of the camera on its way to `target`.
fn glide_step(focus: Vec3, target: Vec3, seconds: f32) -> Vec3 {
    focus.lerp(target, 1.0 - (-GLIDE_RATE * seconds).exp())
}

pub fn control_glide_system(
    time: Res<Time>,
    scene: Res<SceneState>,
    ask: Res<ControlAsk>,
    own: Query<&Transform, With<IsSelf>>,
    others: Query<(&WorldEntity, &Transform), Without<IsSelf>>,
    mut shift: ResMut<AnchorShift>,
    mut glide: Local<Glide>,
) {
    // For one frame of the change, no character or two characters can have the mark.
    let Ok(own_place) = own.single().map(|t| t.translation) else {
        return;
    };
    let own_id = scene.snapshot.self_char_id;
    if glide.own != own_id {
        if glide.own.is_some() && glide.focus.is_none() {
            glide.focus = Some(glide.last_own_place);
        }
        glide.own = own_id;
    }
    let wanted_place = ask.wanted.and_then(|(id, _)| {
        others
            .iter()
            .find(|(entity, _)| entity.id == id)
            .map(|(_, t)| t.translation)
    });
    if wanted_place.is_some() && glide.focus.is_none() {
        glide.focus = Some(own_place);
    }
    glide.last_own_place = own_place;
    let Some(focus) = glide.focus else {
        if shift.0 != Vec3::ZERO {
            shift.0 = Vec3::ZERO;
        }
        return;
    };
    let next = glide_step(focus, wanted_place.unwrap_or(own_place), time.delta_secs());
    if wanted_place.is_none() && next.distance(own_place) < GLIDE_DONE_YALMS {
        glide.focus = None;
        shift.0 = Vec3::ZERO;
    } else {
        glide.focus = Some(next);
        shift.0 = next - own_place;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_key_is_one_row_of_the_party_frame() {
        let mut keys = ButtonInput::<KeyCode>::default();
        assert_eq!(pressed_row(&keys), None);
        keys.press(KeyCode::F3);
        assert_eq!(pressed_row(&keys), Some(2));
    }

    #[test]
    fn the_camera_goes_most_of_the_way_in_a_fifth_of_a_second() {
        let start = Vec3::ZERO;
        let target = Vec3::new(10.0, 0.0, 0.0);
        let mut focus = start;
        for _ in 0..12 {
            focus = glide_step(focus, target, 1.0 / 60.0);
        }
        assert!(focus.x > 9.5 && focus.x < 10.0, "{focus:?}");
    }
}
