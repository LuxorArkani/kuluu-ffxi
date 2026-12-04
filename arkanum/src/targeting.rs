//! Targeting with the mouse and the keyboard. Tier: client-only.
//!
//! The rules are in `INTERACTION-RULES.md`: a left click targets, a right click
//! or a double left click targets and acts, Tab goes through the enemies in
//! front from the nearest, and Escape clears the target. Each command that this
//! module sends is one that the engine already sends.

use bevy::prelude::*;
use kuluu::view_native::engage;
use kuluu::view_native::input::CommandTx;
use kuluu_render::camera::{heading_for_yaw, ChaseCamera};
use kuluu_render::hud::action_model::NPC_INTERACT_YALMS;
use kuluu_render::mouse::HudDragCapture;
use kuluu_render::picking::HoveredEntity;
use kuluu_render::{MousePointer, SceneState, Target};
use kuluu_session::state::{ActionKind, AgentCommand};
use kuluu_snapshot::{Entity, EntityKind, ReactorGoal, SceneSnapshot};

use crate::menu::GameMenu;
use crate::movement::heading_to_forward;
use crate::options::{Options, Switch};
use crate::party::PlayerMenu;
use crate::ui::{PointerOnUi, TextFocus};

/// Tab does not select an entity that is farther than this.
const TAB_RANGE_YALMS: f32 = 50.0;
/// "In front" is not more than 60 degrees to each side of the direction of the camera. This is the
/// cosine of that angle.
const TAB_CONE_COSINE: f32 = 0.5;
/// Two left clicks on one entity in this time are a double click.
const DOUBLE_CLICK_SECS: f64 = 0.4;
/// A notice stays on the screen for this time.
const NOTICE_SECS: f64 = 3.0;
/// After a swap of control, the program waits this long for the fight of the new character.
const SWAP_ADOPT_SECS: f64 = 5.0;

/// The next enemy is not farther than this, so that the character has it in reach soon.
const NEXT_ENEMY_YALMS: f32 = 20.0;
/// An enemy that attacks a character is not farther from it than this.
const MELEE_YALMS: f32 = 6.0;
/// The program looks for the next enemy for this long after a kill.
const NEXT_ENEMY_SECS: f64 = 2.0;

/// A short line for the player, such as the reason that an action did not start.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Notice {
    pub text: String,
    pub until: f64,
}

impl Notice {
    pub(crate) fn show(&mut self, text: String, now: f64) {
        self.text = text;
        self.until = now + NOTICE_SECS;
    }
}

#[derive(Default)]
pub struct ClickState {
    /// The two buttons were down together in this press. That is a run, not a click.
    chord: bool,
    last_left: Option<(u32, f64)>,
}

pub fn distance(a: kuluu_snapshot::Vec3, b: kuluu_snapshot::Vec3) -> f32 {
    let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

pub fn engaged(snap: &SceneSnapshot) -> Option<u32> {
    match snap.current_goal {
        Some(ReactorGoal::Engaged { target_id, .. })
        | Some(ReactorGoal::Engaging { target_id, .. }) => Some(target_id),
        _ => None,
    }
}

/// The command for the default action on the entity, or the reason that there is none.
fn default_action(snap: &SceneSnapshot, entity: &Entity) -> Result<Option<AgentCommand>, String> {
    let self_pos = snap.self_pos.pos;
    match entity.kind {
        // A player has a menu, not a default action.
        EntityKind::Pc => Ok(None),
        EntityKind::Mob => {
            match engage::rejection_line(entity, self_pos, snap.self_char_id, &snap.party) {
                Some(line) => Err(line),
                None => Ok(Some(AgentCommand::Engage {
                    target_id: entity.id,
                })),
            }
        }
        _ if distance(entity.pos, self_pos) > NPC_INTERACT_YALMS => Err(format!(
            "{} is too far away.",
            entity.name.as_deref().unwrap_or("Your target")
        )),
        _ => Ok(Some(AgentCommand::Action {
            target_id: entity.id,
            target_index: entity.act_index,
            kind: ActionKind::Talk,
        })),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn click_system(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    hovered: Res<HoveredEntity>,
    on_ui: Res<PointerOnUi>,
    capture: Res<HudDragCapture>,
    time: Res<Time<Real>>,
    scene: Res<SceneState>,
    cmd_tx: Option<Res<CommandTx>>,
    mut target: ResMut<Target>,
    mut notice: ResMut<Notice>,
    mut player_menu: ResMut<PlayerMenu>,
    mut state: Local<ClickState>,
) {
    let left_held = buttons.pressed(MouseButton::Left);
    let right_held = buttons.pressed(MouseButton::Right);
    if left_held && right_held {
        state.chord = true;
    }
    let chord = state.chord;
    if !left_held && !right_held {
        state.chord = false;
    }
    if chord || on_ui.0 || capture.0 {
        return;
    }
    let left_click = buttons.just_released(MouseButton::Left)
        && !pointer.left_dragged
        && !pointer.left_drag_ended;
    let right_click = buttons.just_released(MouseButton::Right)
        && !pointer.right_dragged
        && !pointer.right_drag_ended;
    if !left_click && !right_click {
        return;
    }
    // A click on the ground does nothing. Escape clears the target.
    let Some(id) = hovered.id else {
        return;
    };
    let snap = &scene.snapshot;
    let Some(entity) = snap.entities.iter().find(|e| e.id == id) else {
        return;
    };
    if !entity.is_targetable() {
        return;
    }
    let now = time.elapsed_secs_f64();
    let double = left_click
        && state
            .last_left
            .is_some_and(|(last, at)| last == id && now - at <= DOUBLE_CLICK_SECS);
    state.last_left = if left_click && !double {
        Some((id, now))
    } else {
        None
    };
    if target.id != Some(id) {
        target.id = Some(id);
    }
    if !right_click && !double {
        return;
    }
    if entity.kind == EntityKind::Pc {
        player_menu.request = Some(id);
        return;
    }
    match default_action(snap, entity) {
        Ok(Some(command)) => {
            if let Some(cmd_tx) = cmd_tx {
                let _ = cmd_tx.0.try_send(command);
            }
        }
        Ok(None) => {}
        Err(line) => notice.show(line, now),
    }
}

/// The entities that Tab goes through, from the nearest. The list has the enemies in front. When
/// there is no enemy in front, it has the NPCs, the doors and the players in
/// front.
fn tab_candidates(snap: &SceneSnapshot, forward: (f32, f32)) -> Vec<u32> {
    let self_pos = snap.self_pos.pos;
    let in_front = |e: &&Entity| {
        let (dx, dy) = (e.pos.x - self_pos.x, e.pos.y - self_pos.y);
        let ahead = dx * forward.0 + dy * forward.1;
        ahead > (dx * dx + dy * dy).sqrt() * TAB_CONE_COSINE
            && Some(e.id) != snap.self_char_id
            && e.is_cycle_candidate()
            && distance(e.pos, self_pos) <= TAB_RANGE_YALMS
    };
    let nearest_first = |kinds: &[EntityKind]| {
        let mut found: Vec<(u32, f32)> = snap
            .entities
            .iter()
            .filter(|e| kinds.contains(&e.kind))
            .filter(in_front)
            .map(|e| (e.id, distance(e.pos, self_pos)))
            .collect();
        found.sort_by(|a, b| a.1.total_cmp(&b.1));
        found.into_iter().map(|(id, _)| id).collect::<Vec<_>>()
    };
    let enemies = nearest_first(&[EntityKind::Mob]);
    if !enemies.is_empty() {
        return enemies;
    }
    nearest_first(&[EntityKind::Npc, EntityKind::Pc, EntityKind::Other])
}

/// The entity after the current one in the list, or before it. The list starts again at its end.
fn tab_step(candidates: &[u32], current: Option<u32>, back: bool) -> Option<u32> {
    let count = candidates.len();
    if count == 0 {
        return None;
    }
    let at = current.and_then(|id| candidates.iter().position(|c| *c == id));
    let next = match (at, back) {
        (None, false) => 0,
        (None, true) => count - 1,
        (Some(i), false) => (i + 1) % count,
        (Some(i), true) => (i + count - 1) % count,
    };
    Some(candidates[next])
}

pub fn tab_system(
    keys: Res<ButtonInput<KeyCode>>,
    scene: Res<SceneState>,
    chase: Option<Res<ChaseCamera>>,
    focus: Res<TextFocus>,
    mut target: ResMut<Target>,
) {
    if !focus.world_has_keys() || !keys.just_pressed(KeyCode::Tab) {
        return;
    }
    let Some(chase) = chase else {
        return;
    };
    let back = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let forward = heading_to_forward(heading_for_yaw(chase.yaw));
    let candidates = tab_candidates(&scene.snapshot, forward);
    if let Some(id) = tab_step(&candidates, target.id, back) {
        if target.id != Some(id) {
            target.id = Some(id);
        }
    }
}

/// Escape stops the attack when the character fights. If not, it clears the target. With no
/// target, it opens the game menu.
pub fn escape_system(
    keys: Res<ButtonInput<KeyCode>>,
    scene: Res<SceneState>,
    cmd_tx: Option<Res<CommandTx>>,
    focus: Res<TextFocus>,
    mut target: ResMut<Target>,
    mut menu: ResMut<GameMenu>,
) {
    if !focus.world_has_keys() || !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    let snap = &scene.snapshot;
    let fought = engaged(snap).and_then(|id| snap.entities.iter().find(|e| e.id == id));
    if let (Some(entity), Some(cmd_tx)) = (fought, cmd_tx) {
        let _ = cmd_tx.0.try_send(AgentCommand::Action {
            target_id: entity.id,
            target_index: entity.act_index,
            kind: ActionKind::AttackOff,
        });
        return;
    }
    if target.id.is_some() {
        target.id = None;
    } else {
        menu.open = true;
    }
}

/// The character that the player controls, and the wait for its fight after a swap.
#[derive(Default)]
pub struct SwapWatch {
    own: Option<u32>,
    /// The time until which the program takes the enemy of the new character as the target.
    adopt_until: Option<f64>,
}

/// After a change of control, the target becomes the enemy that the new character fights. With
/// no fight the target stays, so the player can act on it at once.
pub fn swap_target_system(
    scene: Res<SceneState>,
    time: Res<Time<Real>>,
    mut target: ResMut<Target>,
    mut watch: Local<SwapWatch>,
) {
    let snap = &scene.snapshot;
    let now = time.elapsed_secs_f64();
    if watch.own != snap.self_char_id {
        if watch.own.is_some() && snap.self_char_id.is_some() {
            if target.id == snap.self_char_id {
                target.id = None;
            }
            watch.adopt_until = Some(now + SWAP_ADOPT_SECS);
        }
        watch.own = snap.self_char_id;
    }
    let Some(until) = watch.adopt_until else {
        return;
    };
    if now > until {
        watch.adopt_until = None;
        return;
    }
    let Some(enemy) = engaged(snap) else {
        return;
    };
    if snap.entities.iter().any(|e| e.id == enemy) {
        target.id = Some(enemy);
        watch.adopt_until = None;
    }
}

/// The fight that ended, until the program found the next enemy.
#[derive(Default)]
pub struct FightWatch {
    fought: Option<u32>,
    ended: Option<(u32, f64)>,
}

/// An enemy that already fights the party: the party has the claim, or it attacks a member.
fn fights_party(snap: &SceneSnapshot, entity: &Entity) -> bool {
    if entity.kind != EntityKind::Mob || !entity.is_targetable() || entity.hp_pct == Some(0) {
        return false;
    }
    if engage::claimed_by_other(entity, snap.self_char_id, &snap.party) {
        return false;
    }
    // The server tells no target for an enemy. One that attacks and that nobody claimed attacks a
    // character next to it.
    let attacks = entity.animation == ffxi_proto::decode::animation::ATTACK
        && snap.entities.iter().any(|member| {
            snap.party.iter().any(|one| one.id == member.id)
                && distance(member.pos, entity.pos) <= MELEE_YALMS
        });
    attacks || engage::claimed_by_party(entity, snap.self_char_id, &snap.party)
}

fn next_enemy(snap: &SceneSnapshot, defeated: u32) -> Option<u32> {
    let self_pos = snap.self_pos.pos;
    snap.entities
        .iter()
        .filter(|entity| entity.id != defeated && fights_party(snap, entity))
        .map(|entity| (entity.id, distance(entity.pos, self_pos)))
        .filter(|(_, yalms)| *yalms <= NEXT_ENEMY_YALMS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// After the enemy is defeated, the character attacks the nearest enemy that already fights the
/// party. A fight that the player stopped has no next enemy.
pub fn next_enemy_system(
    scene: Res<SceneState>,
    options: Res<Options>,
    time: Res<Time<Real>>,
    cmd_tx: Option<Res<CommandTx>>,
    mut target: ResMut<Target>,
    mut watch: Local<FightWatch>,
) {
    let snap = &scene.snapshot;
    let now = time.elapsed_secs_f64();
    let fought = engaged(snap);
    if watch.fought != fought {
        watch.ended = match (watch.fought, fought) {
            (Some(enemy), None) => Some((enemy, now + NEXT_ENEMY_SECS)),
            _ => None,
        };
        watch.fought = fought;
    }
    let Some((enemy, until)) = watch.ended else {
        return;
    };
    let own_choice = target.id.is_some_and(|id| id != enemy);
    if now > until || own_choice || !options.on(Switch::NextEnemy) {
        watch.ended = None;
        return;
    }
    let defeated = snap
        .entities
        .iter()
        .find(|entity| entity.id == enemy)
        .is_none_or(|entity| entity.hp_pct == Some(0));
    if !defeated {
        return;
    }
    let (Some(next), Some(cmd_tx)) = (next_enemy(snap, enemy), cmd_tx) else {
        return;
    };
    watch.ended = None;
    target.id = Some(next);
    let _ = cmd_tx.0.try_send(AgentCommand::Engage { target_id: next });
}

/// The target goes when its entity leaves the zone or can not be a target.
pub fn drop_lost_target_system(scene: Res<SceneState>, mut target: ResMut<Target>) {
    let Some(id) = target.id else {
        return;
    };
    let kept = scene
        .snapshot
        .entities
        .iter()
        .any(|e| e.id == id && e.is_targetable());
    if !kept {
        target.id = None;
    }
}

/// Tells the server the new target of the player.
///
/// The server stops the attack of a character whose client says that it has no target. In this
/// program the attack stops only when the player says so, and a target can go for other reasons:
/// the entity left, or the player took control of a different character. Thus the program does
/// not tell the server that the target went.
pub fn tell_target_system(
    target: Res<Target>,
    scene: Res<SceneState>,
    cmd_tx: Option<Res<CommandTx>>,
) {
    if !target.is_changed() {
        return;
    }
    let (Some(id), Some(cmd_tx)) = (target.id, cmd_tx) else {
        return;
    };
    let Some(entity) = scene.snapshot.entities.iter().find(|e| e.id == id) else {
        return;
    };
    let _ = cmd_tx.0.try_send(AgentCommand::Action {
        target_id: id,
        target_index: entity.act_index,
        kind: ActionKind::ChangeTarget,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_goes_forward_and_back_and_starts_again_at_the_end() {
        let list = [10, 20, 30];
        assert_eq!(tab_step(&list, None, false), Some(10));
        assert_eq!(tab_step(&list, None, true), Some(30));
        assert_eq!(tab_step(&list, Some(10), false), Some(20));
        assert_eq!(tab_step(&list, Some(30), false), Some(10));
        assert_eq!(tab_step(&list, Some(10), true), Some(30));
        // A target that is not in the list starts the list.
        assert_eq!(tab_step(&list, Some(99), false), Some(10));
        assert_eq!(tab_step(&[], Some(10), false), None);
    }

    fn enemy(id: u32, x: f32) -> Entity {
        Entity {
            id,
            kind: EntityKind::Mob,
            name: Some("Enemy".to_string()),
            pos: kuluu_snapshot::Vec3 { x, y: 0.0, z: 0.0 },
            hp_pct: Some(100),
            act_index: 0,
            heading: 0,
            bt_target_id: 0,
            face_target: 0,
            claim_id: 0,
            speed: 0,
            speed_base: 0,
            look: None,
            animation: 0,
            animationsub: 0,
            mount: None,
            status: 0,
            char_flags: kuluu_snapshot::CharFlags::default(),
            monstrosity: false,
            name_vis: None,
        }
    }

    #[test]
    fn the_next_enemy_is_the_nearest_that_fights_the_party() {
        const OWN: u32 = 1;
        let mut snap = SceneSnapshot {
            self_char_id: Some(OWN),
            entities: vec![
                enemy(10, 1.0),
                enemy(11, 2.0),
                enemy(12, 5.0),
                enemy(13, 4.0),
            ],
            ..SceneSnapshot::default()
        };
        // An enemy at peace is not the next one, however near it is.
        assert_eq!(next_enemy(&snap, 10), None);
        snap.entities[2].claim_id = OWN;
        assert_eq!(next_enemy(&snap, 10), Some(12));
        snap.entities[3].claim_id = OWN;
        assert_eq!(next_enemy(&snap, 10), Some(13));
        snap.entities[3].hp_pct = Some(0);
        assert_eq!(next_enemy(&snap, 10), Some(12));
        snap.entities[2].claim_id = OWN + 1;
        assert_eq!(next_enemy(&snap, 10), None);
    }
}
