//! The settings window: the options of this program. Tier: client-only.
//!
//! The options apply at once and the program keeps them. The options of the
//! picture and of the sound are the ones of the engine.

use bevy::prelude::*;
use kuluu::audio_store::AudioStore;
use kuluu::graphics_store::GraphicsStore;
use kuluu_render::audio::AudioMuteState;
use kuluu_render::graphics_settings::{graphics_rows, GraphicsField, GraphicsSettings, MenuRow};

use crate::options::{key_label, new_key, Options, Switch, WindowKey};
use crate::panel::{Asks, Game, Line, Pane, Panel, View, Width};
use crate::ui::palette;

const WIDTH_PX: f32 = 640.0;
const LIST_WIDTH_PX: f32 = 610.0;
const LIST_LINES: usize = 15;
const VALUE_CHARS: usize = 16;
const GRAPHICS_FILE: &str = "arkanum-graphics.json";
const AUDIO_FILE: &str = "arkanum-audio.json";
const PERCENT_FULL: f32 = 100.0;
const HINT: &str = "A change is there at once, and only for you.";
const KEY_HINT: &str = "Push the new key now. Escape stops.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Game,
    Keys,
    Sound,
    Picture,
}

impl Tab {
    const EACH: [Tab; 4] = [Tab::Game, Tab::Keys, Tab::Sound, Tab::Picture];

    fn label(self) -> &'static str {
        match self {
            Tab::Game => "Game",
            Tab::Keys => "Keys",
            Tab::Sound => "Sound",
            Tab::Picture => "Picture",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Tab(Tab),
    Switch(Switch),
    /// Wait for the new key of a window.
    Bind(WindowKey),
    Unbind(WindowKey),
    Music,
    Effects,
    Volume(i32),
    Picture(GraphicsField, i32),
    Least,
}

/// A change to a resource of the engine, which a window of the kit can not reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Music,
    Effects,
    Volume(i32),
    Picture(GraphicsField, i32),
    Least,
}

#[derive(Resource, Default)]
pub struct SettingsUi {
    open: bool,
    tab: Tab,
    binding: Option<WindowKey>,
    changes: Vec<Change>,
    audio: AudioMuteState,
    graphics: GraphicsSettings,
}

fn switch_line(options: &Options, switch: Switch) -> Line<Act> {
    let on = options.on(switch);
    Line::new()
        .wide(switch.label(), palette::TEXT, Width::Rest)
        .choice(if on { "On" } else { "Off" }, Act::Switch(switch), on)
        .tip(switch.tip())
}

impl SettingsUi {
    fn key_line(&self, options: &Options, window: WindowKey) -> Line<Act> {
        let waits = self.binding == Some(window);
        let key = options.key(window);
        let label = if waits { "..." } else { key_label(key) };
        Line::new()
            .wide(window.label(), palette::TEXT, Width::Rest)
            .button_if(key.is_some() && !waits, "Clear", Act::Unbind(window))
            .choice(label, Act::Bind(window), waits)
            .tip("Click the key to change it.")
    }

    fn sound_lines(&self) -> Vec<Line<Act>> {
        let on_off = |muted: bool| if muted { "Off" } else { "On" };
        let percent = self.audio.master_pct();
        vec![
            Line::new()
                .wide("Music", palette::TEXT, Width::Rest)
                .choice(on_off(self.audio.bgm), Act::Music, !self.audio.bgm),
            Line::new()
                .wide("Sound effects", palette::TEXT, Width::Rest)
                .choice(on_off(self.audio.sfx), Act::Effects, !self.audio.sfx),
            Line::new()
                .wide("Volume", palette::TEXT, Width::Rest)
                .bar(
                    percent as f32 / PERCENT_FULL,
                    palette::EDGE,
                    format!("{percent}%"),
                    Width::Chars(VALUE_CHARS),
                )
                .button("-", Act::Volume(-1))
                .button("+", Act::Volume(1)),
        ]
    }

    fn picture_lines(&self) -> Vec<Line<Act>> {
        graphics_rows(self.graphics.dlss_supported)
            .into_iter()
            .filter_map(|row| match row {
                MenuRow::Header(text) => Some(Line::heading(text)),
                MenuRow::Field(field) => Some(
                    Line::new()
                        .wide(row.label(), palette::TEXT, Width::Rest)
                        .number(self.graphics.value_label(field), palette::TEXT, VALUE_CHARS)
                        .button("<", Act::Picture(field, -1))
                        .button(">", Act::Picture(field, 1)),
                ),
                MenuRow::Action(_) => None,
            })
            .chain([Line::new()
                .wide("For a slow computer", palette::TEXT, Width::Rest)
                .button("Set each to its least", Act::Least)])
            .collect()
    }
}

impl Panel for SettingsUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Settings;
    const WIDTH: f32 = WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let options = &game.options;
        let lines = match self.tab {
            Tab::Game => Switch::EACH
                .iter()
                .map(|one| switch_line(options, *one))
                .collect(),
            Tab::Keys => WindowKey::EACH
                .iter()
                .map(|one| self.key_line(options, *one))
                .collect(),
            Tab::Sound => self.sound_lines(),
            Tab::Picture => self.picture_lines(),
        };
        let mut view = View::new("Settings");
        view.tabs = Tab::EACH
            .iter()
            .map(|tab| (tab.label().to_string(), Act::Tab(*tab), *tab == self.tab))
            .collect();
        view.panes = vec![Pane::new(LIST_WIDTH_PX, LIST_LINES, lines).about(self.tab as u64)];
        view.hint = if self.binding.is_some() {
            KEY_HINT
        } else {
            HINT
        }
        .to_string();
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        let mut options = game.options.clone();
        self.binding = None;
        options.rebinding = false;
        match act {
            Act::Tab(tab) => self.tab = tab,
            Act::Switch(switch) => options.set(switch, !options.on(switch)),
            Act::Bind(window) => {
                self.binding = Some(window);
                options.rebinding = true;
            }
            Act::Unbind(window) => options.set_key(window, None),
            Act::Music => self.changes.push(Change::Music),
            Act::Effects => self.changes.push(Change::Effects),
            Act::Volume(step) => self.changes.push(Change::Volume(step)),
            Act::Picture(field, step) => self.changes.push(Change::Picture(field, step)),
            Act::Least => self.changes.push(Change::Least),
        }
        asks.options = Some(options);
    }
}

/// Takes the new key of a window.
pub fn bind_key_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut ui: ResMut<SettingsUi>,
    mut options: ResMut<Options>,
) {
    let Some(window) = ui.binding else {
        return;
    };
    let key = new_key(&keys);
    if key.is_none() && !keys.just_pressed(KeyCode::Escape) && ui.open {
        return;
    }
    if key.is_some() {
        options.set_key(window, key);
    }
    options.rebinding = false;
    options.save();
    ui.binding = None;
}

#[derive(Resource)]
pub struct Stores {
    audio: Option<AudioStore>,
    graphics: Option<GraphicsStore>,
}

/// Gives the engine the sound and the picture that the player chose before.
pub fn load_engine_settings(app: &mut App) {
    let file = |name: &str| kuluu_session::config_dir::config_file(name).ok();
    let stores = Stores {
        audio: file(AUDIO_FILE).map(AudioStore::new),
        graphics: file(GRAPHICS_FILE).map(GraphicsStore::new),
    };
    if let Some(Ok(Some(audio))) = stores.audio.as_ref().map(AudioStore::load) {
        app.insert_resource(audio);
    }
    if let Some(Ok(Some(graphics))) = stores.graphics.as_ref().map(GraphicsStore::load) {
        app.insert_resource(graphics);
    }
    app.insert_resource(stores);
}

/// Gives the changes of the window to the engine, and the values of the engine to the window.
pub fn engine_settings_system(
    mut ui: ResMut<SettingsUi>,
    mut audio: ResMut<AudioMuteState>,
    mut graphics: ResMut<GraphicsSettings>,
    stores: Res<Stores>,
) {
    for change in std::mem::take(&mut ui.bypass_change_detection().changes) {
        match change {
            Change::Music => audio.bgm = !audio.bgm,
            Change::Effects => audio.sfx = !audio.sfx,
            Change::Volume(step) => audio.cycle_master(step),
            Change::Picture(field, step) => graphics.cycle(field, step),
            Change::Least => graphics.reset_to_minimum(),
        }
        let saved = match change {
            Change::Picture(..) | Change::Least => {
                stores.graphics.as_ref().map(|store| store.save(&graphics))
            }
            _ => stores.audio.as_ref().map(|store| store.save(&audio)),
        };
        if let Some(Err(error)) = saved {
            tracing::warn!(%error, "the settings were not saved");
        }
    }
    let ui = ui.bypass_change_detection();
    if ui.open {
        ui.audio = *audio;
        ui.graphics = graphics.clone();
    }
}
