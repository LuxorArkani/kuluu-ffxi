//! Enhanced (Arkanum companions): the order buttons in the rows of the party frame.
//!
//! Tier: enhanced. The row of a companion has four buttons: rest or stand, stay or follow, attack
//! or stop, and take control. The row of the character of the player has the first one only. The
//! label of a button is what the click does now. The server module does each order and tells the
//! reason when it does not.

use bevy::prelude::*;
use ffxi_proto::decode::animation;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState, Target};
use kuluu_session::companion::{CompanionOrder, CompanionRequest};
use kuluu_session::state::{AgentCommand, HealMode};
use kuluu_snapshot::{Entity as WorldThing, EntityKind, SceneSnapshot};

use crate::control::ControlAsk;
use crate::frames::FrameMembers;
use crate::targeting::Notice;
use crate::ui::{palette, UnderPointer};

const BUTTON_FONT_PX: f32 = 11.0;
const BUTTON_PAD_X_PX: f32 = 4.0;
const BUTTON_PAD_Y_PX: f32 = 2.0;
const BUTTON_GAP_PX: f32 = 3.0;
const BUTTON_RADIUS_PX: f32 = 3.0;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
/// The fill of a button that ends something that goes on now.
const BUTTON_ACTIVE: Color = Color::srgba(0.71, 0.64, 0.48, 0.35);
const NO_TARGET: &str = "Make an enemy your target first.";
const NOT_HERE: &str = "That character is not with you.";
const NOT_NOW: &str = "The character can not do that now.";
const NO_ENEMY: &str = "The character can not attack that, or it is too far.";
const NO_NEED: &str = "The character has all of its HP and MP.";

/// The place of a button in its row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Rest,
    Stay,
    Attack,
    Control,
}

const PLACES: [Place; 4] = [Place::Rest, Place::Stay, Place::Attack, Place::Control];

/// One button: the row of the party frame, then the place in the row.
#[derive(Component)]
pub struct OrderButton(usize, Place);

/// What a button does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    /// Rest or stand, for the character of the player.
    OwnRest(bool),
    Order(CompanionOrder),
    Control,
}

impl Press {
    fn label(self) -> &'static str {
        match self {
            Press::OwnRest(true) | Press::Order(CompanionOrder::Rest) => "Rest",
            Press::OwnRest(false) | Press::Order(CompanionOrder::Stand) => "Stand",
            Press::Order(CompanionOrder::Follow) => "Follow",
            Press::Order(CompanionOrder::Stay) => "Stay",
            Press::Order(CompanionOrder::Attack) => "Attack",
            Press::Order(CompanionOrder::Stop) => "Stop",
            Press::Control => "Control",
        }
    }

    /// The button ends something that goes on now.
    fn ends(self) -> bool {
        matches!(
            self,
            Press::OwnRest(false)
                | Press::Order(
                    CompanionOrder::Stand | CompanionOrder::Follow | CompanionOrder::Stop
                )
        )
    }
}

fn entity(snap: &SceneSnapshot, id: u32) -> Option<&WorldThing> {
    snap.entities.iter().find(|entity| entity.id == id)
}

/// The target of the player, when it is an enemy.
fn enemy_target(snap: &SceneSnapshot, target: Option<u32>) -> Option<u32> {
    target.filter(|id| entity(snap, *id).is_some_and(|found| found.kind == EntityKind::Mob))
}

/// What the button does for this member of the party. There is no button for a member that is
/// not a character of the player.
fn press(snap: &SceneSnapshot, member: u32, place: Place, target: Option<u32>) -> Option<Press> {
    let doing = entity(snap, member).map(|found| found.animation);
    let rests = doing == Some(animation::HEALING);
    if Some(member) == snap.self_char_id {
        return (place == Place::Rest).then_some(Press::OwnRest(!rests));
    }
    let entry = snap
        .companions
        .roster
        .iter()
        .find(|entry| entry.char_id == member && entry.with_you)?;
    let order = match place {
        Place::Rest if rests => CompanionOrder::Stand,
        Place::Rest => CompanionOrder::Rest,
        Place::Stay if entry.stays => CompanionOrder::Follow,
        Place::Stay => CompanionOrder::Stay,
        Place::Attack if doing == Some(animation::ATTACK) => {
            // The companion goes to a different enemy when the player has one as the target.
            let fights = entity(snap, member).map_or(0, |found| found.bt_target_id);
            match enemy_target(snap, target) {
                Some(enemy) if fights != 0 && fights != enemy => CompanionOrder::Attack,
                _ => CompanionOrder::Stop,
            }
        }
        Place::Attack => CompanionOrder::Attack,
        Place::Control => return Some(Press::Control),
    };
    Some(Press::Order(order))
}

fn refusal(cause: u8) -> Option<&'static str> {
    match cause {
        0 => None,
        1 => Some(NOT_HERE),
        3 => Some(NO_ENEMY),
        4 => Some(NO_NEED),
        _ => Some(NOT_NOW),
    }
}

pub fn spawn_orders(row: &mut ChildSpawnerCommands, index: usize) {
    row.spawn((
        Node {
            column_gap: Val::Px(BUTTON_GAP_PX),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|strip| {
        for place in PLACES {
            strip.spawn((
                OrderButton(index, place),
                Node {
                    display: Display::None,
                    flex_grow: 1.0,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
                    border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
                    ..default()
                },
                BackgroundColor(BUTTON_IDLE),
                Text::new(""),
                TextLayout::justify(Justify::Center),
                text_font(BUTTON_FONT_PX),
                TextColor(palette::TEXT),
            ));
        }
    });
}

pub fn update_orders(
    scene: Res<SceneState>,
    target: Res<Target>,
    members: Res<FrameMembers>,
    under: Res<UnderPointer>,
    mut buttons: Query<(
        Entity,
        &OrderButton,
        &mut Node,
        &mut Text,
        &mut BackgroundColor,
    )>,
) {
    for (id, button, mut node, mut text, mut fill) in &mut buttons {
        let now = members
            .member(button.0)
            .and_then(|member| press(&scene.snapshot, member, button.1, target.id));
        let display = if now.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let Some(now) = now else {
            continue;
        };
        if text.0 != now.label() {
            text.0 = now.label().to_string();
        }
        let wanted = if under.0.contains(&id) {
            BUTTON_HOVER
        } else if now.ends() {
            BUTTON_ACTIVE
        } else {
            BUTTON_IDLE
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn orders_click_system(
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    target: Res<Target>,
    members: Res<FrameMembers>,
    time: Res<Time<Real>>,
    cmd_tx: Option<Res<CommandTx>>,
    buttons: Query<&OrderButton>,
    mut ask: ResMut<ControlAsk>,
    mut notice: ResMut<Notice>,
    mut answers: Local<u32>,
) {
    let snap = &scene.snapshot;
    let now = time.elapsed_secs_f64();
    if *answers != snap.companions.orders {
        *answers = snap.companions.orders;
        if let Some(reason) = refusal(snap.companions.order_cause) {
            notice.show(reason.to_string(), now);
        }
    }
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let button = under
        .0
        .iter()
        .find_map(|id| buttons.get(*id).ok())
        .filter(|_| clicked);
    let (Some(button), Some(cmd_tx)) = (button, cmd_tx) else {
        return;
    };
    let Some(member) = members.member(button.0) else {
        return;
    };
    let command = match press(snap, member, button.1, target.id) {
        None => return,
        Some(Press::Control) => {
            ask.take_control(snap, member, now, &cmd_tx);
            return;
        }
        Some(Press::OwnRest(rest)) => AgentCommand::Heal {
            mode: if rest { HealMode::On } else { HealMode::Off },
        },
        Some(Press::Order(order)) => {
            let enemy = enemy_target(snap, target.id);
            if order == CompanionOrder::Attack && enemy.is_none() {
                notice.show(NO_TARGET.to_string(), now);
                return;
            }
            AgentCommand::Companion {
                request: CompanionRequest::Order {
                    char_id: member,
                    order,
                    enemy: enemy.unwrap_or(0),
                },
            }
        }
    };
    let _ = cmd_tx.0.try_send(command);
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::CompanionEntry;

    const OWN: u32 = 2;
    const FRIEND: u32 = 5;
    const STRANGER: u32 = 77;

    fn snapshot(stays: bool) -> SceneSnapshot {
        let mut snap = SceneSnapshot {
            self_char_id: Some(OWN),
            ..default()
        };
        snap.companions.roster = vec![CompanionEntry {
            char_id: FRIEND,
            with_you: true,
            stays,
            ..default()
        }];
        snap
    }

    #[test]
    fn each_label_is_what_the_click_does() {
        let label = |snap: &SceneSnapshot, member, place| {
            press(snap, member, place, None).map(Press::label)
        };
        let follows = snapshot(false);
        assert_eq!(label(&follows, FRIEND, Place::Rest), Some("Rest"));
        assert_eq!(label(&follows, FRIEND, Place::Stay), Some("Stay"));
        assert_eq!(label(&follows, FRIEND, Place::Attack), Some("Attack"));
        assert_eq!(label(&follows, FRIEND, Place::Control), Some("Control"));
        assert_eq!(label(&snapshot(true), FRIEND, Place::Stay), Some("Follow"));
    }

    #[test]
    fn your_own_row_has_rest_only_and_a_stranger_has_no_button() {
        let snap = snapshot(false);
        assert_eq!(
            press(&snap, OWN, Place::Rest, None),
            Some(Press::OwnRest(true))
        );
        assert_eq!(press(&snap, OWN, Place::Attack, None), None);
        for place in PLACES {
            assert_eq!(press(&snap, STRANGER, place, None), None);
        }
    }
}
