//! The window with the key items of the player. Tier: client-only.

use std::collections::BTreeMap;

use bevy::prelude::*;
use ffxi_dat::menu_text::Log;
use kuluu_session::state::{AgentCommand, KEY_ITEMS_PER_TABLE};

use crate::options::WindowKey;
use crate::panel::{chars_in, paragraph, Asks, Game, Line, Pane, Panel, View, Width};
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 680.0;
const LIST_WIDTH_PX: f32 = 310.0;
const DETAIL_WIDTH_PX: f32 = 332.0;
const LINES: usize = 17;
const FIELD_CHARS: usize = 30;

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Search,
    Pick(u16),
    /// No key item is new after this.
    ReadAll,
}

#[derive(Resource, Debug, Default)]
pub struct KeyItemsUi {
    open: bool,
    search: String,
    picked: Option<u16>,
}

fn name_of(game: &Game, id: u16) -> String {
    ffxi_vocab::key_item_names::lookup(id)
        .map(str::to_string)
        .or_else(|| {
            let entry = game.texts.entry(Log::KeyItems, id)?;
            Some(entry.name.clone())
        })
        .unwrap_or_else(|| format!("Key item {id}"))
}

fn is_new(game: &Game, id: u16) -> bool {
    !game.snap().key_items_seen.contains(&id)
}

impl Panel for KeyItemsUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::KeyItems;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let wanted = self.search.trim().to_lowercase();
        let mut items: Vec<_> = game
            .snap()
            .key_items
            .iter()
            .map(|id| (name_of(game, *id), *id))
            .filter(|(name, _)| name.to_lowercase().contains(&wanted))
            .collect();
        items.sort();
        let mut lines: Vec<_> = items
            .iter()
            .map(|(name, id)| {
                Line::new()
                    .wide(name, palette::TEXT, Width::Rest)
                    .tinted(if is_new(game, *id) { "new" } else { "" }, palette::NOTICE)
                    .on_click(Act::Pick(*id))
                    .picked(self.picked == Some(*id))
            })
            .collect();
        if lines.is_empty() {
            lines.push(Line::note("There is none."));
        }
        let mut detail = Vec::new();
        if let Some(id) = self.picked {
            detail.push(Line::heading(name_of(game, id)));
            if let Some(entry) = game.texts.entry(Log::KeyItems, id) {
                let text = entry.lines.join("\n");
                detail.extend(paragraph(
                    text.trim(),
                    chars_in(DETAIL_WIDTH_PX),
                    palette::TEXT,
                ));
            }
        } else {
            detail.push(Line::note("Click a key item."));
        }
        let mut view = View::new("Key items");
        view.top = vec![Line::new()
            .field(
                Act::Search,
                &self.search,
                "Type a name",
                Width::Chars(FIELD_CHARS),
            )
            .button_if(
                game.snap().key_items.iter().any(|id| is_new(game, *id)),
                "I know them all",
                Act::ReadAll,
            )];
        view.panes = vec![
            Pane::new(LIST_WIDTH_PX, LINES, lines),
            Pane::new(DETAIL_WIDTH_PX, LINES, detail)
                .about(u64::from(self.picked.unwrap_or_default())),
        ];
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        let seen: Vec<u16> = match act {
            Act::Search => return,
            Act::Pick(id) => {
                self.picked = Some(id);
                vec![id]
            }
            Act::ReadAll => game.snap().key_items.clone(),
        };
        let mut tables: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
        for id in seen.into_iter().filter(|id| is_new(game, *id)) {
            let table = usize::from(id) / KEY_ITEMS_PER_TABLE;
            tables.entry(table as u16).or_default().push(id);
        }
        for (table_index, ids) in tables {
            asks.send(AgentCommand::MarkKeyItemsSeen { table_index, ids });
        }
    }

    fn typed(&mut self, _field: Act, text: String, _game: &Game, _asks: &mut Asks) {
        self.search = text;
    }
}
