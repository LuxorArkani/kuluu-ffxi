//! The auction house: what is for sale and for how much, the buy orders, and the offers of the
//! player. Tier: enhanced.
//!
//! Each price is the real one. A buy order waits until somebody sells the item for its price, and
//! the server keeps the gil of the order in that time. The server side is `lua/market.lua`.

use bevy::prelude::*;
use ffxi_proto::map::container::LOC_INVENTORY;
use ffxi_vocab::gil::group_digits;
use ffxi_vocab::item_flags::{auctionable, stack_size};
use kuluu_render::hud::delivery::current_gil;
use kuluu_session::companion::CompanionRequest;
use kuluu_snapshot::{InventoryItem, SceneSnapshot};

use crate::library::Row;
use crate::options::WindowKey;
use crate::panel::{chars_in, paragraph, Asks, Game, Line, Pane, Panel, View, Width};
use crate::texts::item_name;
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 1060.0;
const GROUPS_WIDTH_PX: f32 = 165.0;
const ITEMS_WIDTH_PX: f32 = 455.0;
const DETAIL_WIDTH_PX: f32 = 394.0;
const OWN_WIDTH_PX: f32 = WINDOW_WIDTH_PX - 30.0;
const LINES: usize = 18;
const SEARCH_CHARS: usize = 30;
const PRICE_FIELD_CHARS: usize = 14;
const PRICE_CHARS: usize = 11;
const LEVEL_CHARS: usize = 5;
const COUNT_CHARS: usize = 4;
const NAME_CHARS: usize = 16;
const WORD_CHARS: usize = 8;
/// The width of the button that the other lines have.
const STOP_CHARS: usize = 6;
const TYPING_SECS: f64 = 0.4;
/// The program asks for the prices again after this time while the window is open.
const AGAIN_SECS: f64 = 20.0;
const MAX_PRICE: u32 = 999_999_999;
const COUNTS: [u32; 4] = [1, 3, 6, 12];
const MINUTE_SECS: i64 = 60;
const HOUR_SECS: i64 = 60 * MINUTE_SECS;
const DAY_SECS: i64 = 24 * HOUR_SECS;

/// A group of the list: its name and its categories, each with the number that the server has.
type Group = (&'static str, &'static [(u8, &'static str)]);

const GROUPS: [Group; 6] = [
    (
        "Weapons",
        &[
            (1, "Hand-to-hand"),
            (2, "Daggers"),
            (3, "Swords"),
            (4, "Great swords"),
            (5, "Axes"),
            (6, "Great axes"),
            (7, "Scythes"),
            (8, "Polearms"),
            (9, "Katana"),
            (10, "Great katana"),
            (11, "Clubs"),
            (12, "Staves"),
            (13, "Ranged"),
            (14, "Instruments"),
            (15, "Ammunition"),
            (62, "Grips"),
            (47, "Fishing gear"),
            (48, "Pet items"),
        ],
    ),
    (
        "Armor",
        &[
            (16, "Shields"),
            (17, "Head"),
            (18, "Body"),
            (19, "Hands"),
            (20, "Legs"),
            (21, "Feet"),
            (22, "Neck"),
            (23, "Waist"),
            (24, "Earrings"),
            (25, "Rings"),
            (26, "Back"),
        ],
    ),
    (
        "Scrolls",
        &[
            (28, "White magic"),
            (29, "Black magic"),
            (30, "Summoning"),
            (31, "Ninjutsu"),
            (32, "Songs"),
            (60, "Dice"),
        ],
    ),
    (
        "Food",
        &[
            (52, "Meat and eggs"),
            (53, "Seafood"),
            (54, "Vegetables"),
            (55, "Soups"),
            (56, "Bread and rice"),
            (57, "Sweets"),
            (58, "Drinks"),
            (59, "Ingredients"),
            (51, "Fish"),
        ],
    ),
    (
        "Materials",
        &[
            (38, "Smithing"),
            (39, "Goldsmithing"),
            (40, "Cloth"),
            (41, "Leather"),
            (42, "Bone"),
            (43, "Wood"),
            (44, "Alchemy"),
            (63, "Alchemy 2"),
        ],
    ),
    (
        "Other",
        &[
            (33, "Medicine"),
            (35, "Crystals"),
            (34, "Furniture"),
            (36, "Cards"),
            (37, "Cursed items"),
            (49, "Ninja tools"),
            (50, "Beast-made"),
            (61, "Automaton"),
            (46, "Other things"),
            (64, "Other things 2"),
            (65, "Other things 3"),
        ],
    ),
];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Tab {
    #[default]
    Buy,
    Sell,
    Own,
}

/// What the list of the Buy tab shows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Part {
    #[default]
    All,
    Group(usize),
    Category(usize, u8),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Open(Tab),
    Search,
    OnSale,
    CanWear,
    Show(Part),
    Pick(u16),
    /// An item of the inventory of the player, with its slot.
    PickOwn(u8, u16),
    Buy(u32),
    Price,
    /// Puts a price in the field.
    UsePrice(u32),
    Stack(bool),
    Count(u32),
    Order,
    Sell,
    /// Ends an offer or an order. The text is the word that the server has for it.
    Stop(&'static str, u32),
}

#[derive(Resource, Debug, Default)]
pub struct MarketUi {
    open: bool,
    tab: Tab,
    search: String,
    /// The list has also the items that nobody sells.
    all_items: bool,
    can_wear: bool,
    part: Part,
    item: Option<u16>,
    slot: u8,
    price: String,
    stack: bool,
    count: u32,
    list_at: Option<f64>,
    item_at: Option<f64>,
    own_at: Option<f64>,
    /// The last document of the own offers. A new one comes after each piece of work.
    own: u32,
    counters: u32,
}

fn gil(amount: u32) -> String {
    format!("{} gil", group_digits(amount))
}

fn time_since(secs: i64) -> String {
    match secs {
        ..MINUTE_SECS => "now".to_string(),
        ..HOUR_SECS => format!("{} min ago", secs / MINUTE_SECS),
        ..DAY_SECS => format!("{} h ago", secs / HOUR_SECS),
        _ => format!("{} days ago", secs / DAY_SECS),
    }
}

/// "12 Bee Pollen" for a stack.
fn goods(item: u16, stack: bool) -> String {
    if stack {
        format!("{} {}", stack_size(item), item_name(item))
    } else {
        item_name(item)
    }
}

/// The offers of one item with the same price and the same size.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Offer {
    id: u32,
    stack: bool,
    price: u32,
    own: bool,
    count: u32,
}

/// Puts the offers with the same price on one line. The own offers of the player stay apart.
fn offers(rows: &[Row], kind: &str) -> Vec<Offer> {
    let mut list: Vec<Offer> = Vec::new();
    for row in rows.iter().filter(|row| row.text(0) == kind) {
        let next = Offer {
            id: row.id(1),
            stack: row.yes(2),
            price: row.id(3),
            own: row.yes(4),
            count: 1,
        };
        match list.last_mut() {
            Some(last)
                if (last.stack, last.price, last.own) == (next.stack, next.price, next.own) =>
            {
                last.count += 1;
            }
            _ => list.push(next),
        }
    }
    list
}

/// The things of the inventory that a player can sell.
fn for_sale(snap: &SceneSnapshot) -> Vec<&InventoryItem> {
    let mut items: Vec<_> = snap
        .inventory_main()
        .iter()
        .filter(|item| item.index != 0 && !item.locked && auctionable(item.item_no))
        .collect();
    items.sort_by_cached_key(|item| item_name(item.item_no));
    items
}

impl MarketUi {
    fn line(asks: &mut Asks, text: String) {
        asks.server(CompanionRequest::Line {
            text: format!("market {text}"),
        });
    }

    fn categories(&self) -> String {
        match self.part {
            Part::All => "0".to_string(),
            Part::Group(group) => GROUPS[group]
                .1
                .iter()
                .map(|(category, _)| category.to_string())
                .collect::<Vec<_>>()
                .join(","),
            Part::Category(_, category) => category.to_string(),
        }
    }

    fn ask_list(&self, asks: &mut Asks) {
        let on_sale = u8::from(!self.all_items);
        let can_wear = u8::from(self.can_wear);
        let categories = self.categories();
        let name = self.search.trim();
        Self::line(
            asks,
            format!("find {on_sale} {can_wear} {categories} {name}"),
        );
    }

    fn price(&self) -> u32 {
        self.price.parse().unwrap_or(0).min(MAX_PRICE)
    }

    /// The rows about the picked item.
    fn rows<'a>(&self, game: &'a Game) -> Option<&'a [Row]> {
        game.library
            .get("marketitem")
            .filter(|document| Some(document.head.id(1)) == self.item.map(u32::from))
            .map(|document| document.rows.as_slice())
    }

    fn own_item<'a>(&self, snap: &'a SceneSnapshot) -> Option<&'a InventoryItem> {
        snap.inventory_main()
            .iter()
            .find(|item| item.index == self.slot && Some(item.item_no) == self.item)
    }

    fn pick(&mut self, item: u16) {
        self.item = Some(item);
        self.price.clear();
        self.count = 1;
        self.stack = false;
        self.item_at = Some(0.0);
    }

    fn group_lines(&self) -> Vec<Line<Act>> {
        let mut lines = vec![Line::new()
            .text("Everything")
            .on_click(Act::Show(Part::All))
            .picked(self.part == Part::All)];
        for (group, (name, categories)) in GROUPS.iter().enumerate() {
            lines.push(
                Line::new()
                    .tinted(*name, palette::NOTICE)
                    .on_click(Act::Show(Part::Group(group)))
                    .picked(self.part == Part::Group(group)),
            );
            let is_open = match self.part {
                Part::All => false,
                Part::Group(open) | Part::Category(open, _) => open == group,
            };
            if is_open {
                for (category, name) in *categories {
                    let part = Part::Category(group, *category);
                    lines.push(
                        Line::new()
                            .text(format!("  {name}"))
                            .on_click(Act::Show(part))
                            .picked(self.part == part),
                    );
                }
            }
        }
        lines
    }

    fn item_lines(&self, game: &Game) -> Vec<Line<Act>> {
        let Some(list) = game.library.get("market") else {
            return vec![Line::note(if game.library.known {
                "The server looks in the market."
            } else {
                "This server does not have this window."
            })];
        };
        let mut lines = vec![Line::new()
            .wide("", palette::MUTED, Width::Rest)
            .number("Level", palette::MUTED, LEVEL_CHARS)
            .number("One", palette::MUTED, PRICE_CHARS)
            .number("Stack", palette::MUTED, PRICE_CHARS)];
        let price = |count: i64, price: u32| match count {
            0 => String::new(),
            _ => group_digits(price),
        };
        for row in &list.rows {
            let item = row.whole(0) as u16;
            let level = match row.whole(3) {
                0 => String::new(),
                level => level.to_string(),
            };
            let sold = row.whole(4) + row.whole(6) > 0;
            let wanted = row.whole(8) + row.whole(10) > 0;
            let word = if wanted && !sold { "ordered" } else { "" };
            lines.push(
                Line::new()
                    .item(item)
                    .wide(item_name(item), palette::TEXT, Width::Rest)
                    .tinted(word, palette::MUTED)
                    .number(level, palette::MUTED, LEVEL_CHARS)
                    .number(price(row.whole(4), row.id(5)), palette::NOTICE, PRICE_CHARS)
                    .number(price(row.whole(6), row.id(7)), palette::NOTICE, PRICE_CHARS)
                    .on_click(Act::Pick(item))
                    .picked(self.item == Some(item)),
            );
        }
        let more = list.head.whole(3) - list.rows.len() as i64;
        if list.rows.is_empty() {
            lines = vec![Line::note(if self.all_items {
                "There is none."
            } else {
                "Nobody sells that now. Click \"All items\" to order one."
            })];
        } else if more > 0 {
            lines.push(Line::note(format!("And {more} more. Type a name.")));
        }
        lines
    }

    fn own_item_lines(&self, game: &Game) -> Vec<Line<Act>> {
        let lines: Vec<_> = for_sale(game.snap())
            .into_iter()
            .map(|item| {
                let count = if item.quantity > 1 {
                    item.quantity.to_string()
                } else {
                    String::new()
                };
                Line::new()
                    .item(item.item_no)
                    .wide(item_name(item.item_no), palette::TEXT, Width::Rest)
                    .number(count, palette::NOTICE, COUNT_CHARS)
                    .on_click(Act::PickOwn(item.index, item.item_no))
                    .picked(self.slot == item.index && self.item == Some(item.item_no))
            })
            .collect();
        if lines.is_empty() {
            return vec![Line::note("You have nothing that you can sell here.")];
        }
        lines
    }

    /// The price, the size and the number, for an offer or an order.
    fn form(&self, item: u16, most: u32) -> Vec<Line<Act>> {
        let size = u32::from(stack_size(item));
        let mut lines = Vec::new();
        if size > 1 {
            let mut line = Line::new().choice("One by one", Act::Stack(false), !self.stack);
            if most >= size {
                line = line.choice(format!("Stack of {size}"), Act::Stack(true), self.stack);
            }
            lines.push(line);
        }
        lines.push(
            Line::new()
                .field(
                    Act::Price,
                    &self.price,
                    "Price",
                    Width::Chars(PRICE_FIELD_CHARS),
                )
                .tinted("gil for each", palette::MUTED),
        );
        let unit = if self.stack { size } else { 1 };
        let counts: Vec<_> = COUNTS
            .into_iter()
            .filter(|count| *count == 1 || count * unit <= most)
            .collect();
        if counts.len() > 1 {
            lines.push(counts.iter().fold(
                Line::new().tinted("How many", palette::MUTED),
                |line, count| {
                    line.choice(count.to_string(), Act::Count(*count), self.count == *count)
                },
            ));
        }
        lines
    }

    fn detail_lines(&self, game: &Game) -> Vec<Line<Act>> {
        let snap = game.snap();
        let own = self.own_item(snap);
        let item = match (self.tab, self.item, own) {
            (Tab::Buy, Some(item), _) | (Tab::Sell, Some(item), Some(_)) => item,
            _ => return vec![Line::note("Click an item.")],
        };
        let chars = chars_in(DETAIL_WIDTH_PX);
        let (name, texts) = game.item_text(item);
        let mut lines = vec![Line::new().item(item).tinted(name, palette::NOTICE)];
        for text in texts {
            lines.extend(paragraph(&text, chars, palette::TEXT));
        }
        let Some(rows) = self.rows(game) else {
            return lines;
        };
        let sales = offers(rows, "sale");
        let orders = offers(rows, "order");
        let size = |offer: &Offer| {
            if offer.stack {
                format!("Stack of {}", stack_size(item))
            } else {
                "One".to_string()
            }
        };
        let money = current_gil(snap);
        if self.tab == Tab::Sell {
            let most = own.map_or(0, |item| item.quantity);
            lines.extend(self.form(item, most));
            let price = self.price();
            let best = orders
                .iter()
                .find(|order| order.stack == self.stack && !order.own);
            let low = sales.iter().find(|sale| sale.stack == self.stack);
            if let Some(best) = best {
                lines.push(
                    Line::new()
                        .wide("Somebody pays", palette::TEXT, Width::Rest)
                        .button(gil(best.price), Act::UsePrice(best.price)),
                );
            }
            if let Some(low) = low {
                lines.push(
                    Line::new()
                        .wide("The lowest offer is", palette::TEXT, Width::Rest)
                        .button(gil(low.price), Act::UsePrice(low.price)),
                );
                if low.price > 1 && !low.own {
                    lines.push(
                        Line::new()
                            .wide("1 gil less", palette::TEXT, Width::Rest)
                            .button(gil(low.price - 1), Act::UsePrice(low.price - 1)),
                    );
                }
            }
            if price > 0 {
                let now = best.is_some_and(|best| best.price >= price);
                let word = if now {
                    "Sell it now"
                } else {
                    "Put it for sale"
                };
                lines.push(Line::new().button(word, Act::Sell));
            }
        } else {
            lines.push(Line::heading("For sale"));
            for sale in &sales {
                let line = Line::new()
                    .wide(size(sale), palette::TEXT, Width::Rest)
                    .tinted(
                        if sale.count > 1 {
                            format!("{} of", sale.count)
                        } else {
                            String::new()
                        },
                        palette::MUTED,
                    )
                    .tinted(gil(sale.price), palette::NOTICE);
                lines.push(if sale.own {
                    line.tinted("yours", palette::MUTED)
                } else if money < sale.price {
                    line.tinted("too dear", palette::ENEMY)
                } else {
                    line.button("Buy", Act::Buy(sale.id))
                });
            }
            if sales.is_empty() {
                lines.push(Line::note("Nobody sells it now."));
            }
            lines.push(Line::heading("Order it"));
            lines.extend(self.form(item, u32::MAX));
            let all = self.price().saturating_mul(self.count);
            if all > money {
                lines.push(Line::new().tinted("You do not have the gil.", palette::ENEMY));
            } else if all > 0 {
                lines.push(Line::new().button(format!("Order for {}", gil(all)), Act::Order));
            }
        }
        if !orders.is_empty() {
            lines.push(Line::heading("Buyers"));
            for order in &orders {
                let line = Line::new()
                    .wide(size(order), palette::TEXT, Width::Rest)
                    .tinted(gil(order.price), palette::NOTICE);
                lines.push(if order.own {
                    line.tinted("yours", palette::MUTED)
                } else {
                    line
                });
            }
        }
        let past: Vec<_> = rows.iter().filter(|row| row.text(0) == "past").collect();
        if !past.is_empty() {
            lines.push(Line::heading("The last sales"));
        }
        for row in past {
            let word = if row.yes(2) { "Stack" } else { "One" };
            lines.push(
                Line::new()
                    .wide(word, palette::TEXT, Width::Rest)
                    .tinted(gil(row.id(3)), palette::NOTICE)
                    .tinted(time_since(row.whole(4)), palette::MUTED),
            );
        }
        lines
    }

    fn own_lines(&self, game: &Game) -> Vec<Line<Act>> {
        let rows = game
            .library
            .get("marketown")
            .map_or(&[][..], |own| &own.rows);
        let mut lines = Vec::new();
        for (kind, title, none) in [
            ("sale", "For sale", "You sell nothing now."),
            ("order", "Orders", "You have no orders."),
            ("past", "Sold", "You sold nothing."),
        ] {
            lines.push(Line::heading(title));
            let mut is_empty = true;
            for row in rows.iter().filter(|row| row.text(0) == kind) {
                is_empty = false;
                let item = row.whole(2) as u16;
                let line = Line::new()
                    .item(item)
                    .wide(goods(item, row.yes(3)), palette::TEXT, Width::Rest)
                    .number(gil(row.id(4)), palette::NOTICE, PRICE_CHARS + WORD_CHARS)
                    .number(time_since(row.whole(5)), palette::MUTED, NAME_CHARS)
                    .wide(row.text(6), palette::MUTED, Width::Chars(NAME_CHARS));
                lines.push(match kind {
                    "past" => line.wide("", palette::MUTED, Width::Chars(STOP_CHARS)),
                    _ => line.button("Stop", Act::Stop(kind, row.id(1))),
                });
            }
            if is_empty {
                lines.push(Line::note(none));
            }
        }
        lines
    }
}

impl Panel for MarketUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Market;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.count = self.count.max(1);
        self.list_at = Some(0.0);
        self.item_at = Some(0.0);
        self.own_at = Some(0.0);
    }

    fn view(&self, game: &Game) -> View<Act> {
        let mut view = View::new("Auction house");
        view.tabs = [
            (Tab::Buy, "Buy"),
            (Tab::Sell, "Sell"),
            (Tab::Own, "My offers"),
        ]
        .map(|(tab, name)| (name.to_string(), Act::Open(tab), tab == self.tab))
        .to_vec();
        let money = format!("You have {}.", gil(current_gil(game.snap())));
        let detail = || {
            Pane::new(DETAIL_WIDTH_PX, LINES, self.detail_lines(game))
                .about(self.item.map_or(0, u64::from))
        };
        match self.tab {
            Tab::Buy => {
                view.top = vec![Line::new()
                    .field(
                        Act::Search,
                        &self.search,
                        "Type the name of an item",
                        Width::Chars(SEARCH_CHARS),
                    )
                    .choice("All items", Act::OnSale, self.all_items)
                    .choice("I can wear it", Act::CanWear, self.can_wear)
                    .wide("", palette::MUTED, Width::Rest)
                    .tinted(money, palette::MUTED)];
                let subject = game.library.get("market").map_or(0, |list| list.head.id(3));
                view.panes = vec![
                    Pane::new(GROUPS_WIDTH_PX, LINES, self.group_lines()),
                    Pane::new(ITEMS_WIDTH_PX, LINES, self.item_lines(game)).about(subject.into()),
                    detail(),
                ];
                view.hint = "An order waits until somebody sells the item for your price. Stop it \
                             to get the gil back."
                    .to_string();
            }
            Tab::Sell => {
                view.top = vec![Line::new().tinted(money, palette::MUTED)];
                view.panes = vec![
                    Pane::new(
                        GROUPS_WIDTH_PX + ITEMS_WIDTH_PX,
                        LINES,
                        self.own_item_lines(game),
                    ),
                    detail(),
                ];
                let part = game
                    .library
                    .get("market")
                    .map_or(0.0, |list| list.head.number(2));
                view.hint = if part > 0.0 {
                    format!("The market keeps {:.1} % of the price.", part * 100.0)
                } else {
                    "You get the gil at once when it sells.".to_string()
                };
            }
            Tab::Own => {
                view.panes = vec![Pane::new(OWN_WIDTH_PX, LINES, self.own_lines(game))];
                view.hint = "The offers and the orders of all your characters.".to_string();
            }
        }
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        match act {
            Act::Open(tab) => {
                self.tab = tab;
                self.item = None;
                self.own_at = Some(0.0);
            }
            Act::Search | Act::Price => {}
            Act::OnSale => {
                self.all_items = !self.all_items;
                self.list_at = Some(0.0);
            }
            Act::CanWear => {
                self.can_wear = !self.can_wear;
                self.list_at = Some(0.0);
            }
            Act::Show(part) => {
                self.part = part;
                self.list_at = Some(0.0);
            }
            Act::Pick(item) => self.pick(item),
            Act::PickOwn(slot, item) => {
                self.slot = slot;
                self.pick(item);
                let size = u32::from(stack_size(item));
                self.stack = size > 1
                    && self
                        .own_item(game.snap())
                        .is_some_and(|own| own.quantity == size);
            }
            Act::Buy(id) => Self::line(asks, format!("buy {id}")),
            Act::UsePrice(price) => self.price = price.to_string(),
            Act::Stack(stack) => {
                self.stack = stack;
                self.count = 1;
            }
            Act::Count(count) => self.count = count,
            Act::Order => {
                if let Some(item) = self.item {
                    let (stack, price, count) = (u8::from(self.stack), self.price(), self.count);
                    Self::line(asks, format!("order {item} {stack} {price} {count}"));
                }
            }
            Act::Sell => {
                let (stack, price, count) = (u8::from(self.stack), self.price(), self.count);
                let slot = self.slot;
                Self::line(
                    asks,
                    format!("sell {LOC_INVENTORY} {slot} {stack} {price} {count}"),
                );
            }
            Act::Stop(kind, id) => Self::line(asks, format!("stop {kind} {id}")),
        }
    }

    fn typed(&mut self, field: Act, text: String, game: &Game, _asks: &mut Asks) {
        if field == Act::Price {
            self.price = text.chars().filter(char::is_ascii_digit).collect();
        } else {
            self.search = text;
            self.list_at = Some(game.now() + TYPING_SECS);
        }
    }

    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        // The counter of a town opens this window, and not the menu of the old game.
        if self.counters != game.library.counters {
            self.counters = game.library.counters;
            self.set_open(true);
        }
        if !self.open {
            return;
        }
        let now = game.now();
        let own = game.library.number("marketown");
        if self.own != own {
            self.own = own;
            self.item_at = Some(now);
            self.list_at = Some(now);
        }
        let is_time = |at: Option<f64>| at.is_some_and(|at| now >= at);
        if is_time(self.list_at) {
            self.list_at = Some(now + AGAIN_SECS);
            self.ask_list(asks);
        }
        if let (true, Some(item)) = (is_time(self.item_at), self.item) {
            self.item_at = Some(now + AGAIN_SECS);
            Self::line(asks, format!("item {item}"));
        }
        if is_time(self.own_at) {
            self.own_at = None;
            Self::line(asks, "own".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Document;

    #[test]
    fn offers_with_the_same_price_are_on_one_line() {
        let rows = Document::parse(
            "marketitem\t4096\t12\nsale\t7\t0\t100\t0\tA\nsale\t8\t0\t100\t0\tB\n\
             sale\t9\t0\t100\t1\tC\nsale\t4\t1\t900\t0\tD\norder\t3\t0\t50\t0\tE",
        )
        .rows;
        let sales = offers(&rows, "sale");
        assert_eq!(sales.len(), 3);
        assert_eq!((sales[0].id, sales[0].count), (7, 2));
        assert!(sales[1].own && sales[2].stack);
        assert_eq!(offers(&rows, "order").len(), 1);
    }

    #[test]
    fn a_time_has_one_unit() {
        assert_eq!(time_since(20), "now");
        assert_eq!(time_since(3 * HOUR_SECS + 5), "3 h ago");
        assert_eq!(time_since(2 * DAY_SECS), "2 days ago");
    }
}
