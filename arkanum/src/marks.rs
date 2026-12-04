//! The raid marks: signs over enemies and on the ground, which each member of the party sees.
//! Tier: enhanced.
//!
//! The bar has one button for each sign. A left click puts the sign on the target. A right click
//! takes the sign in the hand, and the next click in the world puts it on the ground. A left click
//! on a sign that is on the target takes it away. The server keeps the marks.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use kuluu::view_native::collision_bvh::ZoneCollisionBvh;
use kuluu::view_native::input::CommandTx;
use kuluu_render::camera::{nameplate_anchor, OperatorCamera};
use kuluu_render::components::{MountedRider, WorldEntity};
use kuluu_render::dat_mzb::MzbCollisionGeometry;
use kuluu_render::graphics_settings::GraphicsSettings;
use kuluu_render::hud::style::text_font;
use kuluu_render::nameplate_billboard::{text_image, BillboardFont};
use kuluu_render::scene::NameplateLocator;
use kuluu_render::target_ring::draw_ground_ring;
use kuluu_render::{MousePointer, SceneState, Target};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::EntityKind;

use crate::library::{Document, Library};
use crate::options::{WindowInput, WindowKey};
use crate::targeting::Notice;
use crate::ui::{palette, Movable, PointerOnUi, TextFocus, UiBlock, UnderPointer};

pub const COUNT: usize = 8;

/// The name, the letter of the font and the colour of each sign, in the sequence of the places of
/// the server.
const SIGNS: [(&str, char, [u8; 3]); COUNT] = [
    ("Star", '\u{2605}', [255, 224, 64]),
    ("Circle", '\u{25CF}', [255, 148, 40]),
    ("Diamond", '\u{25C6}', [204, 104, 255]),
    ("Triangle", '\u{25B2}', [72, 220, 88]),
    ("Moon", '\u{263E}', [200, 224, 255]),
    ("Square", '\u{25A0}', [72, 152, 255]),
    ("Cross", '\u{2716}', [255, 72, 64]),
    ("Skull", '\u{2620}', [244, 244, 236]),
];

const BAR_WIDTH_PX: f32 = 330.0;
const BAR_TOP_PX: f32 = 168.0;
const BAR_PAD_PX: f32 = 5.0;
const BAR_GAP_PX: f32 = 3.0;
const BAR_BORDER_PX: f32 = 1.0;
const BAR_RADIUS_PX: f32 = 6.0;
const BUTTON_PX: f32 = 30.0;
const BUTTON_ICON_PX: f32 = 42.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const CLEAR_LABEL: &str = "Clear";
const CLEAR_FONT_PX: f32 = 13.0;
const HALF_PERCENT: f32 = 50.0;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.06);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.20);
/// The sign is on an enemy or on the ground.
const BUTTON_USED: Color = Color::srgba(0.98, 0.86, 0.52, 0.22);
const BUTTON_IN_HAND: Color = Color::srgba(0.98, 0.86, 0.52, 0.55);

/// The size of a sign in the world at the near distance, and at the far distance.
const SIGN_NEAR_PX: f32 = 96.0;
const SIGN_FAR_PX: f32 = 48.0;
const SIGN_NEAR_YALMS: f32 = 8.0;
const SIGN_FAR_YALMS: f32 = 45.0;
/// The sign is over the pointer of the target.
const SIGN_OVER_NAME_PX: f32 = 8.0;
const SIGN_OVER_NAME_YALMS: f32 = 0.30;
const RISE_WITHOUT_ANCHOR: f32 = 1.6;
const SIGN_OVER_GROUND_YALMS: f32 = 1.3;
const RING_YALMS: f32 = 1.3;
const RING_INNER_YALMS: f32 = 1.15;
const RING_GLOW: f32 = 1.6;
const REACH_YALMS: f32 = 200.0;
const BYTE_MAX: f32 = 255.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    Foe(u32),
    /// The zone and the place in the axes of the picture.
    Ground(u16, Vec3),
}

/// The server gives a place with y down and z to the north.
fn from_server(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x as f32, -y as f32, -z as f32)
}

fn read_marks(document: Option<&Document>) -> [Option<Mark>; COUNT] {
    let mut marks = [None; COUNT];
    for row in document
        .map(|document| &document.rows)
        .into_iter()
        .flatten()
    {
        let Some(mark) = (row.whole(0) as usize)
            .checked_sub(1)
            .and_then(|place| marks.get_mut(place))
        else {
            continue;
        };
        *mark = Some(match row.text(1) {
            "foe" => Mark::Foe(row.id(2)),
            _ => Mark::Ground(
                row.id(2) as u16,
                from_server(row.number(3), row.number(4), row.number(5)),
            ),
        });
    }
    marks
}

/// The name of the sign on this enemy.
pub fn sign_of(library: &Library, id: u32) -> Option<(&'static str, Color)> {
    let place = read_marks(library.get("marks"))
        .iter()
        .position(|mark| *mark == Some(Mark::Foe(id)))?;
    let (name, _, rgb) = SIGNS[place];
    Some((name, Color::srgb_u8(rgb[0], rgb[1], rgb[2])))
}

#[derive(Resource, Debug, Default)]
pub struct MarksUi {
    open: bool,
    /// The sign that the next click puts on the ground.
    in_hand: Option<usize>,
}

#[derive(Component)]
pub struct MarkBar;

/// A button of the bar. The button without a sign removes all of them.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkButton(Option<usize>);

/// A sign in the world.
#[derive(Component)]
pub struct MarkSign(usize);

pub fn spawn_marks(
    mut commands: Commands,
    font: Res<BillboardFont>,
    mut images: ResMut<Assets<Image>>,
) {
    let pictures = SIGNS.map(|(_, letter, rgb)| {
        images.add(text_image(
            &font.0,
            &letter.to_string(),
            [rgb[0], rgb[1], rgb[2], u8::MAX],
        ))
    });
    for (place, picture) in pictures.iter().enumerate() {
        commands.spawn((
            MarkSign(place),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            ImageNode::new(picture.clone()),
            Pickable::IGNORE,
        ));
    }
    let home = Vec2::new(-BAR_WIDTH_PX / 2.0, BAR_TOP_PX);
    commands
        .spawn((
            MarkBar,
            UiBlock,
            Movable::at("marks", home),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Px(0.0),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                display: Display::None,
                column_gap: Val::Px(BAR_GAP_PX),
                padding: UiRect::all(Val::Px(BAR_PAD_PX)),
                border: UiRect::all(Val::Px(BAR_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::PANEL),
            BorderColor::all(palette::EDGE),
        ))
        .with_children(|bar| {
            let button = |width: Val| Node {
                width,
                height: Val::Px(BUTTON_PX),
                overflow: Overflow::clip(),
                padding: UiRect::axes(Val::Px(BAR_PAD_PX), Val::Px(0.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
                ..default()
            };
            for (place, picture) in pictures.into_iter().enumerate() {
                bar.spawn((
                    MarkButton(Some(place)),
                    button(Val::Px(BUTTON_PX)),
                    BackgroundColor(BUTTON_IDLE),
                ))
                .with_children(|cell| {
                    cell.spawn((
                        Node {
                            height: Val::Px(BUTTON_ICON_PX),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        ImageNode::new(picture),
                        Pickable::IGNORE,
                    ));
                });
            }
            bar.spawn((
                MarkButton(None),
                button(Val::Auto),
                BackgroundColor(BUTTON_IDLE),
            ))
            .with_children(|cell| {
                cell.spawn((
                    Text::new(CLEAR_LABEL),
                    text_font(CLEAR_FONT_PX),
                    TextColor(palette::TEXT),
                    Pickable::IGNORE,
                ));
            });
        });
}

fn line_for(place: usize, what: &str) -> AgentCommand {
    AgentCommand::Companion {
        request: CompanionRequest::Line {
            text: format!("mark {place} {what}"),
        },
    }
}

/// What finds the place in the world under the pointer.
#[derive(SystemParam)]
pub struct GroundPointer<'w, 's> {
    pointer: Res<'w, MousePointer>,
    settings: Res<'w, GraphicsSettings>,
    zone: Res<'w, ZoneCollisionBvh>,
    cameras: Query<'w, 's, (&'static Camera, &'static Transform), With<OperatorCamera>>,
}

impl GroundPointer<'_, '_> {
    fn place(&self) -> Option<Vec3> {
        let at = self.pointer.cursor_pos? * self.settings.render_scale();
        let (camera, eye) = self.cameras.single().ok()?;
        let ray = camera
            .viewport_to_world(&GlobalTransform::from(*eye), at)
            .ok()?;
        let zone = self.zone.0.as_ref()?;
        let reach = zone.ray_cast(ray.origin, *ray.direction, REACH_YALMS)?;
        Some(ray.origin + *ray.direction * reach)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn marks_input_system(
    mut input: WindowInput,
    focus: Res<TextFocus>,
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    ground: GroundPointer,
    under: Res<UnderPointer>,
    library: Res<Library>,
    scene: Res<SceneState>,
    target: Res<Target>,
    time: Res<Time<Real>>,
    cmd_tx: Res<CommandTx>,
    cells: Query<(Entity, &MarkButton)>,
    mut on_ui: ResMut<PointerOnUi>,
    mut notice: ResMut<Notice>,
    mut ui: ResMut<MarksUi>,
) {
    if input.wants(WindowKey::Marks, &focus) {
        ui.open = !ui.open;
        ui.in_hand = None;
    }
    if !ui.open {
        return;
    }
    if ui.in_hand.is_some() && input.escapes(&focus) {
        ui.in_hand = None;
    }
    let left = buttons.just_released(MouseButton::Left)
        && !pointer.left_dragged
        && !pointer.left_drag_ended;
    let right = buttons.just_released(MouseButton::Right)
        && !pointer.right_dragged
        && !pointer.right_drag_ended;
    let now = time.elapsed_secs_f64();
    let send = |place: usize, what: &str| {
        let _ = cmd_tx.0.try_send(line_for(place, what));
    };
    if let Some(place) = ui.in_hand.filter(|_| left && !on_ui.0) {
        // This click is for the sign and not for an entity in the world.
        on_ui.0 = true;
        ui.in_hand = None;
        match ground.place() {
            Some(at) => send(
                place + 1,
                &format!("ground {:.2} {:.2} {:.2}", at.x, -at.y, -at.z),
            ),
            None => notice.show("There is no ground at that place.".to_string(), now),
        }
        return;
    }
    let Some((_, button)) = cells.iter().find(|(cell, _)| under.0.contains(cell)) else {
        return;
    };
    let Some(place) = button.0 else {
        if left {
            send(0, "off");
        }
        return;
    };
    let mark = read_marks(library.get("marks"))[place];
    if right {
        ui.in_hand = Some(place);
        notice.show(
            format!("Click on the ground for the {}.", SIGNS[place].0),
            now,
        );
    } else if left {
        let enemy = target.id.filter(|id| {
            let mut entities = scene.snapshot.entities.iter();
            entities.any(|e| e.id == *id && e.kind == EntityKind::Mob)
        });
        match enemy {
            Some(id) if mark != Some(Mark::Foe(id)) => send(place + 1, &format!("foe {id}")),
            None if mark.is_none() => notice.show(
                "Select an enemy, or right click on the sign for a place on the ground."
                    .to_string(),
                now,
            ),
            _ => send(place + 1, "off"),
        }
    }
}

pub fn update_mark_bar(
    ui: Res<MarksUi>,
    library: Res<Library>,
    under: Res<UnderPointer>,
    mut bar: Query<&mut Node, With<MarkBar>>,
    mut cells: Query<(Entity, &MarkButton, &mut BackgroundColor)>,
) {
    let Ok(mut bar) = bar.single_mut() else {
        return;
    };
    let display = if ui.open {
        Display::Flex
    } else {
        Display::None
    };
    if bar.display != display {
        bar.display = display;
    }
    if !ui.open {
        return;
    }
    let marks = read_marks(library.get("marks"));
    for (cell, button, mut fill) in &mut cells {
        let wanted = match button.0 {
            Some(place) if ui.in_hand == Some(place) => BUTTON_IN_HAND,
            _ if under.0.contains(&cell) => BUTTON_HOVER,
            Some(place) if marks[place].is_some() => BUTTON_USED,
            _ => BUTTON_IDLE,
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
}

fn size_at(yalms: f32) -> f32 {
    let far = ((yalms - SIGN_NEAR_YALMS) / (SIGN_FAR_YALMS - SIGN_NEAR_YALMS)).clamp(0.0, 1.0);
    SIGN_NEAR_PX + (SIGN_FAR_PX - SIGN_NEAR_PX) * far
}

/// The place over the name of an entity, or over the entity when its name has no place.
pub fn over_name(transform: &Transform, anchor: Option<Vec3>) -> Vec3 {
    match anchor {
        Some(anchor) => anchor + Vec3::Y * SIGN_OVER_NAME_YALMS,
        None => transform.translation + Vec3::Y * RISE_WITHOUT_ANCHOR,
    }
}

/// Where a place in the world is on the screen.
#[derive(SystemParam)]
pub struct ScreenPlace<'w, 's> {
    settings: Res<'w, GraphicsSettings>,
    ui_scale: Res<'w, UiScale>,
    cameras: Query<'w, 's, (&'static Camera, &'static Transform), With<OperatorCamera>>,
}

impl ScreenPlace<'_, '_> {
    /// The place on the screen, and how far it is from the camera.
    pub fn of(&self, at: Vec3) -> Option<(Vec2, f32)> {
        let (camera, eye) = self.cameras.single().ok()?;
        let screen = camera
            .world_to_viewport(&GlobalTransform::from(*eye), at)
            .ok()?;
        let scale = self.settings.render_scale() * self.ui_scale.0.max(f32::EPSILON);
        Some((screen / scale, eye.translation.distance(at)))
    }
}

/// Puts the signs over the enemies and over the ground.
pub fn update_mark_signs(
    library: Res<Library>,
    scene: Res<SceneState>,
    screen: ScreenPlace,
    world: Query<(
        &Transform,
        &WorldEntity,
        Option<&NameplateLocator>,
        Has<MountedRider>,
    )>,
    mut signs: Query<(&MarkSign, &mut Node)>,
) {
    let marks = read_marks(library.get("marks"));
    let place_of = |mark: Mark| match mark {
        Mark::Foe(id) => {
            let (transform, _, locator, mounted) =
                world.iter().find(|(_, entity, _, _)| entity.id == id)?;
            let top = over_name(transform, nameplate_anchor(transform, locator, mounted));
            Some((top, SIGN_OVER_NAME_PX))
        }
        Mark::Ground(zone, at) => (scene.snapshot.zone_id == Some(zone))
            .then_some((at + Vec3::Y * SIGN_OVER_GROUND_YALMS, 0.0)),
    };
    for (sign, mut node) in &mut signs {
        let shown = marks[sign.0].and_then(place_of).and_then(|(at, rise)| {
            let (at, yalms) = screen.of(at)?;
            Some((at, rise, size_at(yalms)))
        });
        let Some((at, rise, size)) = shown else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        node.display = Display::Flex;
        node.height = Val::Px(size);
        node.left = Val::Px(at.x - size * SIGN_WIDTH / 2.0);
        node.top = Val::Px(at.y - size - rise);
    }
}

/// The width of the picture of a sign, as a part of its height. The picture has an empty part
/// below the sign.
pub const SIGN_WIDTH: f32 = 0.5;

/// The rings around the signs on the ground.
pub fn draw_mark_rings(
    library: Res<Library>,
    scene: Res<SceneState>,
    ground: Option<Res<MzbCollisionGeometry>>,
    mut gizmos: Gizmos,
) {
    for (place, mark) in read_marks(library.get("marks")).into_iter().enumerate() {
        let Some(Mark::Ground(zone, at)) = mark else {
            continue;
        };
        if scene.snapshot.zone_id != Some(zone) {
            continue;
        }
        let glow = SIGNS[place]
            .2
            .map(|part| f32::from(part) / BYTE_MAX * RING_GLOW);
        let colour = LinearRgba::rgb(glow[0], glow[1], glow[2]);
        let height = |xz: Vec2, near: f32| ground.as_ref().and_then(|g| g.ground_nearest(xz, near));
        for radius in [RING_YALMS, RING_INNER_YALMS] {
            draw_ground_ring(
                &mut gizmos,
                Vec2::new(at.x, at.z),
                at.y,
                radius,
                colour,
                0.0,
                &height,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use ab_glyph::{Font, FontRef};

    use super::*;

    #[test]
    fn the_font_has_each_sign() {
        let font = FontRef::try_from_slice(kuluu_render::ui_font::DEJAVU_SANS_MONO).unwrap();
        for (name, letter, _) in SIGNS {
            assert_ne!(font.glyph_id(letter).0, 0, "{name}");
        }
    }

    #[test]
    fn a_sign_is_smaller_when_it_is_far_away() {
        assert_eq!(size_at(0.0), SIGN_NEAR_PX);
        assert_eq!(size_at(1000.0), SIGN_FAR_PX);
        assert!(size_at(20.0) > size_at(30.0));
    }
}
