//! The default action of a secondary click on a world entity under
//! `kuluu_render::MouseScheme::Direct`. Tier: client-only. Each action sends a
//! packet that the Command Menu already sends.

use bevy::prelude::*;
use kuluu_render::picking::DefaultActionRequest;
use kuluu_render::SceneState;
use kuluu_session::state::{ActionKind, AgentCommand};
use kuluu_snapshot::EntityKind;

use super::input::CommandTx;
use super::text_input::push_system_chat_line;

pub fn default_action_system(
    mut requests: MessageReader<DefaultActionRequest>,
    cmd_tx: Option<Res<CommandTx>>,
    mut scene: ResMut<SceneState>,
    pointer: Res<kuluu_render::MousePointer>,
    focus: Res<kuluu_render::hud::party_window::FocusTarget>,
    mut menu: ResMut<kuluu_render::hud::party_window::ContextMenu>,
) {
    let Some(request) = requests.read().last().copied() else {
        return;
    };
    let Some(cmd_tx) = cmd_tx else {
        return;
    };
    let Some(target) = scene
        .snapshot
        .entities
        .iter()
        .find(|e| e.id == request.target_id)
        .cloned()
    else {
        return;
    };
    // A player has no default action: the menu offers what the character can do with the player.
    let is_other_player =
        target.kind == EntityKind::Pc && scene.snapshot.self_char_id != Some(target.id);
    if is_other_player && kuluu_render::hud::menu::root_grouped() {
        if let Some(at) = pointer.cursor_pos {
            menu.open_for(&scene.snapshot, focus.id, target.id, at);
        }
        return;
    }
    let self_pos = scene.snapshot.self_pos.pos;
    let name = target.name.as_deref().unwrap_or("your target");
    let refusal = match target.kind {
        EntityKind::Mob => super::engage::rejection_line(
            &target,
            self_pos,
            scene.snapshot.self_char_id,
            &scene.snapshot.party,
        ),
        _ if !in_interact_range(&target, self_pos) => Some(format!("{name} is too far away.")),
        _ => None,
    };
    if let Some(line) = refusal {
        push_system_chat_line(&mut scene, line);
        return;
    }
    let command = match target.kind {
        EntityKind::Mob => AgentCommand::Engage {
            target_id: target.id,
        },
        _ => AgentCommand::Action {
            target_id: target.id,
            target_index: target.act_index,
            kind: ActionKind::Talk,
        },
    };
    if let Err(err) = cmd_tx.0.try_send(command) {
        push_system_chat_line(&mut scene, format!("Action dispatch dropped: {err}"));
    }
}

fn in_interact_range(target: &kuluu_snapshot::Entity, self_pos: kuluu_snapshot::Vec3) -> bool {
    let reach = kuluu_render::hud::action_model::NPC_INTERACT_YALMS;
    let dx = target.pos.x - self_pos.x;
    let dy = target.pos.y - self_pos.y;
    let dz = target.pos.z - self_pos.z;
    dx * dx + dy * dy + dz * dz <= reach * reach
}
