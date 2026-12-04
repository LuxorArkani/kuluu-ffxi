//! The quests on the screen: the list below the small map, and the signs in the world and on the
//! maps. Tier: enhanced.
//!
//! "!" is a person with a new quest. "?" is the next step of a quest that the character has. It is
//! grey while the character does not have all the items for it. The crossed swords are over an enemy
//! of a quest.

use std::collections::HashMap;

use bevy::prelude::*;
use kuluu_render::camera::nameplate_anchor;
use kuluu_render::components::{IsSelf, MountedRider, WorldEntity};
use kuluu_render::hud::style::text_font;
use kuluu_render::minimap::{
    MinimapAabb, MinimapMode, MinimapOverlayLayer, MinimapState, MinimapView, MINIMAP_UI_SIZE_PX,
};
use kuluu_render::nameplate_billboard::{text_image, BillboardFont};
use kuluu_render::scene::NameplateLocator;
use kuluu_render::{MousePointer, SceneState};
use kuluu_snapshot::EntityKind;

use crate::library::Library;
use crate::map::{MapLayer, MapUi};
use crate::marks::{over_name, ScreenPlace, SIGN_WIDTH};
use crate::options::{Options, Switch, WindowAsks, WindowKey};
use crate::panel::{Game, Panel};
use crate::quests::{read_steps, steps_of, QuestKey, QuestsUi, Step, What};
use crate::ui::{palette, Movable, UiBlock, UnderPointer};

const LIST_WIDTH_PX: f32 = MINIMAP_UI_SIZE_PX + 58.0;
const LIST_EDGE_PX: f32 = 16.0;
/// The list is below the frame of the small map.
const LIST_TOP_PX: f32 = 290.0;
const LIST_GAP_PX: f32 = 3.0;
const ENTRY_PAD_PX: f32 = 6.0;
const ENTRY_RADIUS_PX: f32 = 5.0;
const NAME_FONT_PX: f32 = 13.0;
const STEP_FONT_PX: f32 = 12.0;
const FULL_PERCENT: f32 = 100.0;
/// The list has the best of them. The window has them all.
const ENTRIES: usize = 5;
const ENTRY_IDLE: Color = Color::srgba(0.09, 0.10, 0.12, 0.62);
const ENTRY_HOVER: Color = Color::srgba(0.24, 0.24, 0.26, 0.92);

const WORLD_SIGNS: usize = 32;
const SIGN_NEAR_PX: f32 = 84.0;
const SIGN_FAR_PX: f32 = 36.0;
const SIGN_NEAR_YALMS: f32 = 6.0;
const SIGN_FAR_YALMS: f32 = 45.0;
const SIGN_MAX_YALMS: f32 = 60.0;

const MAP_SIGNS: usize = 40;
const MAP_SIGN_PX: f32 = 16.0;
const MAP_SIGN_FONT_PX: f32 = 13.0;
const MAP_SIGN_FILL: Color = Color::srgba(0.05, 0.05, 0.07, 0.85);

/// The kinds of signs. A kind that is sooner in the list takes the place of a later one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sign {
    Step,
    Enemy,
    Wait,
    New,
}

impl Sign {
    const EACH: [Sign; 4] = [Sign::Step, Sign::Enemy, Sign::Wait, Sign::New];

    fn letter(self) -> char {
        match self {
            Sign::Step | Sign::Wait => '?',
            Sign::Enemy => '\u{2694}',
            Sign::New => '!',
        }
    }

    fn rgb(self) -> [u8; 3] {
        match self {
            Sign::Step | Sign::New => [255, 208, 64],
            Sign::Enemy => [255, 112, 88],
            Sign::Wait => [176, 180, 188],
        }
    }

    fn of(step: &Step) -> Option<Self> {
        match step.what {
            _ if step.new => Some(Sign::New),
            _ if !step.strong => None,
            What::Defeat => Some(Sign::Enemy),
            What::Talk | What::Give if step.is_ready() => Some(Sign::Step),
            What::Talk | What::Give => Some(Sign::Wait),
            What::Go | What::Battle => None,
        }
    }
}

/// The steps that the server sent last, without the quests that the player hides.
#[derive(Resource, Debug, Default)]
pub struct QuestSteps {
    number: u32,
    steps: Vec<Step>,
    /// The quests of the list, the best one first.
    listed: Vec<QuestKey>,
}

#[derive(Component)]
pub struct QuestList;

#[derive(Component)]
pub struct ListEntry(usize);

#[derive(Component)]
pub struct EntryName(usize);

#[derive(Component)]
pub struct EntryStep(usize);

#[derive(Component)]
pub struct WorldSign(usize);

#[derive(Resource)]
pub struct SignPictures([Handle<Image>; Sign::EACH.len()]);

/// A sign on the small map or on the large one.
#[derive(Component)]
pub struct MapSign {
    place: usize,
    small: bool,
}

pub fn spawn_quest_signs(
    mut commands: Commands,
    font: Res<BillboardFont>,
    mut images: ResMut<Assets<Image>>,
) {
    let pictures = Sign::EACH.map(|sign| {
        let [red, green, blue] = sign.rgb();
        let letter = sign.letter().to_string();
        images.add(text_image(&font.0, &letter, [red, green, blue, u8::MAX]))
    });
    for place in 0..WORLD_SIGNS {
        commands.spawn((
            WorldSign(place),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            ImageNode::new(pictures[0].clone()),
            Pickable::IGNORE,
        ));
    }
    commands.insert_resource(SignPictures(pictures));

    let home = Vec2::new(-LIST_WIDTH_PX - LIST_EDGE_PX, LIST_TOP_PX);
    commands
        .spawn((
            QuestList,
            UiBlock,
            Movable::at("quest-list", home),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(FULL_PERCENT),
                top: Val::Px(0.0),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                width: Val::Px(LIST_WIDTH_PX),
                display: Display::None,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(LIST_GAP_PX),
                ..default()
            },
        ))
        .with_children(|list| {
            for place in 0..ENTRIES {
                list.spawn((
                    ListEntry(place),
                    Node {
                        display: Display::None,
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(Val::Px(ENTRY_PAD_PX)),
                        border_radius: BorderRadius::all(Val::Px(ENTRY_RADIUS_PX)),
                        ..default()
                    },
                    BackgroundColor(ENTRY_IDLE),
                ))
                .with_children(|entry| {
                    entry.spawn((
                        EntryName(place),
                        Text::new(""),
                        text_font(NAME_FONT_PX),
                        TextColor(palette::NOTICE),
                        Pickable::IGNORE,
                    ));
                    entry.spawn((
                        EntryStep(place),
                        Text::new(""),
                        text_font(STEP_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                });
            }
        });
}

/// The quests that have a step, with the ones for this area first.
fn best_quests(steps: &[Step], zone: Option<u16>) -> Vec<QuestKey> {
    let mut keys: Vec<_> = steps
        .iter()
        .filter(|step| !step.new)
        .map(|step| step.key)
        .collect();
    keys.sort();
    keys.dedup();
    keys.sort_by_key(|key| {
        let own = steps_of(steps, *key, zone);
        let is_here = |step: &&Step| step.strong && Some(step.zone) == zone;
        let here = own.iter().copied().find(is_here);
        (
            here.is_none(),
            !here.is_some_and(Step::is_ready),
            !own[0].strong,
        )
    });
    keys
}

pub fn read_steps_system(
    library: Res<Library>,
    options: Res<Options>,
    scene: Res<SceneState>,
    mut zone: Local<Option<u16>>,
    mut quests: ResMut<QuestSteps>,
) {
    let number = library.number("queststeps");
    let here = scene.snapshot.zone_id;
    if quests.number == number && *zone == here && !options.is_changed() {
        return;
    }
    *zone = here;
    quests.number = number;
    quests.steps = read_steps(&library);
    quests
        .steps
        .retain(|step| step.new || !options.hides(&step.key.code()));
    quests.listed = best_quests(&quests.steps, here);
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_quest_list(
    game: Game,
    quests: Res<QuestSteps>,
    under: Res<UnderPointer>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    mut window: ResMut<QuestsUi>,
    mut asks: ResMut<WindowAsks>,
    mut list: Query<&mut Node, (With<QuestList>, Without<ListEntry>)>,
    mut entries: Query<(Entity, &ListEntry, &mut Node, &mut BackgroundColor)>,
    mut names: Query<(&EntryName, &mut Text), Without<EntryStep>>,
    mut words: Query<(&EntryStep, &mut Text, &mut TextColor), Without<EntryName>>,
) {
    let zone = game.snap().zone_id;
    let shown = if game.options.on(Switch::QuestList) {
        &quests.listed[..quests.listed.len().min(ENTRIES)]
    } else {
        &[]
    };
    let display = |on: bool| if on { Display::Flex } else { Display::None };
    if let Ok(mut node) = list.single_mut() {
        let wanted = display(!shown.is_empty());
        if node.display != wanted {
            node.display = wanted;
        }
    }
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    for (entity, entry, mut node, mut fill) in &mut entries {
        let key = shown.get(entry.0);
        let wanted = display(key.is_some());
        if node.display != wanted {
            node.display = wanted;
        }
        let over = under.0.contains(&entity);
        let wanted = if over { ENTRY_HOVER } else { ENTRY_IDLE };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
        if let Some(key) = key.filter(|_| over && clicked) {
            window.show(*key);
            if !window.is_open() {
                asks.ask(WindowKey::Quests);
            }
        }
    }
    for (entry, mut text) in &mut names {
        let name = shown.get(entry.0).map(|key| key.name(&game));
        if let Some(name) = name.filter(|name| text.0 != *name) {
            text.0 = name;
        }
    }
    for (entry, mut text, mut tint) in &mut words {
        let Some(key) = shown.get(entry.0) else {
            continue;
        };
        let own = steps_of(&quests.steps, *key, zone);
        let Some(step) = own.first() else {
            continue;
        };
        let line = step.line(&game);
        if text.0 != line {
            text.0 = line;
        }
        let wanted = if step.strong && step.is_ready() && Some(step.zone) == zone {
            palette::NPC
        } else {
            palette::TEXT
        };
        if tint.0 != wanted {
            tint.0 = wanted;
        }
    }
}

/// The sign of each person and thing, and of each name of an enemy, in this area.
fn signs_here(steps: &[Step], zone: Option<u16>) -> (HashMap<u32, Sign>, HashMap<&str, Sign>) {
    let mut things: HashMap<u32, Sign> = HashMap::new();
    let mut enemies = HashMap::new();
    for step in steps.iter().filter(|step| Some(step.zone) == zone) {
        let Some(sign) = Sign::of(step) else {
            continue;
        };
        if sign == Sign::Enemy {
            enemies.insert(step.name.as_str(), sign);
        } else if step.entity != 0 {
            let held = things.entry(step.entity).or_insert(sign);
            *held = sign.min(*held);
        }
    }
    (things, enemies)
}

fn size_at(yalms: f32) -> f32 {
    let far = ((yalms - SIGN_NEAR_YALMS) / (SIGN_FAR_YALMS - SIGN_NEAR_YALMS)).clamp(0.0, 1.0);
    SIGN_NEAR_PX + (SIGN_FAR_PX - SIGN_NEAR_PX) * far
}

/// Puts the signs over the people, the things and the enemies.
#[allow(clippy::type_complexity)]
pub fn update_world_signs(
    quests: Res<QuestSteps>,
    options: Res<Options>,
    scene: Res<SceneState>,
    screen: ScreenPlace,
    pictures: Res<SignPictures>,
    world: Query<(
        &Transform,
        &WorldEntity,
        Option<&NameplateLocator>,
        Has<MountedRider>,
    )>,
    mut nodes: Query<(&WorldSign, &mut Node, &mut ImageNode)>,
) {
    let snap = &scene.snapshot;
    let mut shown = Vec::new();
    if options.on(Switch::QuestSigns) {
        let (things, enemies) = signs_here(&quests.steps, snap.zone_id);
        let mut wanted = things;
        if !enemies.is_empty() {
            for enemy in snap.entities.iter().filter(|e| e.kind == EntityKind::Mob) {
                let name = enemy.name.as_deref().unwrap_or_default();
                if let Some(sign) = enemies.get(name).filter(|_| enemy.hp_pct != Some(0)) {
                    wanted.insert(enemy.id, *sign);
                }
            }
        }
        for (transform, entity, locator, mounted) in &world {
            let Some(sign) = wanted.get(&entity.id) else {
                continue;
            };
            let top = over_name(transform, nameplate_anchor(transform, locator, mounted));
            if let Some((at, yalms)) = screen.of(top).filter(|(_, far)| *far < SIGN_MAX_YALMS) {
                shown.push((at, yalms, *sign));
            }
        }
        shown.sort_by(|one, other| one.1.total_cmp(&other.1));
    }
    for (sign, mut node, mut image) in &mut nodes {
        let Some((at, yalms, kind)) = shown.get(sign.0) else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        let size = size_at(*yalms);
        node.display = Display::Flex;
        node.height = Val::Px(size);
        node.left = Val::Px(at.x - size * SIGN_WIDTH / 2.0);
        node.top = Val::Px(at.y - size);
        let place = Sign::EACH.iter().position(|one| one == kind);
        let picture = &pictures.0[place.unwrap_or_default()];
        if image.image != *picture {
            image.image = picture.clone();
        }
    }
}

/// The places of the signs on a map, as a part of its width and of its height.
fn map_places(steps: &[Step], zone: Option<u16>, area: &MinimapAabb) -> Vec<(Vec2, Sign)> {
    let mut places: HashMap<u32, (Vec2, Sign)> = HashMap::new();
    for step in steps {
        let Some(sign) = Sign::of(step).filter(|_| step.entity != 0 && Some(step.zone) == zone)
        else {
            continue;
        };
        let at = Vec3::new(step.x as f32, 0.0, -step.z as f32);
        // A step that is not on the part of the map has its sign at the edge.
        let at = if step.new {
            area.world_to_uv_or_offscreen(at)
        } else {
            Some(area.world_to_uv(at))
        };
        if let Some(at) = at {
            let held = places.entry(step.entity).or_insert((at, sign));
            held.1 = sign.min(held.1);
        }
    }
    let mut places: Vec<_> = places.into_iter().collect();
    places.sort_by_key(|(id, (_, sign))| (*sign, *id));
    places.into_iter().map(|(_, place)| place).collect()
}

fn spawn_map_signs(commands: &mut Commands, layer: Entity, small: bool) {
    commands.entity(layer).with_children(|layer| {
        for place in 0..MAP_SIGNS {
            layer.spawn((
                MapSign { place, small },
                Node {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    width: Val::Px(MAP_SIGN_PX),
                    height: Val::Px(MAP_SIGN_PX),
                    margin: UiRect {
                        left: Val::Px(-MAP_SIGN_PX / 2.0),
                        top: Val::Px(-MAP_SIGN_PX / 2.0),
                        ..default()
                    },
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(MAP_SIGN_FILL),
                ZIndex(1),
                Pickable::IGNORE,
                children![(
                    Text::new(""),
                    text_font(MAP_SIGN_FONT_PX),
                    TextColor(palette::NOTICE),
                    Pickable::IGNORE,
                )],
            ));
        }
    });
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_map_signs(
    mut commands: Commands,
    quests: Res<QuestSteps>,
    options: Res<Options>,
    scene: Res<SceneState>,
    map: Res<MapUi>,
    state: Res<MinimapState>,
    mode: Res<MinimapMode>,
    view: Res<MinimapView>,
    own: Query<(), With<IsSelf>>,
    layers: Query<(Entity, Has<MapLayer>), Or<(With<MapLayer>, With<MinimapOverlayLayer>)>>,
    mut signs: Query<(&MapSign, &mut Node, &Children)>,
    mut letters: Query<(&mut Text, &mut TextColor)>,
) {
    if signs.is_empty() {
        for (layer, large) in &layers {
            spawn_map_signs(&mut commands, layer, !large);
        }
        return;
    }
    let is_on = options.on(Switch::QuestSigns) && !own.is_empty();
    let zone = scene.snapshot.zone_id;
    let places_of = |area: Option<MinimapAabb>| {
        area.filter(|_| is_on)
            .map(|area| map_places(&quests.steps, zone, &area))
            .unwrap_or_default()
    };
    let small = places_of(view.visible_aabb);
    let large = places_of(state.active_aabb(*mode).filter(|_| map.open));
    for (sign, mut node, children) in &mut signs {
        let places = if sign.small { &small } else { &large };
        let Some((at, kind)) = places.get(sign.place) else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        node.display = Display::Flex;
        node.left = Val::Percent(at.x * FULL_PERCENT);
        node.top = Val::Percent(at.y * FULL_PERCENT);
        let Some((mut text, mut tint)) = children
            .first()
            .and_then(|letter| letters.get_mut(*letter).ok())
        else {
            continue;
        };
        let letter = kind.letter().to_string();
        if text.0 != letter {
            text.0 = letter;
        }
        let [red, green, blue] = kind.rgb();
        let wanted = Color::srgb_u8(red, green, blue);
        if tint.0 != wanted {
            tint.0 = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use ab_glyph::{Font, FontRef};

    use super::*;
    use crate::library::Document;

    #[test]
    fn the_font_has_each_sign() {
        let font = FontRef::try_from_slice(kuluu_render::ui_font::DEJAVU_SANS_MONO).unwrap();
        for sign in Sign::EACH {
            assert_ne!(font.glyph_id(sign.letter()).0, 0, "{sign:?}");
        }
    }

    #[test]
    fn a_person_has_the_most_useful_sign() {
        let text = "queststeps\n\
            new\tquest\t0\t1\t1\t100\t5\t0\t0\tAnn\t\t1\n\
            step\tquest\t0\t2\t2\t100\t5\t0\t0\tAnn\t600:1:1\t1\n\
            step\tquest\t0\t3\t2\t100\t6\t0\t0\tBob\t600:2:1\t1\n\
            step\tquest\t0\t4\t3\t100\t7\t0\t0\tBat\t\t1\n\
            step\tquest\t0\t5\t1\t100\t8\t0\t0\tEve\t\t0\n\
            step\tquest\t0\t6\t1\t230\t9\t0\t0\tFay\t\t1";
        let steps: Vec<_> = Document::parse(text).rows.iter().map(Step::read).collect();
        let (things, enemies) = signs_here(&steps, Some(100));
        assert_eq!(things, HashMap::from([(5, Sign::Step), (6, Sign::Wait)]));
        assert_eq!(enemies, HashMap::from([("Bat", Sign::Enemy)]));
        let best = best_quests(&steps, Some(100));
        assert_eq!(best.len(), 5);
        assert_eq!(best[0].code(), "quest 0 2");
    }
}
