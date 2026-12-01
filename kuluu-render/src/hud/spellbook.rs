//! The spellbook: a window that lists what the jobs of the character can learn,
//! with the level of each entry, and shows the facts of the selected entry. The
//! player drags an entry to a slot of the action bar. Tier: client-only.

use bevy::input::mouse::MouseWheel;
use bevy::picking::events::PointerClick;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::ui::{RelativeCursorPosition, ScrollPosition};
use ffxi_vocab::valid_target::TargetFlags;

use crate::hud::action_bar::{ActionBar, SlotAction, SlotActionSource};
use crate::hud::menu::root_grouped;
use crate::hud::style;
use crate::hud::window::{self, palette, HudWindow, HudWindowCloseRequested, HudWindowName};
use crate::input_mode::InputMode;
use crate::keybinds::{Bindings, KeyBind};
use crate::mouse::MousePointer;
use crate::snapshot::SceneState;
use crate::ui_font::Typeface;

/// The key that opens and closes the spellbook, when no action has the key.
const SPELLBOOK_KEY: KeyCode = KeyCode::KeyP;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BookTab {
    #[default]
    Magic,
    Abilities,
    WeaponSkills,
}

const BOOK_TABS: [(BookTab, &str); 3] = [
    (BookTab::Magic, "Magic"),
    (BookTab::Abilities, "Abilities"),
    (BookTab::WeaponSkills, "Weapon Skills"),
];

#[derive(Resource, Debug, Clone, Default)]
pub struct Spellbook {
    pub open: bool,
    pub tab: BookTab,
    pub selected: Option<SlotAction>,
}

/// The player asked to open or close the spellbook.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpellbookToggle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookState {
    /// The character can use the entry now.
    Ready,
    /// The job is below the level of the entry.
    LevelTooLow,
    /// The job has the level, and the character did not learn the spell.
    NotLearned,
    /// The entry is of the support job, and only a main job can use it.
    MainJobOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookRow {
    pub action: SlotAction,
    /// The job that gives the entry. A weapon skill has none.
    pub job: Option<u8>,
    /// The job that gives the entry is the support job.
    pub support: bool,
    /// The job level that gives the entry. A weapon skill has none: its weapon skill level
    /// gives it.
    pub level: Option<u8>,
    pub name: String,
    pub cost: String,
    pub state: BookState,
}

const SECONDS_PER_MINUTE: u16 = 60;
const SECONDS_PER_HOUR: u16 = 3600;
const MILLIS_PER_SECOND: f32 = 1000.0;

fn recast_text(seconds: u16) -> String {
    if seconds == 0 {
        String::new()
    } else if seconds >= SECONDS_PER_HOUR {
        format!("{}h", seconds / SECONDS_PER_HOUR)
    } else if seconds >= SECONDS_PER_MINUTE {
        format!("{}m", seconds / SECONDS_PER_MINUTE)
    } else {
        format!("{seconds}s")
    }
}

/// A job of the character: the main job, or the support job.
#[derive(Debug, Clone, Copy)]
struct CharacterJob {
    job: u8,
    level: u8,
    support: bool,
}

fn character_jobs(snap: &kuluu_snapshot::SceneSnapshot) -> Vec<CharacterJob> {
    let Some(me) = crate::snapshot::resolve_self(&snap.party, snap.self_char_id) else {
        return Vec::new();
    };
    [
        CharacterJob {
            job: me.main_job,
            level: me.main_job_lv,
            support: false,
        },
        CharacterJob {
            job: me.sub_job,
            level: me.sub_job_lv,
            support: true,
        },
    ]
    .into_iter()
    .filter(|of| of.job != 0)
    .collect()
}

/// Adds a row. When the two jobs give the same entry, the row is the one the character can use
/// now, and the main job's row when the character can use the two or none.
fn merge_row(rows: &mut Vec<BookRow>, row: BookRow) {
    match rows.iter_mut().find(|at| at.action == row.action) {
        Some(at) if at.state != BookState::Ready && row.state == BookState::Ready => *at = row,
        Some(_) => {}
        None => rows.push(row),
    }
}

/// The entries of one tab, in level order. The support job shows no entry above the highest
/// level a support job can have.
pub fn book_rows(tab: BookTab, snap: &kuluu_snapshot::SceneSnapshot) -> Vec<BookRow> {
    use ffxi_vocab::job_book::MAX_SUPPORT_JOB_LEVEL;
    let jobs = character_jobs(snap);
    let mut rows: Vec<BookRow> = Vec::new();
    match tab {
        BookTab::Magic => {
            for of in &jobs {
                for spell in ffxi_vocab::job_book::spells_for_job(of.job) {
                    if of.support && spell.level > MAX_SUPPORT_JOB_LEVEL {
                        continue;
                    }
                    let action = SlotAction::Spell(spell.id);
                    let state = if spell.level > of.level {
                        BookState::LevelTooLow
                    } else if snap.spells_known.contains(&spell.id) {
                        BookState::Ready
                    } else {
                        BookState::NotLearned
                    };
                    merge_row(
                        &mut rows,
                        BookRow {
                            name: action.label(),
                            action,
                            job: Some(of.job),
                            support: of.support,
                            level: Some(spell.level),
                            cost: format!("{} MP", spell.mp_cost),
                            state,
                        },
                    );
                }
            }
        }
        BookTab::Abilities => {
            for of in &jobs {
                for ability in ffxi_vocab::job_book::abilities_for_job(of.job) {
                    if of.support && ability.level > MAX_SUPPORT_JOB_LEVEL {
                        continue;
                    }
                    let action = SlotAction::Ability(ability.id);
                    let state = if of.support && ability.main_only {
                        BookState::MainJobOnly
                    } else if snap.job_abilities_known.contains(&ability.id) {
                        BookState::Ready
                    } else {
                        BookState::LevelTooLow
                    };
                    merge_row(
                        &mut rows,
                        BookRow {
                            name: action.label(),
                            action,
                            job: Some(of.job),
                            support: of.support,
                            level: Some(ability.level),
                            cost: recast_text(ability.recast_secs),
                            state,
                        },
                    );
                }
            }
        }
        BookTab::WeaponSkills => {
            for &id in &snap.weaponskills_known {
                let action = SlotAction::WeaponSkill(id);
                rows.push(BookRow {
                    name: action.label(),
                    action,
                    job: None,
                    support: false,
                    level: None,
                    cost: String::new(),
                    state: BookState::Ready,
                });
            }
        }
    }
    rows.sort_by(|a, b| (a.level, &a.name).cmp(&(b.level, &b.name)));
    rows
}
fn target_text(flags: Option<TargetFlags>) -> &'static str {
    let Some(flags) = flags else {
        return "-";
    };
    let players = flags.contains(TargetFlags::PLAYER_PARTY)
        || flags.contains(TargetFlags::PLAYER_ALLIANCE)
        || flags.contains(TargetFlags::PLAYER);
    if players && flags.can_target_enemy() {
        "Player or enemy"
    } else if players {
        "Player"
    } else if flags.can_target_enemy() {
        "Enemy"
    } else if flags.contains(TargetFlags::SELF) {
        "Self"
    } else {
        "-"
    }
}

fn state_text(state: BookState) -> &'static str {
    match state {
        BookState::Ready => "Ready to use",
        BookState::LevelTooLow => "Level too low",
        BookState::NotLearned => "Not learned",
        BookState::MainJobOnly => "Main job only",
    }
}

fn seconds_text(millis: u32) -> String {
    format!("{:.1}s", millis as f32 / MILLIS_PER_SECOND)
}

/// The facts of an entry, as name and value pairs.
pub fn book_details(row: &BookRow) -> Vec<(&'static str, String)> {
    let mut facts: Vec<(&'static str, String)> = Vec::new();
    if let Some(name) = row
        .job
        .and_then(|job| ffxi_vocab::job_names::lookup(u16::from(job)))
    {
        let role = if row.support {
            "support job"
        } else {
            "main job"
        };
        facts.push(("Job", format!("{name} ({role})")));
    }
    if let Some(level) = row.level {
        facts.push(("Level", level.to_string()));
    }
    match &row.action {
        SlotAction::Spell(id) => {
            if let Some((mp_cost, element)) = ffxi_vocab::job_book::spell(*id) {
                facts.push(("MP cost", mp_cost.to_string()));
                if let Some(name) = ffxi_vocab::job_book::element_name(element) {
                    facts.push(("Element", name.to_string()));
                }
            }
            if let Some(cast) = ffxi_vocab::cast_time::spell_cast_time_ms(*id) {
                facts.push(("Cast time", seconds_text(u32::from(cast))));
            }
            if let Some(recast) = ffxi_vocab::cast_time::spell_recast_time_ms(*id) {
                facts.push(("Recast", seconds_text(recast)));
            }
            let target = target_text(ffxi_vocab::valid_target::spell(*id));
            facts.push(("Target", target.to_string()));
        }
        SlotAction::Ability(id) => {
            if let Some(recast) = ffxi_vocab::job_book::ability_recast_secs(*id) {
                facts.push(("Recast", recast_text(recast)));
            }
            let target = target_text(ffxi_vocab::valid_target::ability(*id));
            facts.push(("Target", target.to_string()));
        }
        SlotAction::WeaponSkill(_) => {
            facts.push(("Target", "Enemy".to_string()));
        }
        SlotAction::Item(_) | SlotAction::Command(_) => {}
    }
    facts.push(("Status", state_text(row.state).to_string()));
    facts
}

#[derive(Component)]
pub struct SpellbookWindow;

#[derive(Component)]
pub struct BookTabButton(BookTab);

#[derive(Component)]
pub struct BookTabLabel(BookTab);

#[derive(Component)]
pub struct BookList;

#[derive(Component)]
pub struct BookRowNode(SlotAction);

#[derive(Component)]
pub struct BookDetailName;

#[derive(Component)]
pub struct BookDetailFacts;

/// The text that says what the selected spell or ability does.
#[derive(Component)]
pub struct BookDetailHelp;

const BOOK_HELP_BOTTOM_PX: f32 = 8.0;
/// The ability help table has the weapon skills first. A job ability is at this index plus its
/// id: Mighty Strikes (16) is record 528 and Provoke (35) is record 547 on `retail-2026-09`.
const JOB_ABILITY_HELP_BASE: u16 = 512;

/// The help texts of the game data, for the details of the spellbook.
#[derive(Resource, Default)]
pub struct ActionHelp {
    spells: ffxi_dat::d_msg::HelpTexts,
    abilities: ffxi_dat::d_msg::HelpTexts,
    loaded: bool,
}

impl ActionHelp {
    /// What the action does, in the words of the game. `None` for an action with no help text.
    pub fn lookup(&self, action: &SlotAction) -> Option<&str> {
        match action {
            SlotAction::Spell(id) => self.spells.lookup(*id),
            SlotAction::Ability(id) => self
                .abilities
                .lookup(id.checked_add(JOB_ABILITY_HELP_BASE)?),
            SlotAction::WeaponSkill(id) => self.abilities.lookup(*id),
            SlotAction::Item(_) | SlotAction::Command(_) => None,
        }
    }
}

/// Reads the two help tables one time, when the DAT root is known.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_action_help_system(
    dat_root: Res<crate::dat_root::SharedDatRoot>,
    mut help: ResMut<ActionHelp>,
) {
    if help.loaded {
        return;
    }
    let Some(root) = dat_root.get() else {
        return;
    };
    help.loaded = true;
    help.spells = ffxi_dat::d_msg::HelpTexts::open(root, ffxi_dat::d_msg::SPELL_HELP_FILE_ID);
    help.abilities = ffxi_dat::d_msg::HelpTexts::open(root, ffxi_dat::d_msg::ABILITY_HELP_FILE_ID);
    info!(
        "spellbook: {} spell help text(s), {} ability help text(s)",
        help.spells.len(),
        help.abilities.len()
    );
}

#[derive(Component)]
pub struct BookAddButton;

/// A list that the mouse wheel scrolls when the pointer is over it.
#[derive(Component)]
pub struct HudScrollList;

const BOOK_WIDTH_PX: f32 = 580.0;
const BOOK_OFFSET: Vec2 = Vec2::ZERO;
const BOOK_LIST_WIDTH_PX: f32 = 340.0;
const BOOK_LIST_HEIGHT_PX: f32 = 330.0;
const BOOK_GAP_PX: f32 = 12.0;
const BOOK_ROW_FONT_PX: f32 = 13.0;
const BOOK_ROW_PAD_X_PX: f32 = 6.0;
const BOOK_ROW_PAD_Y_PX: f32 = 3.0;
const BOOK_JOB_WIDTH_PX: f32 = 38.0;
const BOOK_LEVEL_WIDTH_PX: f32 = 28.0;
const BOOK_COST_WIDTH_PX: f32 = 62.0;
const BOOK_TAB_FONT_PX: f32 = 12.0;
const BOOK_TAB_GAP_PX: f32 = 4.0;
const BOOK_TAB_BOTTOM_PX: f32 = 8.0;
const BOOK_TAB_RADIUS_PX: f32 = 4.0;
const BOOK_NAME_FONT_PX: f32 = 16.0;
const BOOK_NAME_BOTTOM_PX: f32 = 6.0;
const BOOK_FACT_GAP_PX: f32 = 3.0;
const BOOK_HINT_FONT_PX: f32 = 11.0;
const BOOK_HINT_TOP_PX: f32 = 10.0;
const BOOK_WHEEL_STEP_PX: f32 = 44.0;
const BOOK_TITLE: &str = "Spellbook";
const BOOK_EMPTY_TEXT: &str = "The jobs of the character have nothing here.";
const BOOK_NO_SELECTION: &str = "Select an entry.";
const BOOK_ADD_LABEL: &str = "Add to bar";
const BOOK_HINT: &str = "Drag an entry to a slot of the action bar. For a command of your own, type //bar, the slot, and the command. Example: //bar 5 /heal";
const BOOK_NO_LEVEL: &str = "-";

fn spawn_tab(tabs: &mut ChildSpawnerCommands, tab: BookTab, label: &str) {
    tabs.spawn((
        BookTabButton(tab),
        Hovered::default(),
        Node {
            padding: UiRect::axes(Val::Px(BOOK_ROW_PAD_X_PX), Val::Px(BOOK_ROW_PAD_Y_PX)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(BOOK_TAB_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(palette::WELL),
        BorderColor::all(palette::SLOT_EDGE),
    ))
    .with_children(|button| {
        button.spawn((
            BookTabLabel(tab),
            Text::new(label),
            Typeface::BodyStrong,
            style::text_font(BOOK_TAB_FONT_PX),
            TextColor(palette::MUTED),
            Pickable::IGNORE,
        ));
    });
}

pub fn spawn_spellbook(mut commands: Commands) {
    if !root_grouped() {
        return;
    }
    let (mut container, pick) = window::top_anchored_container();
    container.display = Display::Flex;
    commands
        .spawn((crate::components::InGameEntity, container, pick))
        .with_children(|screen| {
            let (mut frame, bg, border) = window::window_frame();
            frame.width = Val::Px(BOOK_WIDTH_PX);
            frame.left = Val::Px(BOOK_OFFSET.x);
            frame.top = Val::Px(BOOK_OFFSET.y);
            frame.display = Display::None;
            screen
                .spawn((
                    SpellbookWindow,
                    HudWindow::at(BOOK_OFFSET),
                    HudWindowName("spellbook"),
                    frame,
                    bg,
                    border,
                ))
                .with_children(|p| {
                    window::spawn_title_bar(p, Text::new(BOOK_TITLE));
                    p.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(BOOK_TAB_GAP_PX),
                        margin: UiRect::bottom(Val::Px(BOOK_TAB_BOTTOM_PX)),
                        ..default()
                    })
                    .with_children(|tabs| {
                        for (tab, label) in BOOK_TABS {
                            spawn_tab(tabs, tab, label);
                        }
                    });
                    p.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(BOOK_GAP_PX),
                        ..default()
                    })
                    .with_children(|body| {
                        body.spawn((
                            BookList,
                            HudScrollList,
                            RelativeCursorPosition::default(),
                            ScrollPosition::default(),
                            Node {
                                flex_direction: FlexDirection::Column,
                                width: Val::Px(BOOK_LIST_WIDTH_PX),
                                height: Val::Px(BOOK_LIST_HEIGHT_PX),
                                flex_shrink: 0.0,
                                overflow: Overflow::scroll_y(),
                                ..default()
                            },
                            BackgroundColor(palette::WELL),
                        ));
                        body.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            flex_grow: 1.0,
                            min_width: Val::Px(0.0),
                            ..default()
                        })
                        .with_children(|detail| {
                            detail.spawn((
                                BookDetailName,
                                Text::new(BOOK_NO_SELECTION),
                                Typeface::Heading,
                                style::text_font(BOOK_NAME_FONT_PX),
                                TextColor(palette::TITLE_TEXT),
                                Node {
                                    margin: UiRect::bottom(Val::Px(BOOK_NAME_BOTTOM_PX)),
                                    ..default()
                                },
                            ));
                            detail.spawn((
                                BookDetailHelp,
                                Text::new(""),
                                Typeface::Body,
                                style::text_font(BOOK_ROW_FONT_PX),
                                TextColor(palette::TEXT),
                                Node {
                                    margin: UiRect::bottom(Val::Px(BOOK_HELP_BOTTOM_PX)),
                                    display: Display::None,
                                    ..default()
                                },
                            ));
                            detail
                                .spawn((
                                    BookDetailFacts,
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(BOOK_FACT_GAP_PX),
                                        ..default()
                                    },
                                ))
                                .with_children(spawn_fact_lines);
                            detail
                                .spawn((
                                    BookAddButton,
                                    Hovered::default(),
                                    Node {
                                        align_self: AlignSelf::FlexStart,
                                        margin: UiRect::top(Val::Px(BOOK_HINT_TOP_PX)),
                                        padding: UiRect::axes(
                                            Val::Px(BOOK_ROW_PAD_X_PX),
                                            Val::Px(BOOK_ROW_PAD_Y_PX),
                                        ),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(
                                            BOOK_TAB_RADIUS_PX,
                                        )),
                                        ..default()
                                    },
                                    BackgroundColor(palette::TITLE_BAR_BG),
                                    BorderColor::all(palette::EDGE),
                                ))
                                .with_children(|button| {
                                    button.spawn((
                                        Text::new(BOOK_ADD_LABEL),
                                        Typeface::BodyStrong,
                                        style::text_font(BOOK_TAB_FONT_PX),
                                        TextColor(palette::TITLE_TEXT),
                                        Pickable::IGNORE,
                                    ));
                                });
                            detail.spawn((
                                Text::new(BOOK_HINT),
                                Typeface::Body,
                                style::text_font(BOOK_HINT_FONT_PX),
                                TextColor(palette::FAINT),
                                Node {
                                    margin: UiRect::top(Val::Px(BOOK_HINT_TOP_PX)),
                                    ..default()
                                },
                            ));
                        });
                    });
                });
        });
}

fn row_colour(state: BookState) -> Color {
    match state {
        BookState::Ready => palette::TEXT,
        BookState::LevelTooLow | BookState::MainJobOnly => palette::FAINT,
        BookState::NotLearned => palette::MUTED,
    }
}

const BOOK_ICON_PX: f32 = 16.0;
const BOOK_ICON_GAP_PX: f32 = 6.0;
const BOOK_ICON_RADIUS_PX: f32 = 2.0;

fn spawn_rows(list: &mut ChildSpawnerCommands, rows: &[BookRow], images: &[Option<Handle<Image>>]) {
    if rows.is_empty() {
        list.spawn((
            Text::new(BOOK_EMPTY_TEXT),
            Typeface::Body,
            style::text_font(BOOK_ROW_FONT_PX),
            TextColor(palette::MUTED),
            Node {
                margin: UiRect::all(Val::Px(BOOK_ROW_PAD_X_PX)),
                ..default()
            },
        ));
        return;
    }
    for (row, image) in rows.iter().zip(images) {
        let colour = row_colour(row.state);
        let cell = |text: String, face: Typeface, colour: Color, width: Val| {
            (
                Text::new(text),
                face,
                style::text_font(BOOK_ROW_FONT_PX),
                TextColor(colour),
                Node {
                    width,
                    flex_shrink: 0.0,
                    ..default()
                },
                Pickable::IGNORE,
            )
        };
        list.spawn((
            BookRowNode(row.action.clone()),
            SlotActionSource(row.action.clone()),
            Hovered::default(),
            Node {
                flex_direction: FlexDirection::Row,
                padding: UiRect::axes(Val::Px(BOOK_ROW_PAD_X_PX), Val::Px(BOOK_ROW_PAD_Y_PX)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_children(|line| {
            let mut picture = line.spawn((
                Node {
                    width: Val::Px(BOOK_ICON_PX),
                    height: Val::Px(BOOK_ICON_PX),
                    margin: UiRect::right(Val::Px(BOOK_ICON_GAP_PX)),
                    flex_shrink: 0.0,
                    border_radius: BorderRadius::all(Val::Px(BOOK_ICON_RADIUS_PX)),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            match image {
                Some(handle) => {
                    picture.insert(ImageNode::new(handle.clone()));
                }
                None => {
                    let tile = crate::hud::action_bar::tile_colour(row.action.icon());
                    picture.insert(BackgroundColor(tile));
                }
            }
            let level = row
                .level
                .map_or_else(|| BOOK_NO_LEVEL.to_string(), |level| level.to_string());
            let job = row
                .job
                .and_then(|job| ffxi_vocab::job_names::abbrev(u16::from(job)))
                .unwrap_or_default();
            let job_colour = if row.support {
                palette::FAINT
            } else {
                palette::MUTED
            };
            line.spawn(cell(
                job.to_string(),
                Typeface::Body,
                job_colour,
                Val::Px(BOOK_JOB_WIDTH_PX),
            ));
            line.spawn(cell(
                level,
                Typeface::BodyStrong,
                palette::HEADING,
                Val::Px(BOOK_LEVEL_WIDTH_PX),
            ));
            line.spawn((
                Text::new(row.name.clone()),
                Typeface::Body,
                style::text_font(BOOK_ROW_FONT_PX),
                TextColor(colour),
                Node {
                    flex_grow: 1.0,
                    min_width: Val::Px(0.0),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            line.spawn(cell(
                row.cost.clone(),
                Typeface::Body,
                palette::MUTED,
                Val::Px(BOOK_COST_WIDTH_PX),
            ));
        });
    }
}

/// The most facts that `book_details` gives for one entry.
const BOOK_FACT_LINES: usize = 8;

/// A line of the facts. Each line stays while the window lives, so a new selection changes the
/// texts and does not move the layout.
#[derive(Component)]
pub struct BookFactLine(usize);

#[derive(Component)]
pub struct BookFactText {
    line: usize,
    value: bool,
}

fn spawn_fact_lines(facts_node: &mut ChildSpawnerCommands) {
    for index in 0..BOOK_FACT_LINES {
        facts_node
            .spawn((
                BookFactLine(index),
                Node {
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    display: Display::None,
                    ..default()
                },
            ))
            .with_children(|line| {
                line.spawn((
                    BookFactText {
                        line: index,
                        value: false,
                    },
                    Text::new(""),
                    Typeface::Body,
                    style::text_font(BOOK_ROW_FONT_PX),
                    TextColor(palette::MUTED),
                ));
                line.spawn((
                    BookFactText {
                        line: index,
                        value: true,
                    },
                    Text::new(""),
                    Typeface::BodyStrong,
                    style::text_font(BOOK_ROW_FONT_PX),
                    TextColor(palette::TEXT),
                ));
            });
    }
}

/// The key and the bar button open and close the spellbook.
pub fn spellbook_toggle_system(
    keys: Res<ButtonInput<KeyCode>>,
    bindings: Res<Bindings>,
    mode: Res<InputMode>,
    mut requests: MessageReader<SpellbookToggle>,
    mut book: ResMut<Spellbook>,
) {
    if !root_grouped() {
        requests.clear();
        return;
    }
    let mut toggles = requests.read().count();
    let key_free = !bindings
        .iter()
        .any(|(_, bind)| bind == KeyBind::new(SPELLBOOK_KEY));
    if key_free && matches!(*mode, InputMode::World) && keys.just_pressed(SPELLBOOK_KEY) {
        toggles += 1;
    }
    if toggles % 2 == 1 {
        book.open = !book.open;
    }
}

/// Shows the spellbook, and builds its list and its facts again when they change.
pub fn update_spellbook(
    book: Res<Spellbook>,
    state: Res<SceneState>,
    mut loader: crate::hud::action_bar::SlotIconLoader,
    mut layers: ResMut<window::HudWindowStack>,
    mut window_q: Query<(Entity, &mut Node), With<SpellbookWindow>>,
    mut list_q: Query<(Entity, &mut ScrollPosition), With<BookList>>,
    mut fact_lines: Query<(&BookFactLine, &mut Node), Without<SpellbookWindow>>,
    mut fact_texts: Query<(&BookFactText, &mut Text), Without<BookDetailName>>,
    mut name_q: Query<&mut Text, (With<BookDetailName>, Without<BookDetailHelp>)>,
    help: Res<ActionHelp>,
    mut help_q: Query<
        (&mut Text, &mut Node),
        (
            With<BookDetailHelp>,
            Without<BookDetailName>,
            Without<BookFactText>,
            Without<BookFactLine>,
            Without<SpellbookWindow>,
        ),
    >,
    mut tabs: Query<(&BookTabLabel, &mut TextColor)>,
    mut rows_q: Query<(&BookRowNode, &Hovered, &mut BackgroundColor)>,
    mut shown: Local<Option<(BookTab, Vec<BookRow>)>>,
    mut detailed: Local<Option<Option<BookRow>>>,
    mut commands: Commands,
) {
    let Ok((window, mut node)) = window_q.single_mut() else {
        *shown = None;
        *detailed = None;
        return;
    };
    if !book.open {
        if node.display != Display::None {
            node.display = Display::None;
        }
        *shown = None;
        *detailed = None;
        return;
    }
    if node.display != Display::Flex {
        node.display = Display::Flex;
        commands.entity(window).insert(GlobalZIndex(layers.raise()));
    }
    for (tab, mut colour) in &mut tabs {
        let want = if tab.0 == book.tab {
            palette::SELECT_TEXT
        } else {
            palette::MUTED
        };
        if colour.0 != want {
            colour.0 = want;
        }
    }
    for (row, hovered, mut background) in &mut rows_q {
        let want = if book.selected.as_ref() == Some(&row.0) {
            palette::SELECT_BG
        } else if hovered.0 {
            palette::TITLE_BAR_BG
        } else {
            Color::NONE
        };
        if background.0 != want {
            background.0 = want;
        }
    }
    let rows = book_rows(book.tab, &state.snapshot);
    let selected = book
        .selected
        .as_ref()
        .and_then(|action| rows.iter().find(|row| row.action == *action))
        .cloned();
    if detailed.as_ref() != Some(&selected) {
        if let Ok(mut text) = name_q.single_mut() {
            **text = selected
                .as_ref()
                .map_or_else(|| BOOK_NO_SELECTION.to_string(), |row| row.name.clone());
        }
        if let Ok((mut text, mut node)) = help_q.single_mut() {
            let want = selected
                .as_ref()
                .and_then(|row| help.lookup(&row.action))
                .unwrap_or("");
            if **text != want {
                **text = want.to_string();
            }
            let display = if want.is_empty() {
                Display::None
            } else {
                Display::Flex
            };
            if node.display != display {
                node.display = display;
            }
        }
        let facts = selected.as_ref().map(book_details).unwrap_or_default();
        for (line, mut node) in &mut fact_lines {
            let display = if line.0 < facts.len() {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
        }
        for (part, mut text) in &mut fact_texts {
            let want =
                facts.get(part.line).map_or(
                    "",
                    |(label, value)| {
                        if part.value {
                            value.as_str()
                        } else {
                            label
                        }
                    },
                );
            if **text != want {
                **text = want.to_string();
            }
        }
        *detailed = Some(selected);
    }
    if shown
        .as_ref()
        .is_some_and(|(tab, built)| *tab == book.tab && *built == rows)
    {
        return;
    }
    if let Ok((list, mut scroll)) = list_q.single_mut() {
        if shown.as_ref().is_none_or(|(tab, _)| *tab != book.tab) {
            *scroll = ScrollPosition::default();
        }
        let images: Vec<Option<Handle<Image>>> = rows
            .iter()
            .map(|row| loader.image(row.action.icon()))
            .collect();
        commands
            .entity(list)
            .despawn_related::<Children>()
            .with_children(|list| spawn_rows(list, &rows, &images));
    }
    *shown = Some((book.tab, rows));
}

/// A click selects a row or a tab. The add button puts the selected entry in the first empty slot.
pub fn spellbook_pointer_system(
    mut clicks: MessageReader<PointerClick>,
    mut closes: MessageReader<HudWindowCloseRequested>,
    windows: Query<(), With<SpellbookWindow>>,
    rows: Query<&BookRowNode>,
    tab_buttons: Query<&BookTabButton>,
    add_buttons: Query<(), With<BookAddButton>>,
    mut book: ResMut<Spellbook>,
    mut bar: ResMut<ActionBar>,
) {
    if closes.read().any(|close| windows.contains(close.window)) {
        book.open = false;
    }
    for click in clicks.read() {
        if click.button != PointerButton::Primary || !book.open {
            continue;
        }
        if let Ok(row) = rows.get(click.entity) {
            if book.selected.as_ref() != Some(&row.0) {
                book.selected = Some(row.0.clone());
            }
        } else if let Ok(tab) = tab_buttons.get(click.entity) {
            if book.tab != tab.0 {
                book.tab = tab.0;
                book.selected = None;
            }
        } else if add_buttons.contains(click.entity) {
            let Some(action) = book.selected.clone() else {
                continue;
            };
            if let Some(slot) = bar.slots.iter().position(Option::is_none) {
                bar.slots[slot] = Some(action);
            }
        }
    }
}

/// The wheel scrolls the list under the pointer, and the camera does not zoom from that wheel
/// motion.
pub fn hud_list_wheel_system(
    mut wheel: MessageReader<MouseWheel>,
    mut lists: Query<(&RelativeCursorPosition, &mut ScrollPosition), With<HudScrollList>>,
    mut pointer: ResMut<MousePointer>,
) {
    let notches: f32 = wheel.read().map(|event| event.y).sum();
    if notches == 0.0 {
        return;
    }
    for (cursor, mut scroll) in &mut lists {
        if cursor.cursor_over() {
            scroll.y = (scroll.y - notches * BOOK_WHEEL_STEP_PX).max(0.0);
            pointer.wheel = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WARRIOR: u8 = 1;
    const WHITE_MAGE: u8 = 3;
    const SELF_ID: u32 = 7;
    const CURE: u16 = 1;
    const PROVOKE: u16 = 35;
    const MIGHTY_STRIKES: u16 = 16;

    fn snapshot(main: (u8, u8), sub: (u8, u8)) -> kuluu_snapshot::SceneSnapshot {
        let me = kuluu_snapshot::PartyMember {
            id: SELF_ID,
            act_index: 1,
            name: None,
            hp: 1,
            mp: 0,
            tp: 0,
            hp_pct: 100,
            mp_pct: 0,
            zone_no: 1,
            main_job: main.0,
            main_job_lv: main.1,
            sub_job: sub.0,
            sub_job_lv: sub.1,
            is_party_leader: false,
            is_alliance_leader: false,
            party_no: 0,
            in_mog_house: false,
        };
        kuluu_snapshot::SceneSnapshot {
            self_char_id: Some(SELF_ID),
            party: vec![me],
            ..Default::default()
        }
    }

    #[test]
    fn abilities_show_in_level_order_with_the_state_of_each() {
        let mut snap = snapshot((WARRIOR, 1), (0, 0));
        snap.job_abilities_known = vec![MIGHTY_STRIKES];
        let rows = book_rows(BookTab::Abilities, &snap);
        assert_eq!(rows[0].action, SlotAction::Ability(MIGHTY_STRIKES));
        assert_eq!(rows[0].state, BookState::Ready);
        let provoke = rows
            .iter()
            .find(|row| row.action == SlotAction::Ability(PROVOKE))
            .unwrap();
        assert_eq!(provoke.level, Some(5));
        assert_eq!(provoke.cost, "30s");
        assert_eq!(provoke.state, BookState::LevelTooLow);
    }

    #[test]
    fn a_spell_of_the_level_that_is_not_learned_shows_as_not_learned() {
        let mut snap = snapshot((WHITE_MAGE, 1), (0, 0));
        let cure = |snap: &kuluu_snapshot::SceneSnapshot| {
            book_rows(BookTab::Magic, snap)
                .into_iter()
                .find(|row| row.action == SlotAction::Spell(CURE))
                .unwrap()
        };
        assert_eq!(cure(&snap).state, BookState::NotLearned);
        snap.spells_known = vec![CURE];
        assert_eq!(cure(&snap).state, BookState::Ready);
        assert_eq!(cure(&snap).cost, "8 MP");
    }

    #[test]
    fn the_support_job_adds_its_entries_with_its_name() {
        let snap = snapshot((WARRIOR, 10), (WHITE_MAGE, 5));
        let rows = book_rows(BookTab::Magic, &snap);
        let cure = rows
            .iter()
            .find(|row| row.action == SlotAction::Spell(CURE))
            .unwrap();
        assert_eq!((cure.job, cure.support), (Some(WHITE_MAGE), true));
        assert!(book_details(cure).contains(&("Job", "White Mage (support job)".to_string())));
    }

    #[test]
    fn the_support_job_shows_no_entry_above_its_highest_level() {
        let snap = snapshot((WHITE_MAGE, 99), (WARRIOR, 49));
        let rows = book_rows(BookTab::Abilities, &snap);
        let highest = rows
            .iter()
            .filter(|row| row.support)
            .filter_map(|row| row.level)
            .max()
            .unwrap();
        assert!(highest <= ffxi_vocab::job_book::MAX_SUPPORT_JOB_LEVEL);
    }

    #[test]
    fn a_two_hour_ability_of_the_support_job_is_main_job_only() {
        let snap = snapshot((WHITE_MAGE, 10), (WARRIOR, 5));
        let rows = book_rows(BookTab::Abilities, &snap);
        let strikes = rows
            .iter()
            .find(|row| row.action == SlotAction::Ability(MIGHTY_STRIKES))
            .unwrap();
        assert_eq!(strikes.state, BookState::MainJobOnly);
    }

    #[test]
    fn an_entry_of_the_two_jobs_shows_for_the_job_that_can_use_it() {
        let mut snap = snapshot((WARRIOR, 10), (WHITE_MAGE, 5));
        snap.spells_known = vec![CURE];
        let rows = book_rows(BookTab::Magic, &snap);
        let cures = rows
            .iter()
            .filter(|row| row.action == SlotAction::Spell(CURE))
            .count();
        assert_eq!(cures, 1);
    }

    #[test]
    fn the_facts_of_a_spell_give_its_cost_and_times() {
        let mut snap = snapshot((WHITE_MAGE, 1), (0, 0));
        snap.spells_known = vec![CURE];
        let rows = book_rows(BookTab::Magic, &snap);
        let cure = rows
            .iter()
            .find(|row| row.action == SlotAction::Spell(CURE))
            .unwrap();
        let facts = book_details(cure);
        assert!(facts.contains(&("MP cost", "8".to_string())));
        assert!(facts.contains(&("Cast time", "2.0s".to_string())));
        assert!(facts.contains(&("Element", "Light".to_string())));
        assert!(facts.contains(&("Status", "Ready to use".to_string())));
    }
}
