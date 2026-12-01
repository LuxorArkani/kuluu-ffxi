//! The client side of the party window: each entry of the context menu and each
//! button of the invite prompt becomes a party packet, a target change, or a
//! focus change. Tier: client-only.

use bevy::prelude::*;
use kuluu_render::hud::party_window::{ContextAction, ContextActionChosen, FocusTarget};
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

pub fn register(app: &mut App) {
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
