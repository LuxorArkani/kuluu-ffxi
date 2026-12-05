//! A kit for windows with lists. Tier: client-only.
//!
//! A window is a type that implements [`Panel`]. It gives a [`View`]: the
//! title, the tabs, up to three lists that scroll, and lines above and below
//! them. Each part that the player can click has an action of the window. The
//! kit draws the view, and it makes a line again only when that line changed.
//! It also has the close button, the key of the window, Escape, the wheel and
//! the text fields.

use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::action_bar::{tile_colour, SlotAction, SlotIcon, SlotIconLoader};
use kuluu_render::hud::style::text_font;
use kuluu_render::minimap::retail::MapCalibration;
use kuluu_render::{MousePointer, SceneState, Target};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::SceneSnapshot;

use crate::chat::{Chat, Commander};
use crate::library::Library;
use crate::map::grid_label;
use crate::options::{Options, WindowAsks, WindowInput, WindowKey};
use crate::targeting::Notice;
use crate::texts::Texts;
use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const WINDOW_PAD_PX: f32 = 14.0;
const WINDOW_GAP_PX: f32 = 8.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 8.0;
const HALF_PERCENT: f32 = 50.0;
const PERCENT_FULL: f32 = 100.0;
const TITLE_FONT_PX: f32 = 18.0;
pub const FONT_PX: f32 = 13.0;
const HINT_FONT_PX: f32 = 12.0;
const HINT_HEIGHT_PX: f32 = 32.0;
/// The width of one character, as a part of the size of the font. Each character of the font has
/// the same width.
const CHAR_WIDTH: f32 = 0.6;
const LINE_HEIGHT_PX: f32 = 27.0;
const LINE_PAD_X_PX: f32 = 8.0;
const LINE_GAP_PX: f32 = 8.0;
const LINE_RADIUS_PX: f32 = 4.0;
const ICON_PX: f32 = 22.0;
const BAR_HEIGHT_PX: f32 = 13.0;
const BUTTON_PAD_X_PX: f32 = 9.0;
const BUTTON_PAD_Y_PX: f32 = 3.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const TAB_GAP_PX: f32 = 4.0;
const FIELD_WIDTH_PX: f32 = 220.0;
/// A field without a text is as high as one with a text.
const FIELD_HEIGHT_PX: f32 = 24.0;
const FIELD_MAX_CHARS: usize = 120;
const SCROLL_WIDTH_PX: f32 = 5.0;
const SCROLL_MIN_PERCENT: f32 = 6.0;
const MAX_PANES: usize = 3;
/// One step of the wheel moves a list by this many lines.
const WHEEL_LINES: usize = 3;
/// The kit asks an open window for its view this often, and at each click.
const VIEW_SECS: f64 = 0.1;
const CARET: &str = "_";
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const BUTTON_PICKED: Color = Color::srgba(0.98, 0.86, 0.52, 0.22);
const LINE_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.07);
const LINE_PICKED: Color = Color::srgba(0.71, 0.64, 0.48, 0.30);
const SCROLL_THUMB: Color = Color::srgba(1.0, 1.0, 1.0, 0.25);

/// What a window can read.
#[derive(SystemParam)]
pub struct Game<'w> {
    pub scene: Res<'w, SceneState>,
    pub options: Res<'w, Options>,
    pub target: Res<'w, Target>,
    pub library: Res<'w, Library>,
    pub texts: Res<'w, Texts>,
    maps: Res<'w, MapCalibration>,
    time: Res<'w, Time<Real>>,
}

impl Game<'_> {
    pub fn snap(&self) -> &SceneSnapshot {
        &self.scene.snapshot
    }

    pub fn now(&self) -> f64 {
        self.time.elapsed_secs_f64()
    }

    /// The name of an item and the lines about it.
    pub fn item_text(&self, item_no: u16) -> (String, Vec<String>) {
        self.texts.item(item_no, self.snap())
    }

    /// The part of the map that a place is in, as in "(H-9)". The place has the axes of the server.
    pub fn grid_place(&self, zone: u16, x: f64, z: f64) -> Option<String> {
        self.maps
            .grid_place(zone, Vec2::new(x as f32, -z as f32))
            .map(|(column, row)| grid_label(column, row))
    }
}

/// What a window asks the program to do.
#[derive(Debug, Default)]
pub struct Asks {
    pub commands: Vec<AgentCommand>,
    pub notice: Option<String>,
    pub target: Option<u32>,
    pub options: Option<Options>,
    pub open: Option<WindowKey>,
    /// The enemy whose details the player wants to see.
    pub look: Option<u32>,
    /// Command lines, as from the chat line.
    pub run: Vec<String>,
    /// The start of a chat line that the player then ends.
    pub write: Option<String>,
    /// A command line for a slot of the action bar.
    pub bar: Option<(usize, String)>,
}

impl Asks {
    pub fn send(&mut self, command: AgentCommand) {
        self.commands.push(command);
    }

    /// Sends a request to the server modules of Arkanum.
    pub fn server(&mut self, request: CompanionRequest) {
        self.commands.push(AgentCommand::Companion { request });
    }

    pub fn tell(&mut self, text: impl Into<String>) {
        self.notice = Some(text.into());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Width {
    /// As wide as its text.
    #[default]
    Fit,
    /// The space that the other cells do not use.
    Rest,
    /// This many characters.
    Chars(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cell<A> {
    Text {
        text: String,
        tint: Color,
        width: Width,
        right: bool,
    },
    Button {
        label: String,
        act: A,
        picked: bool,
    },
    Icon(SlotIcon),
    Bar {
        part: f32,
        tint: Color,
        label: String,
        width: Width,
    },
    /// A text that the player can type. The action is the name of the field.
    Field {
        act: A,
        text: String,
        hint: &'static str,
        width: Width,
    },
}

/// One line of a window.
#[derive(Debug, Clone, PartialEq)]
pub struct Line<A> {
    cells: Vec<Cell<A>>,
    /// A left click on the line.
    act: Option<A>,
    /// A right click on the line.
    right: Option<A>,
    picked: bool,
    tip: String,
}

impl<A> Default for Line<A> {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            act: None,
            right: None,
            picked: false,
            tip: String::new(),
        }
    }
}

impl<A: Clone> Line<A> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn heading(text: impl Into<String>) -> Self {
        Self::new().tinted(text, palette::NOTICE)
    }

    pub fn note(text: impl Into<String>) -> Self {
        Self::new().tinted(text, palette::MUTED)
    }

    pub fn text(self, text: impl Into<String>) -> Self {
        self.tinted(text, palette::TEXT)
    }

    pub fn tinted(self, text: impl Into<String>, tint: Color) -> Self {
        self.wide(text, tint, Width::Fit)
    }

    pub fn wide(mut self, text: impl Into<String>, tint: Color, width: Width) -> Self {
        self.cells.push(Cell::Text {
            text: text.into(),
            tint,
            width,
            right: false,
        });
        self
    }

    /// A number at the right side of its column.
    pub fn number(mut self, text: impl Into<String>, tint: Color, chars: usize) -> Self {
        self.cells.push(Cell::Text {
            text: text.into(),
            tint,
            width: Width::Chars(chars),
            right: true,
        });
        self
    }

    pub fn button(self, label: impl Into<String>, act: A) -> Self {
        self.choice(label, act, false)
    }

    pub fn choice(mut self, label: impl Into<String>, act: A, picked: bool) -> Self {
        self.cells.push(Cell::Button {
            label: label.into(),
            act,
            picked,
        });
        self
    }

    /// The button, only when it can be used.
    pub fn button_if(self, shown: bool, label: impl Into<String>, act: A) -> Self {
        if shown {
            self.button(label, act)
        } else {
            self
        }
    }

    pub fn item(self, item_no: u16) -> Self {
        self.icon(SlotIcon::Item(item_no))
    }

    pub fn icon(mut self, icon: SlotIcon) -> Self {
        self.cells.push(Cell::Icon(icon));
        self
    }

    pub fn bar(mut self, part: f32, tint: Color, label: impl Into<String>, width: Width) -> Self {
        self.cells.push(Cell::Bar {
            part,
            tint,
            label: label.into(),
            width,
        });
        self
    }

    pub fn field(mut self, act: A, text: &str, hint: &'static str, width: Width) -> Self {
        self.cells.push(Cell::Field {
            act,
            text: text.to_string(),
            hint,
            width,
        });
        self
    }

    pub fn on_click(mut self, act: A) -> Self {
        self.act = Some(act);
        self
    }

    pub fn on_right(mut self, act: A) -> Self {
        self.right = Some(act);
        self
    }

    pub fn picked(mut self, picked: bool) -> Self {
        self.picked = picked;
        self
    }

    /// The text at the foot of the window while the pointer is on the line.
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }
}

/// The lines of a text that is not wider than this many characters.
pub fn paragraph<A: Clone>(text: &str, chars: usize, tint: Color) -> Vec<Line<A>> {
    wrap(text, chars)
        .into_iter()
        .map(|line| Line::new().tinted(line, tint))
        .collect()
}

fn wrap(text: &str, chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.lines() {
        let mut line = String::new();
        for word in part.split_whitespace() {
            let long = line.chars().count() + 1 + word.chars().count() > chars;
            if long && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    lines
}

/// The number of characters of a line in a list of this width.
pub fn chars_in(width_px: f32) -> usize {
    ((width_px - 2.0 * LINE_PAD_X_PX - SCROLL_WIDTH_PX) / (FONT_PX * CHAR_WIDTH)) as usize
}

/// A list that scrolls.
#[derive(Debug, Clone, PartialEq)]
pub struct Pane<A> {
    pub width: f32,
    /// The number of lines that show at one time.
    pub shown: usize,
    pub lines: Vec<Line<A>>,
    /// The list goes to its start when this value changes.
    pub subject: u64,
}

impl<A> Pane<A> {
    pub fn new(width: f32, shown: usize, lines: Vec<Line<A>>) -> Self {
        Self {
            width,
            shown,
            lines,
            subject: 0,
        }
    }

    pub fn about(mut self, subject: u64) -> Self {
        self.subject = subject;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct View<A> {
    pub title: String,
    /// The label, the action and if it is the open one.
    pub tabs: Vec<(String, A, bool)>,
    pub top: Vec<Line<A>>,
    pub panes: Vec<Pane<A>>,
    pub foot: Vec<Line<A>>,
    pub hint: String,
}

impl<A> View<A> {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            tabs: Vec::new(),
            top: Vec::new(),
            panes: Vec::new(),
            foot: Vec::new(),
            hint: String::new(),
        }
    }
}

/// The state of a window, and what it shows and does.
pub trait Panel: Resource<Mutability = Mutable> + Default {
    type Act: Clone + PartialEq + std::fmt::Debug + Send + Sync + 'static;
    const KEY: WindowKey;
    const WIDTH: f32;

    fn is_open(&self) -> bool;
    fn set_open(&mut self, open: bool);
    fn view(&self, game: &Game) -> View<Self::Act>;
    fn act(&mut self, act: Self::Act, game: &Game, asks: &mut Asks);

    /// The player typed in a field. The text is the new text of the field.
    fn typed(&mut self, _field: Self::Act, _text: String, _game: &Game, _asks: &mut Asks) {}

    /// The player pushed Enter in a field.
    fn entered(&mut self, _field: Self::Act, _game: &Game, _asks: &mut Asks) {}

    /// Runs on each frame, also when the window is closed.
    fn tick(&mut self, _game: &Game, _asks: &mut Asks) {}
}

#[derive(Component, Debug, Clone)]
struct OnLeft<A: Send + Sync + 'static>(A);

#[derive(Component, Debug, Clone)]
struct OnRight<A: Send + Sync + 'static>(A);

/// A text field.
#[derive(Component, Debug, Clone)]
struct FieldOf<A: Send + Sync + 'static>(A);

#[derive(Component)]
struct PaneOf<P: Send + Sync + 'static>(usize, PhantomData<P>);

#[derive(Component)]
struct CloseOf<P: Send + Sync + 'static>(PhantomData<P>);

/// The fill of a part, without the pointer on it and with it.
#[derive(Component, Debug, Clone, Copy)]
pub struct Hover {
    idle: Color,
    over: Color,
}

#[derive(Component, Debug, Clone)]
pub struct Tip(String);

type Drawn<A> = Vec<(Entity, Option<Line<A>>)>;

/// The parts of the window on the screen.
#[derive(Resource)]
struct Parts<P: Panel> {
    root: Entity,
    title: Entity,
    tabs: Entity,
    top: Entity,
    foot: Entity,
    hint: Entity,
    panes: Vec<PaneParts>,
    drawn_title: String,
    drawn_tabs: Vec<(String, P::Act, bool)>,
    drawn_top: Drawn<P::Act>,
    drawn_panes: Vec<Drawn<P::Act>>,
    drawn_foot: Drawn<P::Act>,
    drawn_hint: String,
    scroll: Vec<usize>,
    subject: Vec<u64>,
    /// The lines of each list, and how many of them show.
    sizes: Vec<(usize, usize)>,
    field: Option<P::Act>,
    /// The time of the next view. A click makes it now.
    next_view: f64,
    was_open: bool,
}

struct PaneParts {
    root: Entity,
    list: Entity,
    thumb: Entity,
}

fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(gap),
        ..default()
    }
}

fn spawn_panel<P: Panel>(mut commands: Commands) {
    let home = Vec2::new(-P::WIDTH / 2.0, P::KEY.home_top());
    let root = commands
        .spawn((
            UiBlock,
            Movable::at(P::KEY.name(), home),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Percent(HALF_PERCENT),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                width: Val::Px(P::WIDTH),
                padding: UiRect::all(Val::Px(WINDOW_PAD_PX)),
                border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(WINDOW_RADIUS_PX)),
                ..column(WINDOW_GAP_PX)
            },
            BackgroundColor(palette::WINDOW),
            BorderColor::all(palette::EDGE),
            GlobalZIndex(1),
        ))
        .id();
    let header = commands
        .spawn((
            Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let title = commands
        .spawn((
            Text::new(""),
            text_font(TITLE_FONT_PX),
            TextColor(palette::TEXT),
            Pickable::IGNORE,
        ))
        .id();
    let close = commands
        .spawn((CloseOf::<P>(PhantomData), button_parts("X", false)))
        .id();
    commands.entity(header).add_children(&[title, close]);
    let tabs = commands
        .spawn((
            Node {
                display: Display::None,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(TAB_GAP_PX),
                row_gap: Val::Px(TAB_GAP_PX),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let top = commands.spawn((column(0.0), Pickable::IGNORE)).id();
    let body = commands
        .spawn((
            Node {
                column_gap: Val::Px(WINDOW_GAP_PX),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let foot = commands.spawn((column(0.0), Pickable::IGNORE)).id();
    let hint = commands
        .spawn((
            Text::new(""),
            text_font(HINT_FONT_PX),
            TextColor(palette::MUTED),
            Node {
                min_height: Val::Px(HINT_HEIGHT_PX),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let mut panes = Vec::new();
    for place in 0..MAX_PANES {
        let pane = commands
            .spawn((
                PaneOf::<P>(place, PhantomData),
                Node {
                    display: Display::None,
                    flex_shrink: 0.0,
                    overflow: Overflow::clip(),
                    border_radius: BorderRadius::all(Val::Px(LINE_RADIUS_PX)),
                    ..default()
                },
                BackgroundColor(palette::WELL),
            ))
            .id();
        let list = commands
            .spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: Val::Px(0.0),
                    min_width: Val::Px(0.0),
                    ..column(0.0)
                },
                Pickable::IGNORE,
            ))
            .id();
        let track = commands
            .spawn((
                Node {
                    width: Val::Px(SCROLL_WIDTH_PX),
                    flex_shrink: 0.0,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .id();
        let thumb = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(PERCENT_FULL),
                    border_radius: BorderRadius::all(Val::Px(SCROLL_WIDTH_PX)),
                    ..default()
                },
                BackgroundColor(SCROLL_THUMB),
                Pickable::IGNORE,
            ))
            .id();
        commands.entity(track).add_child(thumb);
        commands.entity(pane).add_children(&[list, track]);
        commands.entity(body).add_child(pane);
        panes.push(PaneParts {
            root: pane,
            list,
            thumb,
        });
    }
    commands
        .entity(root)
        .add_children(&[header, tabs, top, body, foot, hint]);
    commands.insert_resource(Parts::<P> {
        root,
        title,
        tabs,
        top,
        foot,
        hint,
        panes,
        drawn_title: String::new(),
        drawn_tabs: Vec::new(),
        drawn_top: Vec::new(),
        drawn_panes: (0..MAX_PANES).map(|_| Vec::new()).collect(),
        drawn_foot: Vec::new(),
        drawn_hint: String::new(),
        scroll: vec![0; MAX_PANES],
        subject: vec![0; MAX_PANES],
        sizes: vec![(0, 0); MAX_PANES],
        field: None,
        next_view: 0.0,
        was_open: false,
    });
}

fn button_parts(label: &str, picked: bool) -> impl Bundle {
    let idle = if picked { BUTTON_PICKED } else { BUTTON_IDLE };
    (
        Node {
            padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
            flex_shrink: 0.0,
            ..default()
        },
        Hover {
            idle,
            over: BUTTON_HOVER,
        },
        BackgroundColor(idle),
        Text::new(label),
        text_font(FONT_PX),
        TextColor(palette::TEXT),
    )
}

fn sized(width: Width) -> Node {
    match width {
        Width::Fit => Node {
            flex_shrink: 0.0,
            ..default()
        },
        Width::Rest => Node {
            flex_grow: 1.0,
            flex_basis: Val::Px(0.0),
            min_width: Val::Px(0.0),
            overflow: Overflow::clip(),
            ..default()
        },
        Width::Chars(chars) => Node {
            width: Val::Px(chars as f32 * FONT_PX * CHAR_WIDTH),
            flex_shrink: 0.0,
            overflow: Overflow::clip(),
            ..default()
        },
    }
}

fn spawn_cell<A: Clone + PartialEq + Send + Sync + 'static>(
    line: &mut ChildSpawnerCommands,
    cell: &Cell<A>,
    field: Option<&A>,
    loader: &mut SlotIconLoader,
) {
    match cell {
        Cell::Text {
            text,
            tint,
            width,
            right,
        } => {
            let justify = if *right {
                JustifyContent::FlexEnd
            } else {
                JustifyContent::FlexStart
            };
            line.spawn((
                Node {
                    justify_content: justify,
                    ..sized(*width)
                },
                Pickable::IGNORE,
            ))
            .with_children(|place| {
                place.spawn((
                    Text::new(text.clone()),
                    TextLayout::no_wrap(),
                    text_font(FONT_PX),
                    TextColor(*tint),
                    Node {
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            });
        }
        Cell::Button { label, act, picked } => {
            line.spawn((OnLeft(act.clone()), button_parts(label, *picked)));
        }
        Cell::Icon(icon) => {
            let node = Node {
                width: Val::Px(ICON_PX),
                height: Val::Px(ICON_PX),
                flex_shrink: 0.0,
                ..default()
            };
            match loader.image(*icon) {
                Some(image) => line.spawn((ImageNode::new(image), node, Pickable::IGNORE)),
                None => {
                    let fill = match icon {
                        SlotIcon::Tile(_) => tile_colour(*icon),
                        _ => Color::NONE,
                    };
                    line.spawn((node, BackgroundColor(fill), Pickable::IGNORE))
                }
            };
        }
        Cell::Bar {
            part,
            tint,
            label,
            width,
        } => {
            line.spawn((
                Node {
                    height: Val::Px(BAR_HEIGHT_PX),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
                    ..sized(*width)
                },
                BackgroundColor(BUTTON_IDLE),
                Pickable::IGNORE,
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        height: Val::Percent(PERCENT_FULL),
                        width: Val::Percent(part.clamp(0.0, 1.0) * PERCENT_FULL),
                        ..default()
                    },
                    BackgroundColor(*tint),
                    Pickable::IGNORE,
                ));
                bar.spawn((
                    Text::new(label.clone()),
                    text_font(HINT_FONT_PX),
                    TextColor(palette::TEXT),
                    Pickable::IGNORE,
                ));
            });
        }
        Cell::Field {
            act,
            text,
            hint,
            width,
        } => {
            let typing = field == Some(act);
            let (shown, tint) = match (typing, text.is_empty()) {
                (true, _) => (format!("{text}{CARET}"), palette::TEXT),
                (false, true) => (hint.to_string(), palette::MUTED),
                (false, false) => (text.clone(), palette::TEXT),
            };
            let base = match width {
                Width::Fit => Node {
                    width: Val::Px(FIELD_WIDTH_PX),
                    flex_shrink: 0.0,
                    overflow: Overflow::clip(),
                    ..default()
                },
                _ => sized(*width),
            };
            line.spawn((
                FieldOf(act.clone()),
                Node {
                    padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
                    border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
                    border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
                    min_height: Val::Px(FIELD_HEIGHT_PX),
                    ..base
                },
                BackgroundColor(palette::WELL),
                BorderColor::all(if typing { palette::EDGE } else { BUTTON_HOVER }),
            ))
            .with_children(|place| {
                place.spawn((
                    Text::new(shown),
                    TextLayout::no_wrap(),
                    text_font(FONT_PX),
                    TextColor(tint),
                    Pickable::IGNORE,
                ));
            });
        }
    }
}

fn draw_line<A: Clone + PartialEq + Send + Sync + 'static>(
    commands: &mut Commands,
    place: Entity,
    line: &Line<A>,
    field: Option<&A>,
    loader: &mut SlotIconLoader,
) {
    let idle = if line.picked {
        LINE_PICKED
    } else {
        Color::NONE
    };
    let live = line.act.is_some() || line.right.is_some();
    let mut entity = commands.entity(place);
    entity.despawn_related::<Children>();
    entity.remove::<(OnLeft<A>, OnRight<A>, Tip, Hover)>();
    entity.insert((
        Node {
            min_height: Val::Px(LINE_HEIGHT_PX),
            flex_shrink: 0.0,
            padding: UiRect::horizontal(Val::Px(LINE_PAD_X_PX)),
            column_gap: Val::Px(LINE_GAP_PX),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(LINE_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(idle),
    ));
    if live {
        entity.insert(Hover {
            idle,
            over: if line.picked { LINE_PICKED } else { LINE_HOVER },
        });
    }
    if let Some(act) = &line.act {
        entity.insert(OnLeft(act.clone()));
    }
    if let Some(act) = &line.right {
        entity.insert(OnRight(act.clone()));
    }
    if !line.tip.is_empty() {
        entity.insert(Tip(line.tip.clone()));
    }
    entity.with_children(|parent| {
        for cell in &line.cells {
            spawn_cell(parent, cell, field, loader);
        }
    });
}

fn has_field<A: PartialEq>(line: &Line<A>, act: &A) -> bool {
    line.cells
        .iter()
        .any(|cell| matches!(cell, Cell::Field { act: own, .. } if own == act))
}

/// Draws the lines that changed. A field that the player types in is drawn again when the typing
/// starts and ends.
fn draw_lines<A: Clone + PartialEq + Send + Sync + 'static>(
    commands: &mut Commands,
    parent: Entity,
    drawn: &mut Drawn<A>,
    lines: &[Line<A>],
    field: Option<&A>,
    redraw_fields: bool,
    loader: &mut SlotIconLoader,
) {
    while drawn.len() > lines.len() {
        if let Some((place, _)) = drawn.pop() {
            commands.entity(place).despawn();
        }
    }
    while drawn.len() < lines.len() {
        let place = commands.spawn(Node::default()).id();
        commands.entity(parent).add_child(place);
        drawn.push((place, None));
    }
    for ((place, old), line) in drawn.iter_mut().zip(lines) {
        let typed_here = redraw_fields
            && line
                .cells
                .iter()
                .any(|cell| matches!(cell, Cell::Field { .. }));
        if old.as_ref() != Some(line) || typed_here {
            draw_line(commands, *place, line, field, loader);
            *old = Some(line.clone());
        }
    }
}

fn last_scroll(size: (usize, usize)) -> usize {
    size.0.saturating_sub(size.1)
}

fn set_text(texts: &mut Query<&mut Text>, entity: Entity, value: &str) {
    if let Ok(mut text) = texts.get_mut(entity) {
        if text.0 != value {
            text.0 = value.to_string();
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn panel_input<P: Panel>(
    mut typed: MessageReader<KeyboardInput>,
    mut input: WindowInput,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    game: Game,
    lefts: Query<&OnLeft<P::Act>>,
    rights: Query<&OnRight<P::Act>>,
    fields: Query<&FieldOf<P::Act>>,
    lists: Query<&PaneOf<P>>,
    closes: Query<(), With<CloseOf<P>>>,
    mut parts: ResMut<Parts<P>>,
    mut panel: ResMut<P>,
    mut focus: ResMut<TextFocus>,
    mut out: PanelOut,
) {
    let mut asks = Asks::default();
    let was_open = panel.is_open();
    if input.wants(P::KEY, &focus) {
        panel.set_open(!was_open);
    } else if was_open && input.escapes(&focus) {
        // Escape closes the window, and that press does nothing else.
        panel.set_open(false);
        focus.closed_this_frame = true;
    }
    let mut dirty = false;
    if panel.is_open() {
        let left = mouse.just_released(MouseButton::Left)
            && !pointer.left_dragged
            && !pointer.left_drag_ended;
        let right = mouse.just_released(MouseButton::Right)
            && !pointer.right_dragged
            && !pointer.right_drag_ended;
        let pressed_field = under.0.iter().find_map(|e| fields.get(*e).ok());
        if left && under.0.iter().any(|e| closes.contains(*e)) {
            panel.set_open(false);
        } else if let (true, Some(field)) = (left, pressed_field) {
            parts.field = Some(field.0.clone());
            *focus = TextFocus {
                active: true,
                in_window: true,
                closed_this_frame: false,
            };
            dirty = true;
        } else if left || right {
            let act = if left {
                under
                    .0
                    .iter()
                    .find_map(|e| lefts.get(*e).ok())
                    .map(|a| &a.0)
            } else {
                under
                    .0
                    .iter()
                    .find_map(|e| rights.get(*e).ok())
                    .map(|a| &a.0)
            };
            if let Some(act) = act.cloned() {
                panel.act(act, &game, &mut asks);
                dirty = true;
            }
            if parts.field.is_some() {
                parts.field = None;
                *focus = TextFocus::default();
                dirty = true;
            }
        }
        let over = under.0.iter().find_map(|e| lists.get(*e).ok());
        if let (Some(list), true) = (over, pointer.wheel != 0.0) {
            let last = last_scroll(parts.sizes[list.0]);
            let at = &mut parts.scroll[list.0];
            *at = if pointer.wheel < 0.0 {
                at.saturating_add(WHEEL_LINES)
            } else {
                at.saturating_sub(WHEEL_LINES)
            }
            .min(last);
            dirty = true;
        }
    }
    if let Some(field) = parts.field.clone() {
        if !panel.is_open() {
            parts.field = None;
            *focus = TextFocus::default();
        } else {
            let line = parts
                .drawn_top
                .iter()
                .chain(parts.drawn_panes.iter().flatten())
                .chain(&parts.drawn_foot)
                .filter_map(|(_, line)| line.as_ref())
                .find(|line| has_field(line, &field));
            let mut text = line
                .and_then(|line| {
                    line.cells.iter().find_map(|cell| match cell {
                        Cell::Field { act, text, .. } if *act == field => Some(text.clone()),
                        _ => None,
                    })
                })
                .unwrap_or_default();
            let mut changed = false;
            for key in typed.read().filter(|key| key.state.is_pressed()) {
                match &key.logical_key {
                    Key::Escape | Key::Enter => {
                        let enter = key.logical_key == Key::Enter;
                        if changed {
                            panel.typed(field.clone(), text.clone(), &game, &mut asks);
                            changed = false;
                        }
                        if enter {
                            panel.entered(field.clone(), &game, &mut asks);
                        }
                        parts.field = None;
                        *focus = TextFocus {
                            closed_this_frame: true,
                            ..default()
                        };
                        dirty = true;
                        break;
                    }
                    Key::Backspace => {
                        text.pop();
                        changed = true;
                    }
                    Key::Space => {
                        text.push(' ');
                        changed = true;
                    }
                    Key::Character(s) => {
                        text.extend(s.chars().filter(|c| !c.is_control()));
                        changed = true;
                    }
                    _ => {}
                }
            }
            if changed {
                let text = text.chars().take(FIELD_MAX_CHARS).collect();
                panel.typed(field, text, &game, &mut asks);
                dirty = true;
            }
        }
    }
    typed.clear();
    panel.tick(&game, &mut asks);
    if dirty || panel.is_open() != was_open {
        parts.next_view = 0.0;
    }
    out.run(asks, &game);
}

/// Where the asks of a window go.
#[derive(SystemParam)]
pub struct PanelOut<'w> {
    cmd_tx: Option<Res<'w, CommandTx>>,
    notice: ResMut<'w, Notice>,
    changed: ResMut<'w, OptionsAsk>,
    picked: ResMut<'w, TargetAsk>,
    open: ResMut<'w, OpenAsk>,
    look: ResMut<'w, LookAsk>,
    lines: ResMut<'w, LinesAsk>,
}

impl PanelOut<'_> {
    fn run(&mut self, asks: Asks, game: &Game) {
        if let Some(cmd_tx) = self.cmd_tx.as_deref() {
            for command in asks.commands {
                if cmd_tx.0.try_send(command).is_err() {
                    tracing::warn!("a command of a window was not sent");
                }
            }
        }
        if let Some(text) = asks.notice {
            self.notice.show(text, game.now());
        }
        if asks.options.is_some() {
            self.changed.0 = asks.options;
        }
        if asks.open.is_some() {
            self.open.0 = asks.open;
        }
        if asks.target.is_some() {
            self.picked.0 = asks.target;
        }
        if asks.look.is_some() {
            self.look.0 = asks.look;
        }
        if !asks.run.is_empty() || asks.bar.is_some() || asks.write.is_some() {
            self.lines.run.extend(asks.run);
            self.lines.bar = asks.bar;
            self.lines.write = asks.write;
        }
    }
}

#[derive(Resource, Debug, Default)]
pub struct OptionsAsk(Option<Options>);

#[derive(Resource, Debug, Default)]
pub struct TargetAsk(Option<u32>);

#[derive(Resource, Debug, Default)]
pub struct OpenAsk(pub Option<WindowKey>);

#[derive(Resource, Debug, Default)]
pub struct LookAsk(pub Option<u32>);

#[derive(Resource, Debug, Default)]
pub struct LinesAsk {
    run: Vec<String>,
    bar: Option<(usize, String)>,
    write: Option<String>,
}

/// Runs the command lines of the windows.
pub fn run_lines_system(
    mut asks: ResMut<LinesAsk>,
    mut commander: Commander,
    mut chat: ResMut<Chat>,
    mut focus: ResMut<TextFocus>,
) {
    if asks.run.is_empty() && asks.bar.is_none() && asks.write.is_none() {
        return;
    }
    if let Some(line) = asks.write.take() {
        chat.input = line;
        focus.active = true;
        focus.in_window = false;
    }
    for line in asks.run.drain(..) {
        commander.run(&line);
    }
    if let Some((slot, line)) = asks.bar.take() {
        if let Some(place) = commander.bar.slots.get_mut(slot) {
            *place = Some(SlotAction::Command(line));
        }
    }
}

fn take_asks_system(
    mut changed: ResMut<OptionsAsk>,
    mut picked: ResMut<TargetAsk>,
    mut open: ResMut<OpenAsk>,
    mut windows: ResMut<WindowAsks>,
    mut options: ResMut<Options>,
    mut target: ResMut<Target>,
) {
    if let Some(next) = changed.bypass_change_detection().0.take() {
        if *options != next {
            *options = next;
            options.save();
        }
    }
    if let Some(window) = open.bypass_change_detection().0.take() {
        windows.ask(window);
    }
    if let Some(id) = picked.bypass_change_detection().0.take() {
        target.id = Some(id);
    }
}

#[allow(clippy::too_many_arguments)]
fn panel_draw<P: Panel>(
    mut commands: Commands,
    game: Game,
    panel: Res<P>,
    under: Res<UnderPointer>,
    tips: Query<&Tip>,
    mut parts: ResMut<Parts<P>>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
    mut loader: SlotIconLoader,
    mut drawn_field: Local<Option<P::Act>>,
) {
    let open = panel.is_open();
    if open != parts.was_open {
        parts.was_open = open;
        if let Ok(mut node) = nodes.get_mut(parts.root) {
            node.display = if open { Display::Flex } else { Display::None };
        }
    }
    if !open {
        return;
    }
    let parts = &mut *parts;
    if game.now() >= parts.next_view {
        parts.next_view = game.now() + VIEW_SECS;
        let view = panel.view(&game);
        if parts.drawn_title != view.title {
            set_text(&mut texts, parts.title, &view.title);
            parts.drawn_title = view.title;
        }
        if parts.drawn_tabs != view.tabs {
            commands.entity(parts.tabs).despawn_related::<Children>();
            commands.entity(parts.tabs).with_children(|tabs| {
                for (label, act, picked) in &view.tabs {
                    tabs.spawn((OnLeft(act.clone()), button_parts(label, *picked)));
                }
            });
            if let Ok(mut node) = nodes.get_mut(parts.tabs) {
                node.display = if view.tabs.is_empty() {
                    Display::None
                } else {
                    Display::Flex
                };
            }
            parts.drawn_tabs = view.tabs;
        }
        let field = parts.field.as_ref();
        let redraw = *drawn_field != parts.field;
        draw_lines(
            &mut commands,
            parts.top,
            &mut parts.drawn_top,
            &view.top,
            field,
            redraw,
            &mut loader,
        );
        for place in 0..MAX_PANES {
            let pane = view.panes.get(place);
            let Some(pane) = pane else {
                if let Ok(mut node) = nodes.get_mut(parts.panes[place].root) {
                    if node.display != Display::None {
                        node.display = Display::None;
                    }
                }
                continue;
            };
            let size = (pane.lines.len(), pane.shown);
            if parts.subject[place] != pane.subject {
                parts.subject[place] = pane.subject;
                parts.scroll[place] = 0;
            }
            parts.sizes[place] = size;
            parts.scroll[place] = parts.scroll[place].min(last_scroll(size));
            let from = parts.scroll[place];
            let to = (from + pane.shown).min(pane.lines.len());
            draw_lines(
                &mut commands,
                parts.panes[place].list,
                &mut parts.drawn_panes[place],
                &pane.lines[from..to],
                field,
                redraw,
                &mut loader,
            );
            if let Ok(mut node) = nodes.get_mut(parts.panes[place].root) {
                let wanted = (
                    Display::Flex,
                    Val::Px(pane.width),
                    Val::Px(pane.shown as f32 * LINE_HEIGHT_PX),
                );
                if (node.display, node.width, node.height) != wanted {
                    (node.display, node.width, node.height) = wanted;
                }
            }
            if let Ok(mut node) = nodes.get_mut(parts.panes[place].thumb) {
                let count = size.0.max(1) as f32;
                let part = pane.shown as f32 / count * PERCENT_FULL;
                let wanted = (
                    if last_scroll(size) == 0 {
                        Display::None
                    } else {
                        Display::Flex
                    },
                    Val::Percent(part.max(SCROLL_MIN_PERCENT)),
                    Val::Percent(
                        (from as f32 / count * PERCENT_FULL).min(PERCENT_FULL - SCROLL_MIN_PERCENT),
                    ),
                );
                if (node.display, node.height, node.top) != wanted {
                    (node.display, node.height, node.top) = wanted;
                }
            }
        }
        draw_lines(
            &mut commands,
            parts.foot,
            &mut parts.drawn_foot,
            &view.foot,
            field,
            redraw,
            &mut loader,
        );
        if *drawn_field != parts.field {
            *drawn_field = parts.field.clone();
        }
        parts.drawn_hint = view.hint;
    }
    let tip = under.0.iter().find_map(|e| tips.get(*e).ok());
    let hint = tip.map_or(parts.drawn_hint.as_str(), |tip| tip.0.as_str());
    set_text(&mut texts, parts.hint, hint);
}

fn hover_system(
    under: Res<UnderPointer>,
    mut parts: Query<(Entity, &Hover, &mut BackgroundColor)>,
) {
    for (entity, hover, mut fill) in &mut parts {
        let wanted = if under.0.contains(&entity) {
            hover.over
        } else {
            hover.idle
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
}

pub struct PanelKitPlugin;

impl Plugin for PanelKitPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OptionsAsk>()
            .init_resource::<TargetAsk>()
            .init_resource::<OpenAsk>()
            .init_resource::<LookAsk>()
            .init_resource::<LinesAsk>()
            .add_systems(
                Update,
                (
                    hover_system.after(crate::ui::pointer_on_ui_system),
                    take_asks_system.after(PanelSystems),
                ),
            );
    }
}

/// The systems of each window of the kit.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PanelSystems;

pub struct PanelPlugin<P: Panel>(PhantomData<P>);

impl<P: Panel> Default for PanelPlugin<P> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<P: Panel> Plugin for PanelPlugin<P> {
    fn build(&self, app: &mut App) {
        app.init_resource::<P>()
            .add_systems(Startup, spawn_panel::<P>)
            .add_systems(
                Update,
                (panel_input::<P>, panel_draw::<P>)
                    .chain()
                    .in_set(PanelSystems)
                    .run_if(resource_exists::<CommandTx>)
                    .after(crate::chat::chat_input_system)
                    .before(crate::targeting::click_system),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_goes_to_lines_that_are_not_too_wide() {
        assert_eq!(wrap("go to the door", 9), ["go to the", "door"]);
        assert_eq!(wrap("one\n\ntwo", 9), ["one", "", "two"]);
        // A word that is wider than the line has a line of its own.
        assert_eq!(wrap("a verylongword b", 6), ["a", "verylongword", "b"]);
        assert!(wrap("", 9).is_empty());
    }

    #[test]
    fn the_last_scroll_shows_the_last_line_at_the_foot() {
        assert_eq!(last_scroll((10, 4)), 6);
        assert_eq!(last_scroll((3, 4)), 0);
    }
}
