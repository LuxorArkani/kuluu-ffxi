//! The interface sounds: the menu cursor, confirm, cancel, the error beep, and
//! the two target sounds. Tier: client-only.
//!
//! The retail client plays each sound from a Sep resource of the global
//! resource file, which is DAT file 0
//! (research/XIClient/src/XIClient/source/Rendering/RenderManager.cpp
//! `InitializeGlobalResources(0)`). The resource names are the `UISOUND_`
//! constants of
//! research/XIClient/src/XIClient/source/Audio/AudioManager.cpp.

use std::collections::HashMap;

use bevy::prelude::*;
use ffxi_dat::chunk::ChunkNode;
use ffxi_dat::sep::Sep;

use crate::audio::{SfxEvent, SystemSfxTable};
use crate::scene::Target;

/// The DAT file that holds the global resources.
const GLOBAL_RESOURCE_FILE_ID: u32 = 0;

const CURSOR: [u8; 4] = *b"1000";
const CLICK: [u8; 4] = *b"2000";
const CANCEL: [u8; 4] = *b"3000";
const BEEP: [u8; 4] = *b"4000";
const OPEN_MAIN_WINDOW: [u8; 4] = *b"4100";
const TARGET: [u8; 4] = *b"9000";
const TARGET_CURSOR: [u8; 4] = *b"0100";

/// The two target sounds. `SystemSfxTable` has no field for them.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TargetSounds {
    /// The character had no target and takes one.
    pub acquire: Option<u32>,
    /// The character changes from one target to a different target.
    pub change: Option<u32>,
    loaded: bool,
}

fn collect_seps(node: &ChunkNode<'_>, out: &mut HashMap<[u8; 4], u32>) {
    for child in &node.children {
        if ffxi_dat::kind::ChunkKind::from_u8(child.chunk.kind)
            == Some(ffxi_dat::kind::ChunkKind::Sep)
        {
            if let Ok(sep) = Sep::parse(child.chunk.name, child.chunk.data) {
                out.insert(child.chunk.name, sep.se_id);
            }
        }
        collect_seps(child, out);
    }
}

/// A multi-character constant of the reference source can be in the file in the order of its
/// text or in the opposite order. The lookup tries the two orders.
fn find(seps: &HashMap<[u8; 4], u32>, name: [u8; 4]) -> Option<u32> {
    let mut reversed = name;
    reversed.reverse();
    seps.get(&name).or_else(|| seps.get(&reversed)).copied()
}

/// Reads the sound ids one time, when the DAT root is known.
pub fn load_ui_sounds_system(
    dat_root: Res<crate::dat_root::SharedDatRoot>,
    mut table: ResMut<SystemSfxTable>,
    mut targets: ResMut<TargetSounds>,
) {
    if targets.loaded {
        return;
    }
    let Some(root) = dat_root.get() else {
        return;
    };
    targets.loaded = true;
    let Some(bytes) = root
        .resolve(GLOBAL_RESOURCE_FILE_ID)
        .ok()
        .and_then(|loc| std::fs::read(loc.path_under(root)).ok())
    else {
        warn!("ui sounds: the global resource file was not read");
        return;
    };
    let tree = ffxi_dat::chunk::walk_tree(&bytes);
    let mut seps = HashMap::new();
    collect_seps(&tree, &mut seps);
    table.ui_menu_move = find(&seps, CURSOR);
    table.ui_menu_confirm = find(&seps, CLICK);
    table.ui_menu_cancel = find(&seps, CANCEL);
    table.ui_menu_open = find(&seps, OPEN_MAIN_WINDOW);
    table.ui_command_err = find(&seps, BEEP);
    targets.acquire = find(&seps, TARGET);
    targets.change = find(&seps, TARGET_CURSOR);
    info!(
        "ui sounds: {} sound resource(s); cursor {:?} click {:?} cancel {:?} open {:?} beep {:?} target {:?} target cursor {:?}",
        seps.len(),
        table.ui_menu_move,
        table.ui_menu_confirm,
        table.ui_menu_cancel,
        table.ui_menu_open,
        table.ui_command_err,
        targets.acquire,
        targets.change
    );
}

/// The target sounds, as research/XIClient/src/XIClient/source/UI/TkManager/CTkInputCtrl.cpp
/// plays them: one sound for a first target, and one sound for a change of target.
pub fn target_sound_system(
    target: Res<Target>,
    sounds: Res<TargetSounds>,
    mut previous: Local<Option<u32>>,
    mut writer: MessageWriter<SfxEvent>,
) {
    let now = target.id;
    if now == *previous {
        return;
    }
    let sound = match (*previous, now) {
        (None, Some(_)) => sounds.acquire,
        (Some(_), Some(_)) => sounds.change,
        (_, None) => None,
    };
    *previous = now;
    if let Some(se_id) = sound {
        writer.write(SfxEvent::new(se_id));
    }
}

/// The cursor sound, when the cursor of the open menu moves to a different row.
pub fn menu_cursor_sound_system(
    mode: Res<crate::InputMode>,
    table: Res<SystemSfxTable>,
    mut previous: Local<Option<(usize, usize)>>,
    mut writer: MessageWriter<SfxEvent>,
) {
    let now = match &*mode {
        crate::InputMode::Menu(stack) => stack
            .current()
            .map(|level| (stack.levels.len(), level.cursor)),
        _ => None,
    };
    let moved = matches!((*previous, now), (Some((was_depth, was)), Some((depth, at)))
        if was_depth == depth && was != at);
    *previous = now;
    if let (true, Some(se_id)) = (moved, table.ui_menu_move) {
        writer.write(SfxEvent::new(se_id));
    }
}
