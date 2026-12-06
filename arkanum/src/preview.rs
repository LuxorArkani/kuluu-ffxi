//! The turning model of a new character on the login screen. Tier: client-only.
//!
//! A camera draws the model to a picture, and the creation form shows the picture. The camera,
//! its lights and the model are on their own render layer, so the main camera does not see them.
//! The model has the race, the face and the hair of the form, with no gear.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use kuluu_render::dat_vos2::spawn_equipped;

use crate::login::{GameFiles, Login};

pub const PICTURE_WIDTH_PX: u32 = 240;
pub const PICTURE_HEIGHT_PX: u32 = 360;
/// Layers 2, 3 and 4 are for the gizmos, the minimap and the names.
const PREVIEW_LAYER: usize = 6;
/// The preview camera draws before the other cameras.
const CAMERA_ORDER: isize = -3;
const LOOK_AT: Vec3 = Vec3::new(0.0, 0.85, 0.0);
/// The vertical field of view of the default projection.
const FOV_RAD: f32 = std::f32::consts::FRAC_PI_4;
/// The picture shows the model from the feet to a little over the head.
const FRAME_OVER_HEIGHT: f32 = 1.12;
/// The camera is a little over the middle of the model.
const CAMERA_RISE: f32 = 0.1;
const BACKDROP: Color = Color::srgb(0.07, 0.08, 0.10);
const AMBIENT_LUX: f32 = 2_500.0;
const KEY_LUX: f32 = 15_000.0;
const FILL_LUX: f32 = 7_000.0;
const TURN_RAD_PER_SEC: f32 = 0.3;

/// A clothing slot with model 0 and its slot number in the high bits draws the bare body of the
/// race. Head and weapons stay 0, so the hair shows and the hands are empty.
const SLOT_SHIFT: u16 = 12;
const BARE_BODY: u16 = 2 << SLOT_SHIFT;
const BARE_HANDS: u16 = 3 << SLOT_SHIFT;
const BARE_LEGS: u16 = 4 << SLOT_SHIFT;
const BARE_FEET: u16 = 5 << SLOT_SHIFT;

#[derive(Component)]
pub struct PreviewCamera;

/// The height of a model of the race, in yalms, about.
fn race_height(race: u8) -> f32 {
    match race {
        3 | 4 => 2.05,
        5 | 6 => 1.0,
        7 => 1.65,
        8 => 2.45,
        _ => 1.75,
    }
}

/// The camera sees the full model of the race, as large as the picture lets it.
fn camera_for(race: u8) -> Transform {
    let height = race_height(race);
    let middle = Vec3::Y * height / 2.0;
    let distance = height * FRAME_OVER_HEIGHT / 2.0 / (FOV_RAD / 2.0).tan();
    let eye = middle + Vec3::new(0.0, height * CAMERA_RISE, distance);
    Transform::from_translation(eye).looking_at(middle, Vec3::Y)
}

/// The parent of the model. It turns.
#[derive(Component)]
pub struct Turntable;

/// Makes the picture, the camera, the lights and the turntable. Gives the picture for the form.
pub fn spawn_preview(commands: &mut Commands, images: &mut Assets<Image>) -> Handle<Image> {
    let mut image = Image::new_fill(
        Extent3d {
            width: PICTURE_WIDTH_PX,
            height: PICTURE_HEIGHT_PX,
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
    let layer = RenderLayers::layer(PREVIEW_LAYER);
    commands.spawn((
        PreviewCamera,
        Camera3d::default(),
        Camera {
            order: CAMERA_ORDER,
            is_active: false,
            clear_color: ClearColorConfig::Custom(BACKDROP),
            ..default()
        },
        RenderTarget::Image(handle.clone().into()),
        AmbientLight {
            color: Color::srgb(0.88, 0.90, 1.0),
            brightness: AMBIENT_LUX,
            ..default()
        },
        layer.clone(),
        camera_for(1),
    ));
    for (lux, from) in [
        (KEY_LUX, Vec3::new(1.5, 3.0, 5.0)),
        (FILL_LUX, Vec3::new(-2.5, 2.0, 3.0)),
    ] {
        commands.spawn((
            DirectionalLight {
                illuminance: lux,
                shadow_maps_enabled: false,
                ..default()
            },
            layer.clone(),
            Transform::from_translation(from).looking_at(LOOK_AT, Vec3::Y),
        ));
    }
    commands.spawn((
        Turntable,
        Transform::from_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
        Visibility::default(),
    ));
    handle
}

/// Puts each mesh of the model on the layer of the preview camera.
pub fn tag_preview_meshes(
    added: On<Add<Mesh3d>>,
    parents: Query<&ChildOf>,
    turntables: Query<(), With<Turntable>>,
    mut commands: Commands,
) {
    let mesh = added.event().event_target();
    if parents
        .iter_ancestors(mesh)
        .any(|ancestor| turntables.contains(ancestor))
    {
        commands
            .entity(mesh)
            .insert(RenderLayers::layer(PREVIEW_LAYER));
    }
}

/// Makes the model again when the race, the face or the hair changes. The camera draws only
/// while the form is open.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn preview_system(
    login: Res<Login>,
    files: Res<GameFiles>,
    time: Res<Time>,
    mut shown: Local<Option<(u8, u8)>>,
    mut turntables: Query<(Entity, &mut Transform, Option<&Children>), With<Turntable>>,
    mut cameras: Query<(&mut Camera, &mut Transform), (With<PreviewCamera>, Without<Turntable>)>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let look = login.preview_look();
    let Ok((mut camera, mut view)) = cameras.single_mut() else {
        return;
    };
    if camera.is_active != look.is_some() {
        camera.is_active = look.is_some();
    }
    let Ok((parent, mut transform, children)) = turntables.single_mut() else {
        return;
    };
    if look.is_some() {
        transform.rotate_y(TURN_RAD_PER_SEC * time.delta_secs());
    }
    if look == *shown {
        return;
    }
    for child in children.into_iter().flatten() {
        commands.entity(*child).despawn();
    }
    *shown = look;
    let (Some((race, face)), Some(dat)) = (look, files.0.as_deref()) else {
        return;
    };
    *view = camera_for(race);
    spawn_equipped(
        dat,
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        parent,
        race,
        face,
        0,
        BARE_BODY,
        BARE_HANDS,
        BARE_LEGS,
        BARE_FEET,
        0,
        0,
        0,
    );
}
