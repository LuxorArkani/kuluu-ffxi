//! The window with the jobs and the merits of the player and of the companions. Tier: enhanced.

use bevy::prelude::*;
use ffxi_vocab::job_names;
use kuluu_session::companion::CompanionRequest;

use crate::library::{Document, Row};
use crate::options::WindowKey;
use crate::panel::{Asks, Game, Line, Pane, Panel, View, Width};
use crate::ui::palette;

const WINDOW_WIDTH_PX: f32 = 640.0;
const JOBS_WIDTH_PX: f32 = 610.0;
const GROUPS_WIDTH_PX: f32 = 180.0;
const MERITS_WIDTH_PX: f32 = 422.0;
const LINES: usize = 16;
const JOB_CHARS: usize = 14;
const LEVEL_CHARS: usize = 4;
const COUNT_CHARS: usize = 7;
const COST_CHARS: usize = 10;
const AGAIN_SECS: f64 = 5.0;
const KEEP: u16 = 0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Tab {
    #[default]
    Jobs,
    Merits,
}

impl Tab {
    const EACH: [(Tab, &'static str); 2] = [(Tab::Jobs, "Jobs"), (Tab::Merits, "Merits")];

    /// The name of the document.
    fn topic(self) -> &'static str {
        match self {
            Tab::Jobs => "jobs",
            Tab::Merits => "merits",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Open(Tab),
    Who(u32),
    Main(u16),
    Support(u16),
    Group(String),
    Merit(u32, bool),
    /// The character gets limit points and not experience points.
    Limit(bool),
}

#[derive(Resource, Debug, Default)]
pub struct JobsUi {
    open: bool,
    tab: Tab,
    who: Option<u32>,
    group: String,
    ask_at: f64,
}

fn job_name(job: u16) -> &'static str {
    job_names::lookup(job).unwrap_or("?")
}

impl JobsUi {
    /// The player, or a companion that is still in the world.
    fn who(&self, game: &Game) -> u32 {
        let snap = game.snap();
        self.who
            .filter(|who| {
                snap.companions
                    .roster
                    .iter()
                    .any(|one| one.char_id == *who && one.with_you)
            })
            .or(snap.self_char_id)
            .unwrap_or_default()
    }

    fn document<'a>(&self, game: &'a Game) -> Option<&'a Document> {
        let who = self.who(game);
        game.library
            .get(self.tab.topic())
            .filter(|document| document.head.id(1) == who)
    }

    fn who_line(&self, game: &Game) -> Line<Act> {
        let who = self.who(game);
        game.snap()
            .companions
            .roster
            .iter()
            .filter(|one| one.is_you || one.with_you)
            .fold(Line::new(), |line, one| {
                line.choice(&one.name, Act::Who(one.char_id), one.char_id == who)
            })
    }

    fn show_jobs(&self, document: &Document, view: &mut View<Act>) {
        let head = &document.head;
        let (main, support) = (head.whole(2), head.whole(3));
        let cause = head.text(4);
        let has_support = head.yes(6);
        if !cause.is_empty() {
            view.top.push(Line::new().tinted(cause, palette::ENEMY));
        }
        let lines = document
            .rows
            .iter()
            .map(|row| {
                let job = row.whole(0) as u16;
                let is_main = i64::from(job) == main;
                let is_support = i64::from(job) == support;
                let line = Line::new()
                    .wide(job_name(job), palette::TEXT, Width::Chars(JOB_CHARS))
                    .number(row.text(1), palette::NOTICE, LEVEL_CHARS)
                    .wide("", palette::TEXT, Width::Rest);
                let line = if is_main {
                    line.tinted("Main job", palette::NPC)
                } else {
                    line.button_if(cause.is_empty(), "Main job", Act::Main(job))
                };
                if is_support {
                    line.tinted("Support job", palette::NPC)
                } else {
                    line.button_if(
                        cause.is_empty() && has_support && !is_main,
                        "Support job",
                        Act::Support(job),
                    )
                }
            })
            .collect();
        view.panes = vec![Pane::new(JOBS_WIDTH_PX, LINES, lines)];
        view.hint = if has_support {
            "All your characters have the jobs that one of them found.".to_string()
        } else {
            "A quest in Selbina or Mhaura gives the support job.".to_string()
        };
    }

    fn show_merits(&self, document: &Document, view: &mut View<Act>) {
        let head = &document.head;
        let points = head.whole(2);
        view.top.push(
            Line::new()
                .tinted("Merit points", palette::MUTED)
                .tinted(points.to_string(), palette::NOTICE)
                .tinted(
                    format!("The next one needs {} limit points", head.whole(3)),
                    palette::MUTED,
                ),
        );
        if head.yes(5) {
            let limit = head.yes(4);
            view.top.push(
                Line::new()
                    .tinted("Enemies give", palette::MUTED)
                    .choice("Experience points", Act::Limit(false), !limit)
                    .choice("Limit points", Act::Limit(true), limit),
            );
        } else {
            view.top.push(Line::note(
                "A character gets limit points after a quest at level 75.",
            ));
        }
        let mut groups: Vec<&str> = document.rows.iter().map(|row| row.text(2)).collect();
        groups.sort_unstable();
        groups.dedup();
        let group = groups
            .iter()
            .find(|name| **name == self.group)
            .or(groups.first())
            .copied()
            .unwrap_or_default();
        let group_lines = groups
            .iter()
            .map(|name| {
                let used: i64 = document
                    .rows
                    .iter()
                    .filter(|row| row.text(2) == *name)
                    .map(|row| row.whole(3))
                    .sum();
                let used = if used > 0 {
                    used.to_string()
                } else {
                    String::new()
                };
                Line::new()
                    .wide(*name, palette::TEXT, Width::Rest)
                    .tinted(used, palette::NOTICE)
                    .on_click(Act::Group(name.to_string()))
                    .picked(*name == group)
            })
            .collect();
        let mut rows: Vec<&Row> = document
            .rows
            .iter()
            .filter(|row| row.text(2) == group)
            .collect();
        rows.sort_by_key(|row| row.id(0));
        let merit_lines = rows
            .iter()
            .map(|row| {
                let (count, most, cost) = (row.whole(3), row.whole(4), row.whole(5));
                let cost_text = if count < most {
                    format!("{cost} points")
                } else {
                    "full".to_string()
                };
                Line::new()
                    .wide(row.text(1), palette::TEXT, Width::Rest)
                    .number(format!("{count}/{most}"), palette::NOTICE, COUNT_CHARS)
                    .number(cost_text, palette::MUTED, COST_CHARS)
                    .button_if(count > 0, "-", Act::Merit(row.id(0), false))
                    .button_if(
                        count < most && cost <= points,
                        "+",
                        Act::Merit(row.id(0), true),
                    )
            })
            .collect();
        view.panes = vec![
            Pane::new(GROUPS_WIDTH_PX, LINES, group_lines),
            Pane::new(MERITS_WIDTH_PX, LINES, merit_lines).about(group.len() as u64),
        ];
        view.hint = "You do not get the points back when you take an upgrade away.".to_string();
    }
}

impl Panel for JobsUi {
    type Act = Act;
    const KEY: WindowKey = WindowKey::Jobs;
    const WIDTH: f32 = WINDOW_WIDTH_PX;

    fn is_open(&self) -> bool {
        self.open
    }

    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.ask_at = 0.0;
    }

    fn view(&self, game: &Game) -> View<Act> {
        let mut view = View::new("Jobs and merits");
        view.tabs = Tab::EACH
            .iter()
            .map(|(tab, label)| (label.to_string(), Act::Open(*tab), *tab == self.tab))
            .collect();
        view.top = vec![self.who_line(game)];
        match (self.document(game), self.tab) {
            (Some(document), Tab::Jobs) => self.show_jobs(document, &mut view),
            (Some(document), Tab::Merits) => self.show_merits(document, &mut view),
            (None, _) => view.top.push(Line::note(if game.library.known {
                "The server looks for them."
            } else {
                "This server does not have this window."
            })),
        }
        view
    }

    fn act(&mut self, act: Act, game: &Game, asks: &mut Asks) {
        let who = self.who(game);
        let text = match act {
            Act::Open(tab) => {
                self.tab = tab;
                self.ask_at = 0.0;
                return;
            }
            Act::Who(id) => {
                self.who = Some(id);
                self.ask_at = 0.0;
                return;
            }
            Act::Group(name) => {
                self.group = name;
                return;
            }
            Act::Main(job) => format!("job {who} {job} {KEEP}"),
            Act::Support(job) => format!("job {who} {KEEP} {job}"),
            Act::Merit(merit, true) => format!("merit {who} {merit} up"),
            Act::Merit(merit, false) => format!("merit {who} {merit} down"),
            Act::Limit(true) => format!("merit {who} limit on"),
            Act::Limit(false) => format!("merit {who} limit off"),
        };
        asks.server(CompanionRequest::Line { text });
    }

    fn tick(&mut self, game: &Game, asks: &mut Asks) {
        if self.open && game.now() >= self.ask_at {
            self.ask_at = game.now() + AGAIN_SECS;
            asks.server(CompanionRequest::Line {
                text: format!("{} {}", self.tab.topic(), self.who(game)),
            });
        }
    }
}
