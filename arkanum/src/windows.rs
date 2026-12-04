//! The list of all the windows, each with its key. Tier: client-only.

use bevy::prelude::*;

use crate::options::{key_label, WindowKey};
use crate::panel::{Asks, Game, Line, Pane, Panel, View, Width};
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 330.0;
const LIST_WIDTH_PX: f32 = 300.0;

#[derive(Resource, Debug, Default)]
pub struct WindowsUi {
    open: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Open(WindowKey),
}

impl Panel for WindowsUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Windows;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let lines: Vec<_> = WindowKey::EACH
            .into_iter()
            .filter(|window| *window != WindowKey::Windows)
            .map(|window| {
                let key = game.options.key(window);
                let label = key.map_or("", |key| key_label(Some(key)));
                Line::new()
                    .wide(window.label(), palette::TEXT, Width::Rest)
                    .tinted(label, palette::MUTED)
                    .on_click(Act::Open(window))
            })
            .collect();
        let mut view = View::new("Windows");
        view.panes = vec![Pane::new(LIST_WIDTH_PX, lines.len(), lines)];
        view.hint = "You can change the keys in the settings.".to_string();
        view
    }

    fn act(&mut self, act: Act, _game: &Game, asks: &mut Asks) {
        match act {
            Act::Open(window) => {
                asks.open = Some(window);
                self.open = false;
            }
        }
    }
}
