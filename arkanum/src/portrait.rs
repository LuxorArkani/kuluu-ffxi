//! The portrait of the speaker in a conversation. Tier: client-only.
//!
//! A second camera looks at the head of the speaker and draws to a picture.
//! The conversation box shows the picture, so the portrait is the model of the
//! speaker itself, with its gear and its animation. The main camera turns to
//! the speaker when a conversation starts.

use bevy::asset::RenderAssetUsages;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use kuluu_render::camera::{nameplate_anchor, ChaseCamera};
use kuluu_render::components::{MountedRider, WorldEntity};
use kuluu_render::scene::{BakedActor, NameplateLocator};
use kuluu_render::{MousePointer, SceneState};
use kuluu_snapshot::{DialogState, SceneSnapshot};

const PICTURE_PX: u32 = 256;
/// The portrait camera draws before the main camera.
const CAMERA_ORDER: isize = -2;
const FOV_RAD: f32 = 0.40;
const NEAR: f32 = 0.05;
const FAR: f32 = 300.0;
/// A model with no measured height has this height.
const FALLBACK_HEIGHT: f32 = 1.8;
/// The name anchor is about this far over the top of a model of scale 1.
const NAME_GAP: f32 = 0.35;
/// The middle of the head is this far under the name anchor of a model of scale 1, in yalms.
const HEAD_DROP: f32 = 0.55;
/// The picture shows this far over and under the middle of the head, for a model of scale 1.
const FRAME_HALF: f32 = 0.40;
/// The portrait camera is this far to the side of the line from the speaker to the character.
const SIDE_ANGLE_RAD: f32 = 0.45;
/// The portrait camera looks down at the head from a little over it.
const CAMERA_RISE: f32 = 0.10;
const BACKDROP: Color = Color::srgb(0.07, 0.08, 0.10);
/// The main camera stops this far to the side of the speaker, so that the character does not
/// hide the speaker.
const SHOULDER_ANGLE_RAD: f32 = 0.35;
/// The main camera goes this part of the way to the speaker in one second.
const TURN_RATE: f32 = 5.0;
const TURN_DONE_RAD: f32 = 0.01;

#[derive(Component)]
pub struct PortraitCamera;

/// The picture of the portrait, and whether a speaker is in it now.
#[derive(Resource, Debug, Clone)]
pub struct Portrait {
    pub visible: bool,
}

/// Makes the picture and the camera that draws to it.
pub fn spawn_portrait_camera(commands: &mut Commands, images: &mut Assets<Image>) -> Handle<Image> {
    let mut image = Image::new_fill(
        Extent3d {
            width: PICTURE_PX,
            height: PICTURE_PX,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0u8, 0, 0, 0],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    let handle = images.add(image);
    commands.spawn((
        PortraitCamera,
        Camera3d::default(),
        Camera {
            order: CAMERA_ORDER,
            is_active: false,
            clear_color: ClearColorConfig::Custom(BACKDROP),
            ..default()
        },
        RenderTarget::Image(handle.clone().into()),
        Projection::Perspective(PerspectiveProjection {
            fov: FOV_RAD,
            near: NEAR,
            far: FAR,
            ..default()
        }),
        Tonemapping::Linear,
        Msaa::Off,
        Transform::default(),
    ));
    commands.insert_resource(Portrait { visible: false });
    handle
}

/// The entity that says the line: the speaker of the line, or the NPC of the conversation.
pub fn speaker_id(snap: &SceneSnapshot, dialog: &DialogState) -> u32 {
    dialog
        .speaker_index
        .and_then(|index| snap.entities.iter().find(|e| e.act_index == index))
        .map_or(dialog.npc_id, |e| e.id)
}

/// The place of the portrait camera and the point it looks at. `top` is the name anchor of the
/// model, and `scale` is the scale of the model.
fn portrait_view(top: Vec3, scale: f32, toward_viewer: Vec3) -> (Vec3, Vec3) {
    let head = top - Vec3::Y * HEAD_DROP * scale;
    let half = FRAME_HALF * scale;
    let distance = half / (FOV_RAD / 2.0).tan();
    let flat = Vec3::new(toward_viewer.x, 0.0, toward_viewer.z);
    let front = flat.try_normalize().unwrap_or(Vec3::Z);
    let direction = Quat::from_rotation_y(SIDE_ANGLE_RAD) * front;
    let eye = head + direction * distance + Vec3::Y * (half * CAMERA_RISE);
    (eye, head)
}

#[allow(clippy::type_complexity)]
pub fn aim_portrait_system(
    scene: Res<SceneState>,
    portrait: Option<ResMut<Portrait>>,
    models: Query<
        (
            &Transform,
            &WorldEntity,
            Option<&NameplateLocator>,
            Option<&BakedActor>,
            Has<MountedRider>,
        ),
        Without<PortraitCamera>,
    >,
    mut cameras: Query<(&mut Camera, &mut Transform), With<PortraitCamera>>,
) {
    let (Some(mut portrait), Ok((mut camera, mut transform))) = (portrait, cameras.single_mut())
    else {
        return;
    };
    let snap = &scene.snapshot;
    let view = snap
        .dialog
        .as_ref()
        .filter(|_| snap.delivery_box.is_none())
        .and_then(|dialog| {
            let id = speaker_id(snap, dialog);
            let (model, _, locator, baked, mounted) =
                models.iter().find(|(_, world, ..)| world.id == id)?;
            let feet = model.translation;
            let scale = locator.map_or(1.0, |l| l.model_scale) * model.scale.y;
            let top = nameplate_anchor(model, locator, mounted).unwrap_or_else(|| {
                let height = baked.map_or(FALLBACK_HEIGHT, |b| b.actor_height);
                feet + Vec3::Y * (height * model.scale.y + NAME_GAP * scale)
            });
            // The speaker turns to the character, so the camera is on the side of the character.
            let viewer = models
                .iter()
                .find(|(_, world, ..)| Some(world.id) == snap.self_char_id && world.id != id)
                .map(|(model, ..)| model.translation);
            let toward = viewer.map_or(Vec3::Z, |viewer| viewer - feet);
            Some(portrait_view(top, scale, toward))
        });
    let visible = view.is_some();
    if camera.is_active != visible {
        camera.is_active = visible;
    }
    if portrait.visible != visible {
        portrait.visible = visible;
    }
    if let Some((eye, head)) = view {
        let wanted = Transform::from_translation(eye).looking_at(head, Vec3::Y);
        if *transform != wanted {
            *transform = wanted;
        }
    }
}

/// The difference of two angles, from -pi to pi.
fn angle_difference(to: f32, from: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// The yaw of the main camera that looks from the character to the speaker.
fn yaw_toward(dx: f32, dy: f32) -> f32 {
    // A heading has the direction (cos a, -sin a) on the wire X and Y axes.
    let angle = (-dy).atan2(dx);
    -angle - std::f32::consts::FRAC_PI_2
}

/// Turns the main camera to the speaker when a conversation starts. A drag of the camera stops
/// the turn.
pub fn face_speaker_system(
    scene: Res<SceneState>,
    time: Res<Time>,
    pointer: Res<MousePointer>,
    chase: Option<ResMut<ChaseCamera>>,
    mut conversation: Local<Option<u32>>,
    mut goal: Local<Option<f32>>,
) {
    let Some(mut chase) = chase else {
        return;
    };
    let snap = &scene.snapshot;
    let npc = snap.dialog.as_ref().map(|dialog| dialog.npc_id);
    if npc != *conversation {
        *conversation = npc;
        *goal = npc
            .filter(|id| Some(*id) != snap.self_char_id)
            .and_then(|id| snap.entities.iter().find(|e| e.id == id))
            .map(|entity| {
                let own = snap.self_pos.pos;
                yaw_toward(entity.pos.x - own.x, entity.pos.y - own.y) + SHOULDER_ANGLE_RAD
            });
    }
    if pointer.left_dragged || pointer.right_dragged {
        *goal = None;
    }
    let Some(wanted) = *goal else {
        return;
    };
    let left = angle_difference(wanted, chase.yaw);
    if left.abs() < TURN_DONE_RAD {
        *goal = None;
        return;
    }
    chase.yaw += left * (TURN_RATE * time.delta_secs()).min(1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portrait_camera_looks_at_the_head_from_the_side_of_the_viewer() {
        let top = Vec3::new(0.0, 2.0, 0.0);
        let (eye, head) = portrait_view(top, 1.0, Vec3::new(0.0, 0.0, 5.0));
        assert!((head.y - (2.0 - HEAD_DROP)).abs() < 1e-5);
        assert!(eye.z > 0.0, "the camera is on the side of the viewer");
        assert!(eye.y > head.y);
        let small = portrait_view(top, 0.5, Vec3::Z);
        assert!((small.0 - small.1).length() < (eye - head).length());
    }

    #[test]
    fn the_angle_difference_takes_the_short_way() {
        let d = angle_difference(0.1, std::f32::consts::TAU - 0.1);
        assert!((d - 0.2).abs() < 1e-5);
        assert!((angle_difference(-0.1, 0.1) + 0.2).abs() < 1e-5);
    }

    #[test]
    fn the_yaw_toward_a_point_is_the_yaw_of_its_heading() {
        // Heading 0 has the direction (1, 0) on the wire axes.
        let yaw = yaw_toward(1.0, 0.0);
        assert_eq!(kuluu_render::camera::heading_for_yaw(yaw), 0);
        // Heading 64 has the direction (0, -1).
        let yaw = yaw_toward(0.0, -1.0);
        assert_eq!(kuluu_render::camera::heading_for_yaw(yaw), 64);
    }
}
