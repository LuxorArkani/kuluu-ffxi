//! The window with the bags of all the characters of the account. Tier: enhanced.
//!
//! The player finds an item by its name, with no thought of who has it, and puts it in another bag
//! or gives it to another character. That character can be in the world or not.

use bevy::prelude::*;
use ffxi_vocab::gil::group_digits;
use kuluu_session::companion::CompanionRequest;

use crate::library::Row;
use crate::options::WindowKey;
use crate::panel::{chars_in, paragraph, Asks, Game, Line, Pane, Panel, View, Width};
use crate::texts::item_name;
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 1000.0;
const OWNERS_WIDTH_PX: f32 = 205.0;
const ITEMS_WIDTH_PX: f32 = 415.0;
const DETAIL_WIDTH_PX: f32 = 334.0;
const LINES: usize = 17;
const FIELD_CHARS: usize = 30;
const COUNT_CHARS: usize = 4;
const PLACE_CHARS: usize = 17;
/// The program asks for the bags again after this time while the window is open.
const AGAIN_SECS: f64 = 15.0;
const ALL: u32 = 0;
const ONE: u32 = 1;

const INVENTORY: u8 = 0;
const SAFE: u8 = 1;
/// A wardrobe is only for equipment.
const FIRST_WARDROBE: u8 = 8;
const BAGS: [(u8, &str); 10] = [
    (INVENTORY, "Inventory"),
    (SAFE, "Safe"),
    (4, "Locker"),
    (5, "Satchel"),
    (6, "Sack"),
    (7, "Case"),
    (8, "Wardrobe"),
    (10, "Wardrobe 2"),
    (11, "Wardrobe 3"),
    (12, "Wardrobe 4"),
];

fn bag_name(bag: u8) -> &'static str {
    BAGS.iter()
        .find(|(id, _)| *id == bag)
        .map_or("Other bag", |(_, name)| name)
}

/// An item of a character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    owner: u32,
    bag: u8,
    slot: u8,
    item_no: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Shows the items of one bag, of one character or of all of them.
    Show(Option<u32>, Option<u8>),
    Search,
    Pick(Place),
    /// Gets an item to the inventory of the player, or puts it away.
    Swap(Place),
    Quantity(u32),
    Put(u32, u8),
}

#[derive(Resource, Debug, Default)]
pub struct StorageUi {
    open: bool,
    owner: Option<u32>,
    bag: Option<u8>,
    search: String,
    item: Option<Place>,
    one: bool,
    ask_at: f64,
    /// The list of characters that the program asked the bags for.
    asked: u32,
}

struct Owner {
    id: u32,
    name: String,
    gil: u32,
}

struct Stored {
    place: Place,
    name: String,
    quantity: i64,
    worn: bool,
    signature: String,
}

fn owners(game: &Game) -> Vec<Owner> {
    let rows = game.library.get("bags").map_or(&[][..], |bags| &bags.rows);
    let mut owners: Vec<_> = rows
        .iter()
        .map(|row| Owner {
            id: row.id(0),
            name: row.text(1).to_string(),
            gil: row.id(5),
        })
        .collect();
    owners.sort_by_key(|owner| Some(owner.id) != game.snap().self_char_id);
    owners
}

fn rows_of<'a>(game: &'a Game, owner: u32) -> &'a [Row] {
    game.library
        .get(&format!("bag{owner}"))
        .map_or(&[][..], |bag| &bag.rows)
}

fn read_item(owner: u32, row: &Row) -> Option<Stored> {
    (row.text(0) == "item").then(|| {
        let item_no = row.whole(3) as u16;
        Stored {
            place: Place {
                owner,
                bag: row.whole(1) as u8,
                slot: row.whole(2) as u8,
                item_no,
            },
            name: item_name(item_no),
            quantity: row.whole(4),
            worn: row.yes(5),
            signature: row.text(6).to_string(),
        }
    })
}

/// The bags that a character has, each with its number of items and its size.
fn bags_of(game: &Game, owner: u32) -> Vec<(u8, usize, i64)> {
    let rows = rows_of(game, owner);
    rows.iter()
        .filter(|row| row.text(0) == "bag")
        .map(|bag| {
            let used = rows
                .iter()
                .filter(|row| row.text(0) == "item" && row.text(1) == bag.text(1))
                .count();
            (bag.whole(1) as u8, used, bag.whole(2))
        })
        .collect()
}

impl StorageUi {
    fn items(&self, game: &Game, owners: &[Owner]) -> Vec<Stored> {
        let wanted = self.search.trim().to_lowercase();
        let mut items: Vec<_> = owners
            .iter()
            .filter(|owner| self.owner.is_none_or(|id| id == owner.id))
            .flat_map(|owner| {
                rows_of(game, owner.id)
                    .iter()
                    .filter_map(|row| read_item(owner.id, row))
            })
            .filter(|item| self.bag.is_none_or(|bag| bag == item.place.bag))
            .filter(|item| item.name.to_lowercase().contains(&wanted))
            .collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        items
    }

    fn picked(&self, game: &Game) -> Option<Stored> {
        let place = self.item?;
        rows_of(game, place.owner)
            .iter()
            .filter_map(|row| read_item(place.owner, row))
            .find(|item| item.place == place)
    }

    fn owner_lines(&self, game: &Game, owners: &[Owner]) -> Vec<Line<Act>> {
        let mut lines = vec![Line::new()
            .text("All characters")
            .on_click(Act::Show(None, None))
            .picked(self.owner.is_none())];
        for owner in owners {
            lines.push(
                Line::new()
                    .wide(&owner.name, palette::NOTICE, Width::Rest)
                    .tinted(format!("{} gil", group_digits(owner.gil)), palette::MUTED)
                    .on_click(Act::Show(Some(owner.id), None))
                    .picked(self.owner == Some(owner.id) && self.bag.is_none()),
            );
            for (bag, used, size) in bags_of(game, owner.id) {
                let tint = if used as i64 >= size {
                    palette::ENEMY
                } else {
                    palette::MUTED
                };
                lines.push(
                    Line::new()
                        .wide(format!("  {}", bag_name(bag)), palette::TEXT, Width::Rest)
                        .tinted(format!("{used}/{size}"), tint)
                        .on_click(Act::Show(Some(owner.id), Some(bag)))
                        .picked(self.owner == Some(owner.id) && self.bag == Some(bag)),
                );
            }
        }
        lines
    }

    fn detail_lines(&self, game: &Game, owners: &[Owner]) -> Vec<Line<Act>> {
        let Some(item) = self.picked(game) else {
            return vec![Line::note("Click an item.")];
        };
        let chars = chars_in(DETAIL_WIDTH_PX);
        let (name, rows) = game.item_text(item.place.item_no);
        let mut lines = vec![Line::new()
            .item(item.place.item_no)
            .tinted(name, palette::NOTICE)];
        for row in rows {
            lines.extend(paragraph(&row, chars, palette::TEXT));
        }
        if !item.signature.is_empty() {
            lines.push(Line::note(format!("Made by {}", item.signature)));
        }
        if item.worn {
            lines.push(Line::note("The character wears it."));
            return lines;
        }
        if item.quantity > 1 {
            lines.push(
                Line::new()
                    .tinted("Move", palette::MUTED)
                    .choice(
                        format!("All {}", item.quantity),
                        Act::Quantity(ALL),
                        !self.one,
                    )
                    .choice("One", Act::Quantity(ONE), self.one),
            );
        }
        let worn = game.texts.is_worn(item.place.item_no);
        for owner in owners {
            lines.push(Line::note(format!("To {}", owner.name)));
            let bags: Vec<_> = bags_of(game, owner.id)
                .into_iter()
                .filter(|(bag, ..)| (owner.id, *bag) != (item.place.owner, item.place.bag))
                .filter(|(bag, ..)| worn || *bag < FIRST_WARDROBE)
                .collect();
            for pair in bags.chunks(3) {
                let mut line = Line::new();
                for (bag, ..) in pair {
                    line = line.button(bag_name(*bag), Act::Put(owner.id, *bag));
                }
                lines.push(line);
            }
        }
        lines
    }

    fn send(&self, from: Place, to: u32, bag: u8, quantity: u32, asks: &mut Asks) {
        let Place {
            owner,
            bag: from_bag,
            slot,
            ..
        } = from;
        asks.server(CompanionRequest::Line {
            text: format!("send {owner} {from_bag} {slot} {quantity} {to} {bag}"),
        });
    }
}

impl Panel for StorageUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Storage;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.ask_at = 0.0;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let mut view = View::new("All bags");
        let owners = owners(game);
        if owners.is_empty() {
            view.top = vec![Line::note(if game.library.known {
                "The server looks in the bags."
            } else {
                "This server does not have this window."
            })];
            return view;
        }
        view.top = vec![Line::new().field(
            Act::Search,
            &self.search,
            "Type the name of an item",
            Width::Chars(FIELD_CHARS),
        )];
        let items = self.items(game, &owners);
        let mut lines: Vec<_> = items
            .iter()
            .map(|item| {
                let owner = owners.iter().find(|owner| owner.id == item.place.owner);
                let place = match (self.owner, self.bag) {
                    (Some(_), Some(_)) => String::new(),
                    (Some(_), None) => bag_name(item.place.bag).to_string(),
                    _ => format!(
                        "{}, {}",
                        owner.map_or("", |owner| owner.name.as_str()),
                        bag_name(item.place.bag)
                    ),
                };
                let place = if item.worn {
                    format!("{place} (worn)")
                } else {
                    place
                };
                let count = if item.quantity > 1 {
                    item.quantity.to_string()
                } else {
                    String::new()
                };
                Line::new()
                    .item(item.place.item_no)
                    .wide(&item.name, palette::TEXT, Width::Rest)
                    .number(count, palette::NOTICE, COUNT_CHARS)
                    .wide(place, palette::MUTED, Width::Chars(PLACE_CHARS))
                    .on_click(Act::Pick(item.place))
                    .on_right(Act::Swap(item.place))
                    .picked(self.item == Some(item.place))
                    .tip(
                        if Some(item.place.owner) == game.snap().self_char_id
                            && item.place.bag == INVENTORY
                        {
                            "Right click: put it in your safe."
                        } else {
                            "Right click: get it to your inventory."
                        },
                    )
            })
            .collect();
        if lines.is_empty() {
            lines.push(Line::note("There is no such item."));
        }
        let subject = u64::from(self.owner.unwrap_or_default()) << 8
            | u64::from(self.bag.map_or(u8::MAX, |bag| bag));
        view.panes = vec![
            Pane::new(OWNERS_WIDTH_PX, LINES, self.owner_lines(game, &owners)),
            Pane::new(ITEMS_WIDTH_PX, LINES, lines).about(subject),
            Pane::new(DETAIL_WIDTH_PX, LINES, self.detail_lines(game, &owners))
                .about(self.item.map_or(0, |item| u64::from(item.item_no))),
        ];
        view.hint =
            "You can also use the bags of characters that are not in the world.".to_string();
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        match act {
            Act::Show(owner, bag) => {
                self.owner = owner;
                self.bag = bag;
            }
            Act::Search => {}
            Act::Pick(place) => {
                if self.item != Some(place) {
                    self.one = false;
                }
                self.item = Some(place);
            }
            Act::Swap(place) => {
                if let Some(own) = game.snap().self_char_id {
                    let away = place.owner == own && place.bag == INVENTORY;
                    let bag = if away { SAFE } else { INVENTORY };
                    self.send(place, own, bag, ALL, asks);
                }
            }
            Act::Quantity(quantity) => self.one = quantity == ONE,
            Act::Put(to, bag) => {
                if let Some(place) = self.item {
                    let quantity = if self.one { ONE } else { ALL };
                    self.send(place, to, bag, quantity, asks);
                }
            }
        }
    }

    fn typed(&mut self, _field: Act, text: String, _game: &Game, _asks: &mut Asks) {
        self.search = text;
    }

    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        if !self.open {
            return;
        }
        if game.now() >= self.ask_at {
            self.ask_at = game.now() + AGAIN_SECS;
            asks.server(CompanionRequest::Line {
                text: "bags".to_string(),
            });
        }
        let number = game.library.number("bags");
        if number != self.asked {
            self.asked = number;
            for owner in owners(game) {
                asks.server(CompanionRequest::Line {
                    text: format!("bag {}", owner.id),
                });
            }
        }
    }
}
