//! The window with the friends of the player. Tier: enhanced.
//!
//! A friend is a player and not a character, so the list is right for each character that the friend
//! plays. Both players must agree. The server keeps the list, and it says when a friend comes into
//! the world.

use bevy::prelude::*;
use ffxi_vocab::job_names;
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::{AgentCommand, PartyOp};

use crate::foe::time_words;
use crate::library::Row;
use crate::map::area_name;
use crate::options::WindowKey;
use crate::panel::{Asks, Game, Line, Pane, Panel, View, Width};
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 700.0;
const LIST_WIDTH_PX: f32 = 672.0;
const LINES: usize = 15;
const NAME_FIELD_CHARS: usize = 24;
const NOTE_FIELD_CHARS: usize = 50;
const NAME_CHARS: usize = 16;
const JOB_CHARS: usize = 12;
/// An open window asks for the places of the friends this often.
const AGAIN_SECS: f64 = 10.0;

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Name,
    Add,
    Yes(u32),
    Pick(u32),
    Tell(String),
    Invite(u32),
    Note,
    Remove(u32),
}

#[derive(Resource, Debug, Default)]
pub struct FriendsUi {
    open: bool,
    name: String,
    picked: Option<u32>,
    note: String,
    /// The friend that the next click on the button removes.
    sure: Option<u32>,
    ask_at: f64,
}

struct Friend<'a>(&'a Row);

impl Friend<'_> {
    fn account(&self) -> u32 {
        self.0.id(1)
    }

    fn character(&self) -> u32 {
        self.0.id(2)
    }

    fn name(&self) -> &str {
        self.0.text(3)
    }

    fn is_online(&self) -> bool {
        self.0.yes(4)
    }

    fn note(&self) -> &str {
        self.0.text(11)
    }

    fn jobs(&self) -> String {
        let name = |field: usize| job_names::abbrev(self.0.id(field) as u16).unwrap_or("?");
        if self.0.id(9) == 0 {
            return format!("{}{}", name(6), self.0.id(7));
        }
        format!("{}{}/{}{}", name(6), self.0.id(7), name(8), self.0.id(9))
    }

    /// Where the friend is, or how long ago it was in the world.
    fn place(&self) -> String {
        match self.0.whole(10) {
            _ if self.is_online() => area_name(Some(self.0.id(5) as u16)),
            seconds if seconds >= 0 => format!("{} ago", time_words(seconds)),
            _ => String::new(),
        }
    }
}

fn server(asks: &mut Asks, text: String) {
    asks.server(CompanionRequest::Line { text });
}

impl FriendsUi {
    fn line(&self, friend: &Friend) -> Line<Act> {
        let online = friend.is_online();
        let tint = if online {
            palette::PLAYER
        } else {
            palette::MUTED
        };
        Line::new()
            .wide(friend.name(), tint, Width::Chars(NAME_CHARS))
            .wide(friend.jobs(), palette::MUTED, Width::Chars(JOB_CHARS))
            .wide(friend.place(), palette::TEXT, Width::Rest)
            .button_if(online, "Tell", Act::Tell(friend.name().to_string()))
            .button_if(online, "Invite", Act::Invite(friend.character()))
            .on_click(Act::Pick(friend.account()))
            .picked(self.picked == Some(friend.account()))
            .tip(if friend.note().is_empty() {
                "Click for a note, or to remove the friend."
            } else {
                friend.note()
            })
    }

    fn lines(&self, friends: &[Friend]) -> Vec<Line<Act>> {
        let of = |kind: &'static str| friends.iter().filter(move |one| one.0.text(0) == kind);
        let mut lines = Vec::new();
        for (kind, heading) in [
            ("asks", "They want to be your friend"),
            ("asked", "You asked them"),
        ] {
            if of(kind).next().is_none() {
                continue;
            }
            lines.push(Line::heading(heading));
            lines.extend(of(kind).map(|one| {
                Line::new()
                    .wide(one.name(), palette::PLAYER, Width::Chars(NAME_CHARS))
                    .wide(one.jobs(), palette::MUTED, Width::Rest)
                    .button_if(kind == "asks", "Yes", Act::Yes(one.account()))
                    .button(
                        if kind == "asks" { "No" } else { "Take back" },
                        Act::Remove(one.account()),
                    )
            }));
        }
        for (online, heading) in [(true, "In the world"), (false, "Not in the world")] {
            let mut own: Vec<_> = of("friend")
                .filter(|one| one.is_online() == online)
                .collect();
            if own.is_empty() {
                continue;
            }
            own.sort_by_key(|one| one.name().to_lowercase());
            lines.push(Line::heading(format!("{heading} ({})", own.len())));
            lines.extend(own.into_iter().map(|one| self.line(one)));
        }
        lines
    }
}

fn read<'a>(game: &'a Game) -> Option<Vec<Friend<'a>>> {
    let document = game.library.get("friends")?;
    Some(document.rows.iter().map(Friend).collect())
}

impl Panel for FriendsUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Friends;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.sure = None;
        self.ask_at = 0.0;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let mut view = View::new("Friends");
        view.top = vec![Line::new()
            .field(
                Act::Name,
                &self.name,
                "Name of a player",
                Width::Chars(NAME_FIELD_CHARS),
            )
            .button("Ask to be a friend", Act::Add)];
        let friends = read(game);
        let mut lines = match &friends {
            Some(friends) => self.lines(friends),
            None if game.library.known => vec![Line::note("The server looks for them.")],
            None => vec![Line::note("This server does not keep friends.")],
        };
        if lines.is_empty() {
            lines.push(Line::note("You have no friends in the list yet."));
        }
        view.panes = vec![Pane::new(LIST_WIDTH_PX, LINES, lines)];
        let picked = friends
            .iter()
            .flatten()
            .find(|one| one.0.text(0) == "friend" && Some(one.account()) == self.picked);
        if let Some(friend) = picked {
            let sure = self.sure == self.picked;
            view.foot = vec![Line::new()
                .wide(friend.name(), palette::PLAYER, Width::Chars(NAME_CHARS))
                .field(
                    Act::Note,
                    &self.note,
                    "A note that only you see",
                    Width::Chars(NOTE_FIELD_CHARS),
                )
                .button(
                    if sure { "Click again" } else { "Remove" },
                    Act::Remove(friend.account()),
                )];
        }
        view.hint = "You can also right click on a player to ask.".to_string();
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        match act {
            Act::Name | Act::Note => {}
            Act::Add => {
                let name = self.name.trim();
                if !name.is_empty() {
                    server(asks, format!("friend add {name}"));
                    self.name.clear();
                }
            }
            Act::Yes(account) => server(asks, format!("friend yes {account}")),
            Act::Pick(account) => {
                self.picked = (self.picked != Some(account)).then_some(account);
                self.sure = None;
                self.note = read(game)
                    .iter()
                    .flatten()
                    .find(|one| one.account() == account)
                    .map(|one| one.note().to_string())
                    .unwrap_or_default();
            }
            Act::Tell(name) => asks.write = Some(format!("/tell {name} ")),
            Act::Invite(character) => {
                // The index is 0, so the server also finds a player in a different area.
                asks.send(AgentCommand::Party {
                    op: PartyOp::Invite {
                        target_id: character,
                        target_index: 0,
                    },
                });
                asks.tell("You sent the invitation.");
            }
            Act::Remove(account) => {
                let is_friend = self.picked == Some(account);
                if is_friend && self.sure != Some(account) {
                    self.sure = Some(account);
                    return;
                }
                self.picked = None;
                self.sure = None;
                server(asks, format!("friend remove {account}"));
            }
        }
    }

    fn typed(&mut self, field: Act, text: String, _game: &Game, asks: &mut Asks) {
        match (field, self.picked) {
            (Act::Name, _) => self.name = text,
            (Act::Note, Some(account)) => {
                self.note = text;
                server(asks, format!("friend note {account} {}", self.note));
            }
            _ => {}
        }
    }

    fn entered(&mut self, field: Act, game: &Game, asks: &mut Asks) {
        if field == Act::Name {
            self.act(Act::Add, game, asks);
        }
    }

    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        if self.open && game.now() >= self.ask_at {
            self.ask_at = game.now() + AGAIN_SECS;
            server(asks, "friends".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Document;

    #[test]
    fn a_friend_has_a_place_or_a_time() {
        let text = "friends\n\
            friend\t7\t2\tSmokey\t1\t230\t3\t75\t1\t37\t0\t\n\
            friend\t8\t5\tEmbers\t0\t230\t4\t12\t0\t0\t45\tgood healer";
        let document = Document::parse(text);
        let [here, away] = [Friend(&document.rows[0]), Friend(&document.rows[1])];
        assert_eq!(here.jobs(), "WHM75/WAR37");
        assert_eq!(here.place(), "Southern San d'Oria");
        assert_eq!(away.jobs(), "BLM12");
        assert_eq!(away.place(), "45 s ago");
        assert_eq!(away.note(), "good healer");
    }
}
