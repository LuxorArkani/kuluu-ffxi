//! The window with the places that the player can go to. Tier: enhanced.

use bevy::prelude::*;
use ffxi_vocab::gil::group_digits;
use kuluu_render::hud::delivery::current_gil;
use kuluu_session::companion::CompanionRequest;

use crate::library::Row;
use crate::map::area_name;
use crate::options::WindowKey;
use crate::panel::{Asks, Game, Line, Pane, Panel, View, Width};
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 620.0;
const LIST_WIDTH_PX: f32 = 590.0;
const LINES: usize = 16;
const FIELD_CHARS: usize = 30;
const PLACE_CHARS: usize = 8;
const FEE_CHARS: usize = 11;
const AGAIN_SECS: f64 = 5.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Tab {
    #[default]
    Homes,
    Outposts,
}

impl Tab {
    const EACH: [(Tab, &'static str); 2] =
        [(Tab::Homes, "Home points"), (Tab::Outposts, "Outposts")];

    /// The word of the server for this kind of place.
    fn word(self) -> &'static str {
        match self {
            Tab::Homes => "home",
            Tab::Outposts => "outpost",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Open(Tab),
    Search,
    Go(u32),
}

#[derive(Resource, Debug, Default)]
pub struct TravelUi {
    open: bool,
    tab: Tab,
    search: String,
    ask_at: f64,
    /// The zone in which the window opened. It closes after the travel.
    zone: u64,
}

impl TravelUi {
    fn place_line(&self, game: &Game, row: &Row, can_go: bool) -> Line<Act> {
        let zone = row.id(2) as u16;
        let place = game
            .grid_place(zone, row.number(3), row.number(4))
            .unwrap_or_default();
        let (fee, cause) = (row.id(5), row.text(6));
        let poor = fee > current_gil(game.snap());
        let fee_tint = if poor { palette::ENEMY } else { palette::MUTED };
        let fee = if fee == 0 {
            "free".to_string()
        } else {
            format!("{} gil", group_digits(fee))
        };
        let line = Line::new()
            .wide(area_name(Some(zone)), palette::TEXT, Width::Rest)
            .wide(place, palette::NOTICE, Width::Chars(PLACE_CHARS))
            .number(fee, fee_tint, FEE_CHARS);
        if !cause.is_empty() {
            return line.tinted(cause, palette::ENEMY);
        }
        line.button_if(can_go && !poor, "Go", Act::Go(row.id(1)))
    }
}

impl Panel for TravelUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Travel;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.ask_at = 0.0;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let mut view = View::new("Travel");
        view.tabs = Tab::EACH
            .iter()
            .map(|(tab, label)| (label.to_string(), Act::Open(*tab), *tab == self.tab))
            .collect();
        view.top = vec![Line::new().field(
            Act::Search,
            &self.search,
            "Type the name of an area",
            Width::Chars(FIELD_CHARS),
        )];
        let Some(document) = game.library.get("travel") else {
            view.top = vec![Line::note(if game.library.known {
                "The server looks for the places."
            } else {
                "This server does not have this window."
            })];
            return view;
        };
        let cause = document.head.text(1);
        if !cause.is_empty() {
            view.top.push(Line::new().tinted(cause, palette::ENEMY));
        }
        let wanted = self.search.trim().to_lowercase();
        let mut rows: Vec<_> = document
            .rows
            .iter()
            .filter(|row| row.text(0) == self.tab.word())
            .map(|row| (area_name(Some(row.id(2) as u16)), row))
            .filter(|(name, _)| name.to_lowercase().contains(&wanted))
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.id(1).cmp(&b.1.id(1))));
        let mut lines: Vec<_> = rows
            .iter()
            .map(|(_, row)| self.place_line(game, row, cause.is_empty()))
            .collect();
        if lines.is_empty() {
            lines.push(Line::note("You did not find such a place."));
        }
        view.panes = vec![Pane::new(LIST_WIDTH_PX, LINES, lines).about(self.tab as u64)];
        view.hint = match self.tab {
            Tab::Homes => "Touch a home point crystal to add it. All your characters get it.",
            Tab::Outposts => "Give supplies to an outpost to add it. All your characters get it.",
        }
        .to_string();
        view
    }

    fn act(&mut self, act: Act, _game: &Game, asks: &mut Asks) {
        match act {
            Act::Open(tab) => self.tab = tab,
            Act::Search => {}
            Act::Go(number) => asks.server(CompanionRequest::Line {
                text: format!("go {} {number}", self.tab.word()),
            }),
        }
    }

    fn typed(&mut self, _field: Act, text: String, _game: &Game, _asks: &mut Asks) {
        self.search = text;
    }

    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        let zone = game.snap().zone_generation;
        if self.zone != zone {
            self.zone = zone;
            self.open = false;
        }
        if self.open && game.now() >= self.ask_at {
            self.ask_at = game.now() + AGAIN_SECS;
            asks.server(CompanionRequest::Line {
                text: "travel".to_string(),
            });
        }
    }
}
