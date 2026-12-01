//! The client side of the party window: each entry of the context menu and each
//! button of the invite prompt becomes a party packet, a target change, or a
//! focus change. Tier: client-only.

use bevy::prelude::*;
use kuluu_render::hud::party_window::{
    ContextAction, ContextActionChosen, ContextMenu, FocusTarget, OwnWindow,
};
use kuluu_render::input_mode::{InputMode, MenuKind, MenuStack};
use kuluu_render::{SceneState, Target};
use kuluu_session::state::{AgentCommand, PartyOp};

use super::action_bar::QueuedCommandLines;
use super::input::CommandTx;
use super::text_input::push_system_chat_line;

const CHECK_COMMAND: &str = "/check";

fn party_action_system(
    mut chosen: MessageReader<ContextActionChosen>,
    cmd_tx: Option<Res<CommandTx>>,
    mut scene: ResMut<SceneState>,
    mut target: ResMut<Target>,
    mut focus: ResMut<FocusTarget>,
    mut queue: ResMut<QueuedCommandLines>,
    mut mode: ResMut<InputMode>,
    mut character: ResMut<kuluu_render::hud::character_window::CharacterWindowOpen>,
    mut book: ResMut<kuluu_render::hud::spellbook::Spellbook>,
) {
    for ContextActionChosen(action) in chosen.read() {
        let op = match action {
            ContextAction::Target(id) => {
                target.id = Some(*id);
                continue;
            }
            ContextAction::SetFocus(id) => {
                focus.id = Some(*id);
                continue;
            }
            ContextAction::ClearFocus => {
                focus.id = None;
                continue;
            }
            ContextAction::OpenWindow(window) => {
                let menu = match window {
                    OwnWindow::Character => {
                        character.0 = true;
                        None
                    }
                    OwnWindow::Spellbook => {
                        book.open = true;
                        None
                    }
                    OwnWindow::Equipment => Some(MenuKind::Equipment),
                    OwnWindow::Items => Some(MenuKind::Items),
                };
                if let (Some(kind), InputMode::World) = (menu, &*mode) {
                    let mut stack = MenuStack::root();
                    stack.push(kind);
                    *mode = InputMode::Menu(stack);
                }
                continue;
            }
            ContextAction::Check(id) => {
                target.id = Some(*id);
                queue.0.push(CHECK_COMMAND.to_string());
                continue;
            }
            ContextAction::Invite(id) => {
                let index = scene
                    .snapshot
                    .entities
                    .iter()
                    .find(|entity| entity.id == *id)
                    .map(|entity| entity.act_index);
                let Some(target_index) = index else {
                    push_system_chat_line(&mut scene, "That player is not in view.".to_string());
                    continue;
                };
                PartyOp::Invite {
                    target_id: *id,
                    target_index,
                }
            }
            ContextAction::Kick(name) => PartyOp::Kick { name: name.clone() },
            ContextAction::MakeLeader(name) => PartyOp::MakeLeader { name: name.clone() },
            ContextAction::LeaveParty => PartyOp::Leave,
            ContextAction::AnswerInvite(accept) => PartyOp::AnswerInvite { accept: *accept },
        };
        let Some(cmd_tx) = cmd_tx.as_ref() else {
            continue;
        };
        if let Err(err) = cmd_tx.0.try_send(AgentCommand::Party { op }) {
            push_system_chat_line(&mut scene, format!("Party action dropped: {err}"));
        }
    }
}

/// The focus is gone when its entity is not a party member and is not in view.
fn drop_lost_focus_system(scene: Res<SceneState>, mut focus: ResMut<FocusTarget>) {
    let Some(id) = focus.id else {
        return;
    };
    let snap = &scene.snapshot;
    let known = snap.entities.iter().any(|entity| entity.id == id)
        || snap.party.iter().any(|member| member.id == id);
    if !known {
        focus.id = None;
    }
}

/// The grouped HUD has no quick menu for the character of the player and no Check input mode.
/// The confirm key on the character opens the context menu. The Check window stays open while
/// the player moves.
fn grouped_modes_system(
    mut mode: ResMut<InputMode>,
    scene: Res<SceneState>,
    target: Res<Target>,
    focus: Res<FocusTarget>,
    pointer: Res<kuluu_render::MousePointer>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut menu: ResMut<ContextMenu>,
) {
    if !kuluu_render::hud::menu::root_grouped() {
        return;
    }
    match &*mode {
        InputMode::Check => *mode = InputMode::World,
        InputMode::TargetAction(_) => {
            let Some(id) = target
                .id
                .filter(|id| scene.snapshot.self_char_id == Some(*id))
            else {
                return;
            };
            let centre = windows.single().map(|window| window.size() / 2.0).ok();
            if let Some(at) = pointer.cursor_pos.or(centre) {
                menu.open_for(&scene.snapshot, focus.id, id, at);
            }
            *mode = InputMode::World;
        }
        _ => {}
    }
}

pub fn register(app: &mut App) {
    app.add_systems(Update, (grouped_modes_system, check_wares_system));
    app.add_systems(
        Update,
        (
            party_action_system
                .after(kuluu_render::hud::party_window::context_menu_system)
                .after(kuluu_render::hud::party_window::invite_prompt_system),
            drop_lost_focus_system,
        ),
    );
}

/// View Wares on the Check window opens the bazaar of the checked player.
fn check_wares_system(
    mut requests: MessageReader<kuluu_render::hud::check_view::CheckWaresRequested>,
    cmd_tx: Option<Res<CommandTx>>,
    scene: Res<SceneState>,
    mut screen: ResMut<kuluu_render::hud::bazaar_view::BazaarScreenState>,
    mut mode: ResMut<InputMode>,
) {
    let Some(request) = requests.read().last().copied() else {
        return;
    };
    let (Some(cmd_tx), InputMode::World) = (cmd_tx, &*mode) else {
        return;
    };
    let Some(target_index) = scene
        .snapshot
        .entities
        .iter()
        .find(|entity| entity.id == request.target_id)
        .map(|entity| entity.act_index)
    else {
        return;
    };
    if cmd_tx
        .0
        .try_send(AgentCommand::OpenBazaar {
            target_id: request.target_id,
            target_index,
        })
        .is_ok()
    {
        screen.reset();
        *mode = InputMode::Bazaar;
    }
}
