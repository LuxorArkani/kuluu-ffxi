//! Window positions, kept between sessions in `windows.json` beside the other
//! settings files. Tier: client-only.

use std::collections::BTreeMap;
use std::path::PathBuf;

use bevy::prelude::*;
use kuluu_render::hud::window::{HudWindow, HudWindowName};
use kuluu_render::MousePointer;

const FILE_NAME: &str = "windows.json";

type Places = BTreeMap<String, [f32; 2]>;

fn default_path() -> Option<PathBuf> {
    kuluu_session::config_dir::config_file(FILE_NAME).ok()
}

/// A file that is absent or does not parse gives no places: each window then opens where its
/// screen puts it.
fn load() -> Places {
    let Some(path) = default_path() else {
        return Places::new();
    };
    std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Places>(&bytes).ok())
        .map(|places| {
            places
                .into_iter()
                .filter(|(_, at)| at.iter().all(|v| v.is_finite()))
                .collect()
        })
        .unwrap_or_default()
}

fn save(places: &Places) -> std::io::Result<()> {
    let Some(path) = default_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(places).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, &path)
}

#[derive(Resource, Default)]
struct WindowPlaces {
    places: Places,
    unsaved: bool,
}

/// A window that appears takes the place the player gave it in an earlier session.
fn restore_window_places(
    store: Res<WindowPlaces>,
    mut windows: Query<(&HudWindowName, &mut HudWindow, &mut Node), Added<HudWindow>>,
) {
    for (name, mut window, mut node) in &mut windows {
        if let Some([x, y]) = store.places.get(name.0).copied() {
            window.move_to(Vec2::new(x, y));
            node.left = Val::Px(x);
            node.top = Val::Px(y);
        }
    }
}

/// A moved window is written to the file when the button comes up, not on each frame of the drag.
fn record_window_places(
    pointer: Res<MousePointer>,
    mut store: ResMut<WindowPlaces>,
    windows: Query<(&HudWindowName, &HudWindow), Changed<HudWindow>>,
) {
    for (name, window) in &windows {
        let at = [window.offset.x, window.offset.y];
        if store.places.get(name.0) != Some(&at) {
            store.places.insert(name.0.to_string(), at);
            store.unsaved = true;
        }
    }
    if store.unsaved && !pointer.left {
        store.unsaved = false;
        if let Err(e) = save(&store.places) {
            tracing::warn!(error = %e, "window places save failed");
        }
    }
}

pub fn register(app: &mut App) {
    app.insert_resource(WindowPlaces {
        places: load(),
        unsaved: false,
    })
    .add_systems(
        Update,
        (restore_window_places, record_window_places).chain(),
    );
}
