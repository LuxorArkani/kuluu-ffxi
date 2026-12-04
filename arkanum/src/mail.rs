//! The delivery box: the things that came, and the things for other players. Tier: client-only.

use bevy::prelude::*;
use ffxi_proto::map::pbx::stat;
use ffxi_vocab::gil::group_digits;
use ffxi_vocab::item_flags::deliverable;
use kuluu_render::hud::delivery::current_gil;
use kuluu_session::state::{AgentCommand, DeliveryBoxNo, DeliveryBoxOp};
use kuluu_snapshot::{DeliveryBoxNo as ShownBox, DeliveryBoxState, DeliverySlot, RecipientStatus};

use crate::options::WindowKey;
use crate::panel::{Asks, Game, Line, Pane, Panel, View, Width};
use crate::texts::item_name;
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 720.0;
const BOX_WIDTH_PX: f32 = 690.0;
const HALF_WIDTH_PX: f32 = 341.0;
const IN_LINES: usize = 8;
const OUT_LINES: usize = 13;
const NAME_CHARS: usize = 18;
const GIL_CHARS: usize = 12;
const GIL_SLOT: u8 = 0;
const GIL_ITEM: u16 = u16::MAX;
const ONE: u32 = 1;
/// The server answers sooner than this. If not, the program asks again.
const WAIT_SECS: f64 = 3.0;
/// The time between two things when the player takes all of them.
const TAKE_SECS: f64 = 1.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Tab {
    #[default]
    Came,
    Send,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Open(Tab),
    Take(u8),
    TakeAll,
    Return(u8),
    Name,
    Gil,
    Amount(bool),
    AddGil,
    Add(u8),
    /// Takes a thing back that is not with the other player yet.
    Back(u8),
    Send,
}

#[derive(Resource, Debug, Default)]
pub struct MailUi {
    open: bool,
    tab: Tab,
    name: String,
    gil: String,
    one: bool,
    take_all: bool,
    /// The player closed the window, and the box is still open on the server.
    closing: bool,
    /// The program asked for this box and waits.
    wait_until: f64,
}

fn box_of(tab: Tab) -> DeliveryBoxNo {
    match tab {
        Tab::Came => DeliveryBoxNo::Incoming,
        Tab::Send => DeliveryBoxNo::Outgoing,
    }
}

fn shows(tab: Tab, state: &DeliveryBoxState) -> bool {
    matches!(
        (tab, state.box_no),
        (Tab::Came, ShownBox::Incoming) | (Tab::Send, ShownBox::Outgoing)
    )
}

fn thing(slot: &DeliverySlot) -> String {
    if slot.item_no == GIL_ITEM {
        format!("{} gil", group_digits(slot.quantity))
    } else if slot.quantity > 1 {
        format!("{} x{}", item_name(slot.item_no), slot.quantity)
    } else {
        item_name(slot.item_no)
    }
}

fn items(state: &DeliveryBoxState) -> impl Iterator<Item = (u8, &DeliverySlot)> {
    state
        .slots
        .iter()
        .enumerate()
        .filter_map(|(place, slot)| Some((place as u8, slot.as_ref()?)))
}

fn free_slot(state: &DeliveryBoxState) -> Option<u8> {
    state
        .slots
        .iter()
        .position(Option::is_none)
        .map(|place| place as u8)
}

impl MailUi {
    fn op(asks: &mut Asks, op: DeliveryBoxOp) {
        asks.send(AgentCommand::DeliveryBox { op });
    }

    fn state<'a>(&self, game: &'a Game) -> Option<&'a DeliveryBoxState> {
        game.snap()
            .delivery_box
            .as_ref()
            .filter(|state| shows(self.tab, state))
    }

    /// Opens the box of the tab, and closes the other one.
    fn open_box(&mut self, game: &Game, asks: &mut Asks) {
        if let Some(state) = &game.snap().delivery_box {
            let box_no = match state.box_no {
                ShownBox::Incoming => DeliveryBoxNo::Incoming,
                ShownBox::Outgoing => DeliveryBoxNo::Outgoing,
            };
            Self::op(asks, DeliveryBoxOp::PostClose { box_no });
        }
        Self::op(
            asks,
            match self.tab {
                Tab::Came => DeliveryBoxOp::PostOpen,
                Tab::Send => DeliveryBoxOp::DeliOpen,
            },
        );
        self.wait_until = game.now() + WAIT_SECS;
    }

    fn show_came(state: &DeliveryBoxState, view: &mut View<Act>) {
        let mut lines: Vec<_> = items(state)
            .map(|(place, slot)| {
                let from = slot.counterpart.as_deref().unwrap_or("?");
                Line::new()
                    .item(slot.item_no)
                    .wide(thing(slot), palette::TEXT, Width::Rest)
                    .wide(
                        format!("from {from}"),
                        palette::MUTED,
                        Width::Chars(NAME_CHARS + 5),
                    )
                    .button("Return", Act::Return(place))
                    .button("Take", Act::Take(place))
            })
            .collect();
        if lines.is_empty() {
            lines.push(Line::note("There is nothing for you."));
        } else {
            view.foot = vec![Line::new().button("Take all", Act::TakeAll)];
        }
        if state.queued > 0 {
            view.foot.push(Line::note(format!(
                "{} more come when there is room in the box.",
                state.queued
            )));
        }
        view.panes = vec![Pane::new(BOX_WIDTH_PX, IN_LINES, lines)];
    }

    fn show_send(&self, game: &Game, state: &DeliveryBoxState, view: &mut View<Act>) {
        let ready = matches!(state.recipient_status, RecipientStatus::Ok { .. });
        let (words, tint) = match &state.recipient_status {
            RecipientStatus::Unset => ("Type the name and push Enter.".to_string(), palette::MUTED),
            RecipientStatus::Pending => ("The server looks for it.".to_string(), palette::MUTED),
            RecipientStatus::Ok { .. } => (
                format!("For {}", state.recipient.as_deref().unwrap_or("?")),
                palette::NPC,
            ),
            RecipientStatus::NoSuchChar => {
                ("There is no such character.".to_string(), palette::ENEMY)
            }
        };
        view.top = vec![
            Line::new()
                .field(
                    Act::Name,
                    &self.name,
                    "Name of the player",
                    Width::Chars(NAME_CHARS + 4),
                )
                .tinted(words, tint),
            Line::new()
                .field(Act::Gil, &self.gil, "Gil", Width::Chars(GIL_CHARS))
                .button_if(ready, "Add the gil", Act::AddGil)
                .tinted(
                    format!("You have {}", group_digits(current_gil(game.snap()))),
                    palette::MUTED,
                )
                .tinted("A click adds", palette::MUTED)
                .choice("All", Act::Amount(false), !self.one)
                .choice("One", Act::Amount(true), self.one),
        ];
        let mut bag: Vec<_> = game
            .snap()
            .inventory_main()
            .iter()
            .filter(|item| {
                item.index != GIL_SLOT
                    && item.item_no != 0
                    && !item.locked
                    && deliverable(item.item_no)
            })
            .map(|item| (item_name(item.item_no), item))
            .collect();
        bag.sort_by(|a, b| a.0.cmp(&b.0));
        let bag_lines = bag
            .into_iter()
            .map(|(name, item)| {
                let count = if item.quantity > 1 {
                    item.quantity.to_string()
                } else {
                    String::new()
                };
                let line = Line::new()
                    .item(item.item_no)
                    .wide(name, palette::TEXT, Width::Rest)
                    .tinted(count, palette::NOTICE);
                if ready {
                    line.on_click(Act::Add(item.index))
                } else {
                    line
                }
            })
            .collect();
        let mut box_lines: Vec<_> = items(state)
            .map(|(place, slot)| {
                let sent = slot.stat == stat::SENT;
                let to = slot.counterpart.as_deref().unwrap_or("?");
                let words = if sent {
                    format!("sent to {to}")
                } else {
                    format!("for {to}")
                };
                Line::new()
                    .item(slot.item_no)
                    .wide(thing(slot), palette::TEXT, Width::Rest)
                    .tinted(
                        words,
                        if sent {
                            palette::MUTED
                        } else {
                            palette::NOTICE
                        },
                    )
                    .button("Back", Act::Back(place))
            })
            .collect();
        let waits = items(state).any(|(_, slot)| slot.stat != stat::SENT);
        if box_lines.is_empty() {
            box_lines.push(Line::note("The box is empty."));
        }
        view.panes = vec![
            Pane::new(HALF_WIDTH_PX, OUT_LINES, bag_lines),
            Pane::new(HALF_WIDTH_PX, OUT_LINES, box_lines),
        ];
        view.foot = vec![Line::new().button_if(waits && ready, "Send", Act::Send)];
    }

    fn add(&self, state: &DeliveryBoxState, from: u8, quantity: u32, asks: &mut Asks) {
        let Some(slot) = free_slot(state) else {
            asks.tell("The box is full.");
            return;
        };
        // The session adds the name of the player.
        Self::op(
            asks,
            DeliveryBoxOp::Set {
                slot,
                inventory_slot: from,
                quantity,
                recipient: String::new(),
            },
        );
    }
}

impl Panel for MailUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Mail;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.closing = !open;
        self.take_all = false;
        self.wait_until = 0.0;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let mut view = View::new("Delivery box");
        view.tabs = [(Tab::Came, "For me"), (Tab::Send, "Send")]
            .map(|(tab, name)| (name.to_string(), Act::Open(tab), tab == self.tab))
            .to_vec();
        match (self.state(game), self.tab) {
            (None, _) => view.top = vec![Line::note("The box opens.")],
            (Some(state), Tab::Came) => Self::show_came(state, &mut view),
            (Some(state), Tab::Send) => self.show_send(game, state, &mut view),
        }
        view.hint = "For your own characters the window \"All bags\" is quicker.".to_string();
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        if let Act::Open(tab) = act {
            if tab != self.tab {
                self.tab = tab;
                self.take_all = false;
                self.open_box(game, asks);
            }
            return;
        }
        let Some(state) = self.state(game) else {
            return;
        };
        match act {
            Act::Open(_) | Act::Name | Act::Gil => {}
            Act::Take(slot) => asks.send(AgentCommand::DeliveryTake { slot }),
            Act::TakeAll => self.take_all = true,
            Act::Return(slot) => Self::op(asks, DeliveryBoxOp::Reject { slot }),
            Act::Amount(one) => self.one = one,
            Act::AddGil => {
                let gil = self.gil.parse().unwrap_or(0).min(current_gil(game.snap()));
                if gil > 0 {
                    self.add(state, GIL_SLOT, gil, asks);
                    self.gil.clear();
                }
            }
            Act::Add(from) => {
                let has = game
                    .snap()
                    .inventory_main()
                    .iter()
                    .find(|item| item.index == from)
                    .map_or(ONE, |item| item.quantity);
                self.add(state, from, if self.one { ONE } else { has }, asks);
            }
            Act::Back(slot) => {
                let sent =
                    items(state).any(|(place, item)| place == slot && item.stat == stat::SENT);
                if sent {
                    Self::op(asks, DeliveryBoxOp::Cancel { slot });
                } else {
                    Self::op(
                        asks,
                        DeliveryBoxOp::Get {
                            box_no: DeliveryBoxNo::Outgoing,
                            slot,
                        },
                    );
                }
            }
            Act::Send => {
                for (slot, item) in items(state) {
                    if item.stat != stat::SENT {
                        Self::op(asks, DeliveryBoxOp::Send { slot });
                    }
                }
            }
        }
    }

    fn typed(&mut self, field: Act, text: String, _game: &Game, _asks: &mut Asks) {
        match field {
            Act::Gil => self.gil = text.chars().filter(char::is_ascii_digit).collect(),
            _ => self.name = text.trim().to_string(),
        }
    }

    fn entered(&mut self, field: Act, _game: &Game, asks: &mut Asks) {
        if field == Act::Name && !self.name.is_empty() {
            Self::op(
                asks,
                DeliveryBoxOp::Query {
                    recipient: self.name.clone(),
                },
            );
        }
    }

    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        let now = game.now();
        if !self.open {
            match &game.snap().delivery_box {
                None => self.closing = false,
                Some(_) if self.closing && now >= self.wait_until => {
                    self.wait_until = now + WAIT_SECS;
                    let box_no = box_of(self.tab);
                    Self::op(asks, DeliveryBoxOp::PostClose { box_no });
                }
                Some(_) if self.closing => {}
                // The menu of a moogle opened it.
                Some(state) => {
                    self.open = true;
                    self.tab = match state.box_no {
                        ShownBox::Incoming => Tab::Came,
                        ShownBox::Outgoing => Tab::Send,
                    };
                }
            }
            return;
        }
        let Some(state) = self.state(game) else {
            if now >= self.wait_until {
                self.open_box(game, asks);
            }
            return;
        };
        if self.take_all && now >= self.wait_until {
            match items(state).next() {
                Some((slot, _)) => {
                    asks.send(AgentCommand::DeliveryTake { slot });
                    self.wait_until = now + TAKE_SECS;
                }
                None => self.take_all = false,
            }
        }
    }
}
