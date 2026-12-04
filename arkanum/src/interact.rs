//! The prompt for the nearest NPC, object or door that the player can use. Tier: client-only.
//!
//! A door, a portal and many objects have no model, or a model that is a part of the zone. The
//! player can not see where to click. This prompt shows the name, and a click on it or the E key
//! does the same as a right click on the object.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::action_model::NPC_INTERACT_YALMS;
use kuluu_render::hud::style::text_font;
use kuluu_render::{SceneState, Target};
use kuluu_session::state::{ActionKind, AgentCommand};
use kuluu_snapshot::{Entity as Thing, EntityKind, SceneSnapshot};

use crate::targeting::{distance, engaged};
use crate::ui::{palette, Movable, PointerOnUi, TextFocus, UiBlock, UnderPointer};

const PROMPT_WIDTH_PX: f32 = 260.0;
const PROMPT_ABOVE_BOTTOM_PX: f32 = 172.0;
const PROMPT_PAD_X_PX: f32 = 10.0;
const PROMPT_PAD_Y_PX: f32 = 5.0;
const PROMPT_GAP_PX: f32 = 8.0;
const PROMPT_RADIUS_PX: f32 = 6.0;
const PROMPT_BORDER_PX: f32 = 1.0;
const PROMPT_FONT_PX: f32 = 14.0;
const HALF_PERCENT: f32 = 50.0;
const FULL_PERCENT: f32 = 100.0;
const INTERACT_KEY: KeyCode = KeyCode::KeyE;
const INTERACT_KEY_LABEL: &str = "E";
const DOOR_LABEL: &str = "Door";

#[derive(Component)]
pub struct Prompt;

#[derive(Component)]
pub struct PromptButton;

#[derive(Component)]
pub struct PromptName;

/// The text of the prompt. The name of many doors is a code of four characters, such as "_6ey",
/// and some have no name.
fn label(entity: &Thing) -> Option<String> {
    let name = entity.name.as_deref().unwrap_or_default().trim();
    if entity.is_door() && (name.is_empty() || name.starts_with('_')) {
        return Some(DOOR_LABEL.to_string());
    }
    (!name.is_empty()).then(|| name.to_string())
}

/// The target when the player can use it from here. If not, the nearest entity that the player can
/// use.
fn pick(near: &[(u32, f32)], target: Option<u32>) -> Option<u32> {
    if let Some(id) = target.filter(|id| near.iter().any(|(other, _)| other == id)) {
        return Some(id);
    }
    near.iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| *id)
}

fn usable(snap: &SceneSnapshot, target: Option<u32>) -> Option<&Thing> {
    if snap.dialog.is_some() || engaged(snap).is_some() {
        return None;
    }
    let self_pos = snap.self_pos.pos;
    let near: Vec<(u32, f32)> = snap
        .entities
        .iter()
        .filter(|e| matches!(e.kind, EntityKind::Npc | EntityKind::Other))
        .filter(|e| e.is_targetable() && label(e).is_some())
        .map(|e| (e.id, distance(e.pos, self_pos)))
        .filter(|(_, yalms)| *yalms <= NPC_INTERACT_YALMS)
        .collect();
    let id = pick(&near, target)?;
    snap.entities.iter().find(|e| e.id == id)
}

pub fn spawn_prompt(mut commands: Commands) {
    let home = Vec2::new(-PROMPT_WIDTH_PX / 2.0, -PROMPT_ABOVE_BOTTOM_PX);
    commands
        .spawn((
            Prompt,
            Movable::at("prompt", home),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Percent(FULL_PERCENT),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                width: Val::Px(PROMPT_WIDTH_PX),
                display: Display::None,
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn((
                PromptButton,
                UiBlock,
                Node {
                    column_gap: Val::Px(PROMPT_GAP_PX),
                    padding: UiRect::axes(Val::Px(PROMPT_PAD_X_PX), Val::Px(PROMPT_PAD_Y_PX)),
                    border: UiRect::all(Val::Px(PROMPT_BORDER_PX)),
                    border_radius: BorderRadius::all(Val::Px(PROMPT_RADIUS_PX)),
                    ..default()
                },
                BackgroundColor(palette::PANEL),
                BorderColor::all(palette::EDGE),
            ))
            .with_children(|button| {
                button.spawn((
                    Text::new(INTERACT_KEY_LABEL),
                    text_font(PROMPT_FONT_PX),
                    TextColor(palette::NOTICE),
                    Pickable::IGNORE,
                ));
                button.spawn((
                    PromptName,
                    Text::new(""),
                    text_font(PROMPT_FONT_PX),
                    TextColor(palette::TEXT),
                    Pickable::IGNORE,
                ));
            });
        });
}

#[allow(clippy::too_many_arguments)]
pub fn prompt_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    focus: Res<TextFocus>,
    on_ui: Res<PointerOnUi>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    cmd_tx: Option<Res<CommandTx>>,
    prompt: Query<Entity, With<PromptButton>>,
    mut target: ResMut<Target>,
) {
    let key = focus.world_has_keys() && keys.just_pressed(INTERACT_KEY);
    let click = on_ui.0
        && buttons.just_released(MouseButton::Left)
        && prompt.iter().any(|e| under.0.contains(&e));
    if !key && !click {
        return;
    }
    let (Some(entity), Some(cmd_tx)) = (usable(&scene.snapshot, target.id), cmd_tx) else {
        return;
    };
    if target.id != Some(entity.id) {
        target.id = Some(entity.id);
    }
    let _ = cmd_tx.0.try_send(AgentCommand::Action {
        target_id: entity.id,
        target_index: entity.act_index,
        kind: ActionKind::Talk,
    });
}

pub fn update_prompt(
    scene: Res<SceneState>,
    target: Res<Target>,
    mut prompt: Query<&mut Node, With<Prompt>>,
    mut name: Query<&mut Text, With<PromptName>>,
) {
    let (Ok(mut prompt), Ok(mut name)) = (prompt.single_mut(), name.single_mut()) else {
        return;
    };
    let shown = usable(&scene.snapshot, target.id).and_then(label);
    let display = if shown.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if prompt.display != display {
        prompt.display = display;
    }
    if let Some(shown) = shown.filter(|shown| *shown != name.0) {
        name.0 = shown;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_comes_before_the_nearest() {
        let near = [(1, 4.0), (2, 1.5), (3, 5.0)];
        assert_eq!(pick(&near, None), Some(2));
        assert_eq!(pick(&near, Some(3)), Some(3));
        // A target that is too far away is not in the list.
        assert_eq!(pick(&near, Some(9)), Some(2));
        assert_eq!(pick(&[], Some(1)), None);
    }
}
