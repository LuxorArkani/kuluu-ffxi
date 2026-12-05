//! The menu of a player and the party invitation. Tier: client-only.
//!
//! A right click on a player, in the world or in the party frames, opens a
//! small menu at the pointer: invite, send a tell, and the actions of the party
//! leader. A right click on your own character has the command to leave the
//! party. An invitation from a different player shows as a window with the two
//! answers. Each command that this module sends is one that the engine already
//! sends.
//!
//! A party member that is a companion of the player has one more entry: take
//! control. The F2 key does the same for the first other member of the party.
//! The server does the swap only for a companion, and ignores the request for
//! each other player.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::style::text_font;
use kuluu_render::snapshot::resolve_self;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::{AgentCommand, PartyOp};
use kuluu_snapshot::SceneSnapshot;

use crate::chat::Chat;
use crate::ui::{palette, TextFocus, UiBlock, UnderPointer};

const MENU_WIDTH_PX: f32 = 190.0;
const MENU_PAD_PX: f32 = 6.0;
const MENU_GAP_PX: f32 = 3.0;
const MENU_BORDER_PX: f32 = 1.0;
const MENU_RADIUS_PX: f32 = 6.0;
const INVITE_WIDTH_PX: f32 = 340.0;
const INVITE_TOP_PX: f32 = 140.0;
const INVITE_PAD_PX: f32 = 12.0;
const INVITE_GAP_PX: f32 = 10.0;
const HALF_PERCENT: f32 = 50.0;
const NAME_FONT_PX: f32 = 13.0;
const ENTRY_FONT_PX: f32 = 14.0;
const ENTRY_PAD_X_PX: f32 = 8.0;
const ENTRY_PAD_Y_PX: f32 = 5.0;
const ENTRY_RADIUS_PX: f32 = 4.0;
/// The menu is over each window but the game menu.
const MENU_LAYER: i32 = 55;
/// The largest number of entries that a menu has.
const MENU_SLOTS: usize = 4;
const ENTRY_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.06);
const ENTRY_HOVER: Color = Color::srgba(0.71, 0.64, 0.48, 0.35);

/// One entry of the menu of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    /// Take control of this character. The server does this only for a companion.
    Control,
    Invite,
    Tell,
    /// Asks the player to be a friend.
    Befriend,
    MakeLeader,
    Kick,
    /// Opens the level sync window.
    LevelSync,
    Leave,
}

impl Act {
    fn label(self) -> &'static str {
        match self {
            Act::Control => "Take control",
            Act::Invite => "Invite to party",
            Act::Tell => "Send a tell",
            Act::Befriend => "Ask to be a friend",
            Act::MakeLeader => "Make party leader",
            Act::Kick => "Remove from party",
            Act::LevelSync => "Level sync...",
            Act::Leave => "Leave the party",
        }
    }
}

/// The player that the menu is for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Subject {
    id: u32,
    name: String,
}

#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct PlayerMenu {
    /// A click asked for the menu of this player. The menu opens on the next frame.
    pub request: Option<u32>,
    open: Option<Subject>,
    at: Vec2,
    /// The player answered the invitation of this character. The window stays closed for it.
    answered: Option<u32>,
}

#[derive(Component)]
pub struct MenuWindow;

#[derive(Component)]
pub struct MenuName;

#[derive(Component)]
pub struct MenuSlot(usize);

#[derive(Component)]
pub struct MenuSlotText(usize);

#[derive(Component)]
pub struct InviteWindow;

#[derive(Component)]
pub struct InviteLine;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteButton {
    Join,
    Decline,
}

fn entry_node() -> Node {
    Node {
        padding: UiRect::axes(Val::Px(ENTRY_PAD_X_PX), Val::Px(ENTRY_PAD_Y_PX)),
        border_radius: BorderRadius::all(Val::Px(ENTRY_RADIUS_PX)),
        ..default()
    }
}

pub fn spawn_party_ui(mut commands: Commands) {
    commands
        .spawn((
            MenuWindow,
            UiBlock,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: Val::Px(MENU_WIDTH_PX),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(MENU_GAP_PX),
                padding: UiRect::all(Val::Px(MENU_PAD_PX)),
                border: UiRect::all(Val::Px(MENU_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(MENU_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::WINDOW),
            BorderColor::all(palette::EDGE),
            GlobalZIndex(MENU_LAYER),
        ))
        .with_children(|menu| {
            menu.spawn((
                MenuName,
                Text::new(""),
                text_font(NAME_FONT_PX),
                TextColor(palette::PLAYER),
                Pickable::IGNORE,
            ));
            for slot in 0..MENU_SLOTS {
                menu.spawn((
                    MenuSlot(slot),
                    Node {
                        display: Display::None,
                        ..entry_node()
                    },
                    BackgroundColor(ENTRY_IDLE),
                ))
                .with_children(|entry| {
                    entry.spawn((
                        MenuSlotText(slot),
                        Text::new(""),
                        text_font(ENTRY_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                });
            }
        });
    commands
        .spawn((
            InviteWindow,
            UiBlock,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Px(INVITE_TOP_PX),
                margin: UiRect::left(Val::Px(-INVITE_WIDTH_PX / 2.0)),
                width: Val::Px(INVITE_WIDTH_PX),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(INVITE_GAP_PX),
                padding: UiRect::all(Val::Px(INVITE_PAD_PX)),
                border: UiRect::all(Val::Px(MENU_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(MENU_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::WINDOW),
            BorderColor::all(palette::EDGE),
            GlobalZIndex(MENU_LAYER),
        ))
        .with_children(|window| {
            window.spawn((
                InviteLine,
                Text::new(""),
                text_font(ENTRY_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
            window
                .spawn((
                    Node {
                        column_gap: Val::Px(INVITE_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    for (kind, label) in [
                        (InviteButton::Join, "Join"),
                        (InviteButton::Decline, "Decline"),
                    ] {
                        row.spawn((kind, entry_node(), BackgroundColor(ENTRY_IDLE)))
                            .with_children(|button| {
                                button.spawn((
                                    Text::new(label),
                                    text_font(ENTRY_FONT_PX),
                                    TextColor(palette::TEXT),
                                    Pickable::IGNORE,
                                ));
                            });
                    }
                });
        });
}

/// The character is in a party with a different player.
fn grouped(snap: &SceneSnapshot) -> bool {
    snap.party
        .iter()
        .any(|member| member.id != 0 && Some(member.id) != snap.self_char_id)
}

fn leads(snap: &SceneSnapshot) -> bool {
    snap.self_char_id.is_some()
        && resolve_self(&snap.party, snap.self_char_id).is_some_and(|own| own.is_party_leader)
}

/// The entries of the menu of the player. The list is empty when there is nothing to do.
fn entries(snap: &SceneSnapshot, id: u32) -> Vec<Act> {
    let in_party = grouped(snap);
    if Some(id) == snap.self_char_id {
        // The last member of a party is its leader. The server lets that member join no other
        // party before it leaves.
        return if in_party {
            vec![Act::LevelSync, Act::Leave]
        } else if leads(snap) {
            vec![Act::Leave]
        } else {
            vec![]
        };
    }
    let member = in_party && snap.party.iter().any(|member| member.id == id);
    // The server gives control only over the characters of the own account.
    let first = if snap
        .companions
        .roster
        .iter()
        .any(|entry| entry.char_id == id)
    {
        vec![Act::Control, Act::Tell]
    } else {
        vec![Act::Tell, Act::Befriend]
    };
    match (member, leads(snap)) {
        (true, true) => [first, vec![Act::MakeLeader, Act::Kick]].concat(),
        (true, false) => first,
        // Only the leader of a party can invite a player to it.
        (false, false) if in_party => vec![Act::Tell, Act::Befriend],
        (false, _) => vec![Act::Invite, Act::Tell, Act::Befriend],
    }
}

pub(crate) fn name_of(snap: &SceneSnapshot, id: u32) -> Option<String> {
    snap.entities
        .iter()
        .find(|entity| entity.id == id)
        .and_then(|entity| entity.name.clone())
        .or_else(|| {
            snap.party
                .iter()
                .find(|member| member.id == id)
                .and_then(|member| member.name.clone())
        })
        .or_else(|| {
            (Some(id) == snap.self_char_id)
                .then(|| snap.char_name.clone())
                .flatten()
        })
        .filter(|name| !name.is_empty())
}

fn command(snap: &SceneSnapshot, act: Act, subject: &Subject) -> Option<AgentCommand> {
    let op = match act {
        Act::Invite => {
            let entity = snap.entities.iter().find(|e| e.id == subject.id)?;
            PartyOp::Invite {
                target_id: entity.id,
                target_index: entity.act_index,
            }
        }
        Act::MakeLeader => PartyOp::MakeLeader {
            name: subject.name.clone(),
        },
        Act::Kick => PartyOp::Kick {
            name: subject.name.clone(),
        },
        Act::Leave => PartyOp::Leave,
        Act::Control => {
            return Some(AgentCommand::SwapControl {
                char_id: subject.id,
                name: subject.name.clone(),
            })
        }
        Act::Befriend => {
            return Some(AgentCommand::Companion {
                request: CompanionRequest::Line {
                    text: format!("friend add {}", subject.name),
                },
            })
        }
        Act::Tell | Act::LevelSync => return None,
    };
    Some(AgentCommand::Party { op })
}

/// The invitation that waits for an answer.
fn pending_invite<'a>(
    snap: &'a SceneSnapshot,
    menu: &PlayerMenu,
) -> Option<&'a kuluu_snapshot::PartyInvite> {
    snap.party_invite
        .as_ref()
        .filter(|invite| menu.answered != Some(invite.from_id))
}

#[allow(clippy::too_many_arguments)]
pub fn party_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    ui_scale: Res<UiScale>,
    window: Query<&Window, With<PrimaryWindow>>,
    cmd_tx: Option<Res<CommandTx>>,
    slots: Query<&MenuSlot>,
    menus: Query<(), With<MenuWindow>>,
    invite_buttons: Query<&InviteButton>,
    mut menu: ResMut<PlayerMenu>,
    mut chat: ResMut<Chat>,
    mut focus: ResMut<TextFocus>,
    mut open: ResMut<crate::panel::OpenAsk>,
) {
    let snap = &scene.snapshot;
    let mut next = menu.clone();
    let send = |command: AgentCommand| {
        if let Some(cmd_tx) = cmd_tx.as_deref() {
            let _ = cmd_tx.0.try_send(command);
        }
    };
    if snap.party_invite.is_none() {
        next.answered = None;
    }
    let left =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let right = mouse.just_released(MouseButton::Right)
        && !pointer.right_dragged
        && !pointer.right_drag_ended;

    if let Some(id) = next.request.take() {
        let cursor = window
            .single()
            .ok()
            .and_then(|w| w.cursor_position())
            .or(pointer.cursor_pos);
        next.open = match (name_of(snap, id), cursor) {
            (Some(name), Some(cursor)) if !entries(snap, id).is_empty() => {
                next.at = cursor / ui_scale.0.max(f32::EPSILON);
                Some(Subject { id, name })
            }
            _ => None,
        };
    } else if let Some(subject) = next.open.clone() {
        let list = entries(snap, subject.id);
        let on_menu = under.0.iter().any(|entity| menus.contains(*entity));
        let picked = under
            .0
            .iter()
            .find_map(|entity| slots.get(*entity).ok())
            .and_then(|slot| list.get(slot.0))
            .copied();
        if focus.world_has_keys() && keys.just_pressed(KeyCode::Escape) {
            // Escape closes the menu, and that press does nothing else.
            next.open = None;
            focus.closed_this_frame = true;
        } else if let (Some(act), true) = (picked, left) {
            match command(snap, act, &subject) {
                Some(command) => send(command),
                None if act == Act::Tell => {
                    chat.input = format!("/tell {} ", subject.name);
                    focus.active = true;
                }
                None if act == Act::LevelSync => {
                    open.0 = Some(crate::options::WindowKey::Sync);
                }
                None => {}
            }
            next.open = None;
        } else if list.is_empty() || ((left || right) && !on_menu) {
            next.open = None;
        }
    }

    if let (Some(invite), true) = (pending_invite(snap, &next), left) {
        let answer = under
            .0
            .iter()
            .find_map(|entity| invite_buttons.get(*entity).ok())
            .copied();
        if let Some(answer) = answer {
            send(AgentCommand::Party {
                op: PartyOp::AnswerInvite {
                    accept: answer == InviteButton::Join,
                },
            });
            next.answered = Some(invite.from_id);
        }
    }
    if *menu != next {
        *menu = next;
    }
}

fn set_display(node: &mut Node, visible: bool) {
    let display = if visible {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
}

fn set_text(text: &mut Text, value: &str) {
    if text.0 != value {
        text.0 = value.to_string();
    }
}

#[allow(clippy::type_complexity)]
pub fn update_party_ui(
    scene: Res<SceneState>,
    menu: Res<PlayerMenu>,
    under: Res<UnderPointer>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<MenuWindow>>,
        Query<(&MenuSlot, &mut Node)>,
        Query<&mut Node, With<InviteWindow>>,
    )>,
    mut texts: ParamSet<(
        Query<&mut Text, With<MenuName>>,
        Query<(&MenuSlotText, &mut Text)>,
        Query<&mut Text, With<InviteLine>>,
    )>,
    mut fills: Query<(Entity, &mut BackgroundColor), Or<(With<MenuSlot>, With<InviteButton>)>>,
) {
    let snap = &scene.snapshot;
    let list = menu
        .open
        .as_ref()
        .map(|subject| entries(snap, subject.id))
        .unwrap_or_default();
    if let Ok(mut window) = nodes.p0().single_mut() {
        set_display(&mut window, menu.open.is_some());
        let (left, top) = (Val::Px(menu.at.x), Val::Px(menu.at.y));
        if menu.open.is_some() && (window.left != left || window.top != top) {
            window.left = left;
            window.top = top;
        }
    }
    if let (Some(subject), Ok(mut text)) = (&menu.open, texts.p0().single_mut()) {
        set_text(&mut text, &subject.name);
    }
    for (slot, mut node) in &mut nodes.p1() {
        set_display(&mut node, slot.0 < list.len());
    }
    for (slot, mut text) in &mut texts.p1() {
        if let Some(act) = list.get(slot.0) {
            set_text(&mut text, act.label());
        }
    }
    let invite = pending_invite(snap, &menu);
    if let Ok(mut window) = nodes.p2().single_mut() {
        set_display(&mut window, invite.is_some());
    }
    if let (Some(invite), Ok(mut text)) = (invite, texts.p2().single_mut()) {
        let group = if invite.alliance {
            "an alliance"
        } else {
            "a party"
        };
        set_text(
            &mut text,
            &format!("{} invites you to {group}.", invite.from_name),
        );
    }
    for (entity, mut fill) in &mut fills {
        let wanted = if under.0.contains(&entity) {
            ENTRY_HOVER
        } else {
            ENTRY_IDLE
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::PartyMember;

    const OWN: u32 = 5;
    const FRIEND: u32 = 2;
    const STRANGER: u32 = 9;

    fn member(id: u32, leader: bool) -> PartyMember {
        PartyMember {
            id,
            act_index: 0,
            name: None,
            hp: 100,
            mp: 50,
            tp: 0,
            hp_pct: 100,
            mp_pct: 100,
            zone_no: 100,
            main_job: 1,
            main_job_lv: 10,
            sub_job: 0,
            sub_job_lv: 0,
            is_party_leader: leader,
            is_alliance_leader: false,
            party_no: 0,
            in_mog_house: false,
        }
    }

    fn snapshot(party: Vec<PartyMember>) -> SceneSnapshot {
        SceneSnapshot {
            self_char_id: Some(OWN),
            party,
            ..default()
        }
    }

    #[test]
    fn a_player_with_no_party_can_invite_and_has_no_menu_for_the_own_character() {
        let alone = snapshot(vec![member(OWN, false)]);
        assert_eq!(
            entries(&alone, STRANGER),
            vec![Act::Invite, Act::Tell, Act::Befriend]
        );
        assert!(entries(&alone, OWN).is_empty());
    }

    #[test]
    fn the_leader_has_the_leader_actions_and_a_member_does_not() {
        let leader = snapshot(vec![member(OWN, true), member(FRIEND, false)]);
        assert_eq!(
            entries(&leader, FRIEND),
            vec![Act::Tell, Act::Befriend, Act::MakeLeader, Act::Kick]
        );
        assert_eq!(entries(&leader, STRANGER).first(), Some(&Act::Invite));
        assert_eq!(entries(&leader, OWN), vec![Act::LevelSync, Act::Leave]);
        let mut last = leader.clone();
        last.party.retain(|member| member.id == OWN);
        assert_eq!(entries(&last, OWN), vec![Act::Leave]);
        let follower = snapshot(vec![member(OWN, false), member(FRIEND, true)]);
        assert_eq!(entries(&follower, FRIEND), vec![Act::Tell, Act::Befriend]);
        assert_eq!(entries(&follower, STRANGER), vec![Act::Tell, Act::Befriend]);
    }

    #[test]
    fn only_a_companion_can_be_controlled() {
        let mut snap = snapshot(vec![member(OWN, false), member(FRIEND, true)]);
        snap.companions.roster = vec![kuluu_snapshot::CompanionEntry {
            char_id: FRIEND,
            ..default()
        }];
        assert_eq!(entries(&snap, FRIEND), vec![Act::Control, Act::Tell]);
    }

    #[test]
    fn an_answered_invitation_does_not_show_again() {
        let mut snap = snapshot(vec![]);
        snap.party_invite = Some(kuluu_snapshot::PartyInvite {
            from_id: FRIEND,
            from_name: "Smokey".to_string(),
            alliance: false,
        });
        let mut menu = PlayerMenu::default();
        assert!(pending_invite(&snap, &menu).is_some());
        menu.answered = Some(FRIEND);
        assert!(pending_invite(&snap, &menu).is_none());
    }
}
