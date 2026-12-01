//! The party window, the focus frame, the context menu, and the invite prompt
//! of the grouped HUD. Tier: client-only.
//!
//! This module draws these parts and reports what the player selected. The
//! client crate sends the party packets.

use bevy::picking::events::{PointerClick, PointerPress};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::hud::menu::root_grouped;
use crate::hud::status_ribbon::{StatusIconCache, StatusIconDatRoot};
use crate::hud::style;
use crate::hud::window::{self, palette, HudWindow, HudWindowName, HudWindowTitleBar};
use crate::input_mode::InputMode;
use crate::keybinds::{Bindings, KeyBind};
use crate::mouse::{HudDragCapture, MousePointer};
use crate::scene::Target;
use crate::snapshot::SceneState;
use crate::ui_font::Typeface;

/// The key that sets the focus to the target, when no action has the key.
const FOCUS_KEY: KeyCode = KeyCode::KeyF;

/// The entity the player keeps as a second target. An action with the focus modifier goes to it.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FocusTarget {
    pub id: Option<u32>,
}

/// What an entry of the context menu or a button of the invite prompt does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextAction {
    Target(u32),
    Invite(u32),
    Check(u32),
    SetFocus(u32),
    ClearFocus,
    Kick(String),
    MakeLeader(String),
    LeaveParty,
    AnswerInvite(bool),
    /// A window of the character of the player.
    OpenWindow(OwnWindow),
}

/// A window that the context menu of the character of the player opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnWindow {
    Character,
    Equipment,
    Items,
    Spellbook,
}

/// The player selected an entry of the context menu, or a button of the invite prompt.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct ContextActionChosen(pub ContextAction);

#[derive(Debug, Clone, PartialEq)]
pub struct ContextMenuState {
    /// The pointer position when the menu opened, in window pixels.
    pub at: Vec2,
    pub title: String,
    pub entries: Vec<(String, ContextAction)>,
}

#[derive(Resource, Debug, Clone, Default)]
pub struct ContextMenu {
    pub open: Option<ContextMenuState>,
}

const MAX_PARTY_ROWS: usize = 6;
/// The zone the server gives for a member in the zone of the character. This is from the
/// packets of an LSB server: s2c 0x0DF GROUP_ATTR has ZoneNo 0 for such a member.
const SAME_ZONE: u16 = 0;
const MAX_ROW_ICONS: usize = 20;

// The status effect ids and the spell ids of the server, vendor/server/data/status_effects.yaml
// and vendor/server/sql/spell_list.sql. Each spell removes the effects next to it.
const SPELL_POISONA: u16 = 14;
const SPELL_PARALYNA: u16 = 15;
const SPELL_BLINDNA: u16 = 16;
const SPELL_SILENA: u16 = 17;
const SPELL_STONA: u16 = 18;
const SPELL_VIRUNA: u16 = 19;
const SPELL_CURSNA: u16 = 20;
const SPELL_ERASE: u16 = 143;
const CURE_SPELLS: &[(u16, &[u16])] = &[
    (SPELL_POISONA, &[3]),
    (SPELL_PARALYNA, &[4]),
    (SPELL_BLINDNA, &[5]),
    (SPELL_SILENA, &[6]),
    (SPELL_STONA, &[7]),
    (SPELL_VIRUNA, &[8, 31]),
    (SPELL_CURSNA, &[9, 15, 20, 30]),
];

/// The spell that removes the status effect, when a spell does.
pub fn removal_spell(effect: u16) -> Option<u16> {
    CURE_SPELLS
        .iter()
        .find(|(_, effects)| effects.contains(&effect))
        .map(|(spell, _)| *spell)
        .or_else(|| {
            let erasable = ffxi_vocab::status_effects::flags(effect)
                & ffxi_vocab::status_effects::FLAG_ERASABLE
                != 0;
            erasable.then_some(SPELL_ERASE)
        })
}

/// Whether the character can cast the spell now: it is learned, and a job of the character has
/// the level for it.
pub fn can_cast(snap: &kuluu_snapshot::SceneSnapshot, spell: u16) -> bool {
    if !snap.spells_known.contains(&spell) {
        return false;
    }
    let Some(me) = crate::snapshot::resolve_self(&snap.party, snap.self_char_id) else {
        return false;
    };
    [(me.main_job, me.main_job_lv), (me.sub_job, me.sub_job_lv)]
        .into_iter()
        .any(|(job, level)| {
            ffxi_vocab::job_book::spells_for_job(job)
                .iter()
                .any(|entry| entry.id == spell && entry.level <= level)
        })
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowView {
    id: u32,
    name: String,
    job: String,
    leader: bool,
    in_zone: bool,
    hp_text: String,
    hp_pct: u8,
    mp_pct: u8,
    tp_text: String,
    /// Each status icon, and whether the character can remove that status.
    icons: Vec<(u16, bool)>,
    targeted: bool,
    focused: bool,
}

fn job_text(member: &kuluu_snapshot::PartyMember) -> String {
    let abbrev = |job: u8| {
        ffxi_vocab::job_names::abbrev(u16::from(job))
            .unwrap_or("---")
            .to_string()
    };
    if member.main_job == 0 {
        String::new()
    } else if member.sub_job == 0 {
        format!("{}{}", abbrev(member.main_job), member.main_job_lv)
    } else {
        format!(
            "{}{}/{}{}",
            abbrev(member.main_job),
            member.main_job_lv,
            abbrev(member.sub_job),
            member.sub_job_lv
        )
    }
}

/// The members of the party of the character, with the character first.
fn own_party(snap: &kuluu_snapshot::SceneSnapshot) -> Vec<&kuluu_snapshot::PartyMember> {
    let Some(me) = crate::snapshot::resolve_self(&snap.party, snap.self_char_id) else {
        return Vec::new();
    };
    let mut members: Vec<&kuluu_snapshot::PartyMember> = vec![me];
    members.extend(
        snap.party
            .iter()
            .filter(|member| member.id != me.id && member.party_no == me.party_no),
    );
    members.truncate(MAX_PARTY_ROWS);
    members
}

fn row_views(
    snap: &kuluu_snapshot::SceneSnapshot,
    target: Option<u32>,
    focus: Option<u32>,
) -> Vec<RowView> {
    let removable: Vec<u16> = CURE_SPELLS
        .iter()
        .map(|(spell, _)| *spell)
        .chain(std::iter::once(SPELL_ERASE))
        .filter(|spell| can_cast(snap, *spell))
        .collect();
    own_party(snap)
        .into_iter()
        .map(|member| {
            let is_self = snap.self_char_id == Some(member.id);
            let raw: &[u16] = if is_self {
                &snap.status_icons
            } else {
                snap.party_effects
                    .iter()
                    .find(|effects| effects.id == member.id)
                    .map_or(&[], |effects| effects.icons.as_slice())
            };
            let mut icons: Vec<(u16, bool)> = raw
                .iter()
                .map(|icon| {
                    let cleansable =
                        removal_spell(*icon).is_some_and(|spell| removable.contains(&spell));
                    (*icon, cleansable)
                })
                .collect();
            icons.sort_by_key(|(_, cleansable)| !cleansable);
            icons.truncate(MAX_ROW_ICONS);
            RowView {
                id: member.id,
                name: member
                    .name
                    .clone()
                    .or_else(|| is_self.then(|| snap.char_name.clone()).flatten())
                    .unwrap_or_else(|| "-".to_string()),
                job: job_text(member),
                leader: member.is_party_leader,
                in_zone: is_self
                    || member.zone_no == SAME_ZONE
                    || snap.zone_id == Some(member.zone_no),
                hp_text: member.hp.to_string(),
                hp_pct: member.hp_pct,
                mp_pct: member.mp_pct,
                tp_text: member.tp.to_string(),
                icons,
                targeted: target == Some(member.id),
                focused: focus == Some(member.id),
            }
        })
        .collect()
}

/// The entries of the menu for an entity: a party member, or a player in the world.
pub fn context_entries(
    snap: &kuluu_snapshot::SceneSnapshot,
    focus: Option<u32>,
    id: u32,
) -> Vec<(String, ContextAction)> {
    let party = own_party(snap);
    let me = party.first().copied();
    let is_self = snap.self_char_id == Some(id);
    let member = party.iter().find(|member| member.id == id).copied();
    let in_party = party.len() > 1;
    let i_lead = me.is_some_and(|me| me.is_party_leader);
    let mut entries: Vec<(String, ContextAction)> = Vec::new();
    if is_self {
        for (label, window) in [
            ("Character", OwnWindow::Character),
            ("Equipment", OwnWindow::Equipment),
            ("Items", OwnWindow::Items),
            ("Spellbook", OwnWindow::Spellbook),
        ] {
            entries.push((label.to_string(), ContextAction::OpenWindow(window)));
        }
        entries.push(("Check".to_string(), ContextAction::Check(id)));
    }
    if !is_self {
        entries.push(("Target".to_string(), ContextAction::Target(id)));
    }
    if focus == Some(id) {
        entries.push(("Clear focus".to_string(), ContextAction::ClearFocus));
    } else {
        entries.push(("Set focus".to_string(), ContextAction::SetFocus(id)));
    }
    match member {
        Some(member) if !is_self => {
            if let (true, Some(name)) = (i_lead, member.name.clone()) {
                entries.push((
                    "Make leader".to_string(),
                    ContextAction::MakeLeader(name.clone()),
                ));
                entries.push(("Kick".to_string(), ContextAction::Kick(name)));
            }
        }
        Some(_) => {}
        None => {
            if !in_party || i_lead {
                entries.push(("Invite to party".to_string(), ContextAction::Invite(id)));
            }
            entries.push(("Check".to_string(), ContextAction::Check(id)));
        }
    }
    if in_party && (is_self || member.is_some()) {
        entries.push(("Leave party".to_string(), ContextAction::LeaveParty));
    }
    entries
}

fn entity_name(snap: &kuluu_snapshot::SceneSnapshot, id: u32) -> String {
    snap.party
        .iter()
        .find(|member| member.id == id)
        .and_then(|member| member.name.clone())
        .or_else(|| {
            snap.entities
                .iter()
                .find(|entity| entity.id == id)
                .and_then(|entity| entity.name.clone())
        })
        .unwrap_or_else(|| "-".to_string())
}

impl ContextMenu {
    /// Opens the menu for an entity at the pointer.
    pub fn open_for(
        &mut self,
        snap: &kuluu_snapshot::SceneSnapshot,
        focus: Option<u32>,
        id: u32,
        at: Vec2,
    ) {
        self.open = Some(ContextMenuState {
            at,
            title: entity_name(snap, id),
            entries: context_entries(snap, focus, id),
        });
    }
}

#[derive(Component)]
pub struct PartyWindow;

#[derive(Component)]
pub struct PartyHint;

#[derive(Component, Debug, Clone, Copy)]
pub struct PartyRow {
    slot: usize,
    member: Option<u32>,
}

#[derive(Component)]
pub struct BuffIcon(u16);

#[derive(Component)]
pub struct TargetWindow;

#[derive(Component)]
pub struct TargetBody;

/// A text of the target window. Each text stays while the window lives, so a new value does not
/// move the layout.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPart {
    Name,
    Side,
    HpText,
    Range,
}

#[derive(Component)]
pub struct TargetHpBar;

#[derive(Component)]
pub struct TargetHpFill;

#[derive(Component)]
pub struct FocusWindow;

#[derive(Component)]
pub struct FocusBody;

/// The context menu. A click on it is not a click on the world.
#[derive(Component)]
pub struct ContextMenuNode;

#[derive(Component)]
pub struct ContextEntry(ContextAction);

#[derive(Component)]
pub struct InviteWindow;

#[derive(Component)]
pub struct InviteText;

#[derive(Component)]
pub struct InviteButton(bool);

const PARTY_RIGHT_PX: f32 = 8.0;
/// The party window opens over the target panel at the bottom right.
const PARTY_BOTTOM_PX: f32 = 130.0;
const PARTY_WIDTH_PX: f32 = 250.0;
pub(crate) const SLIM_RADIUS_PX: f32 = 8.0;
pub(crate) const SLIM_BORDER_PX: f32 = 1.0;
pub(crate) const SLIM_OPACITY: f32 = 0.88;
const HEADER_PAD_X_PX: f32 = 8.0;
const HEADER_PAD_Y_PX: f32 = 2.0;
const HEADER_FONT_PX: f32 = 12.0;
const HINT_FONT_PX: f32 = 11.0;
const ROW_PAD_X_PX: f32 = 8.0;
const ROW_PAD_Y_PX: f32 = 4.0;
const ROW_GAP_PX: f32 = 2.0;
const NAME_FONT_PX: f32 = 13.0;
const JOB_FONT_PX: f32 = 11.0;
const HP_BAR_HEIGHT_PX: f32 = 13.0;
const MP_BAR_HEIGHT_PX: f32 = 5.0;
const BAR_TEXT_FONT_PX: f32 = 10.0;
const BAR_RADIUS_PX: f32 = 2.0;
const ICON_SIZE_PX: f32 = 16.0;
const ICON_GAP_PX: f32 = 2.0;
const ICON_FALLBACK_FONT_PX: f32 = 8.0;
const LOW_HP_PCT: u8 = 25;
const MID_HP_PCT: u8 = 50;
const HP_HIGH: Color = Color::srgb(0.30, 0.72, 0.36);
const HP_MID: Color = Color::srgb(0.85, 0.72, 0.25);
const HP_LOW: Color = Color::srgb(0.82, 0.28, 0.25);
const MP_FILL: Color = Color::srgb(0.30, 0.50, 0.90);
/// The edge of a status icon that the character can remove with a spell.
const CLEANSE_EDGE: Color = Color::srgb(0.45, 0.95, 1.0);
const FOCUS_MARK: Color = Color::srgb(0.75, 0.60, 1.0);
const FOCUS_OFFSET: Vec2 = Vec2::new(-360.0, -230.0);
const FOCUS_WIDTH_PX: f32 = 190.0;
const INVITE_OFFSET: Vec2 = Vec2::new(0.0, -210.0);
const INVITE_WIDTH_PX: f32 = 320.0;
const INVITE_BUTTON_GAP_PX: f32 = 8.0;
const INVITE_TOP_PX: f32 = 10.0;
const MENU_WIDTH_PX: f32 = 160.0;
const MENU_FONT_PX: f32 = 13.0;
const MENU_PAD_PX: f32 = 4.0;
const MENU_RADIUS_PX: f32 = 6.0;
/// The context menu is over each window.
const MENU_Z: i32 = 100_000;
const LEADER_MARK: &str = "* ";
const OUT_OF_ZONE_TEXT: &str = "In another area";
const PARTY_TITLE: &str = "Party";
const FOCUS_TITLE: &str = "Focus";
const TARGET_TITLE: &str = "Target";
const TARGET_TOP_PX: f32 = 64.0;
const TARGET_WIDTH_PX: f32 = 250.0;
const ENGAGED_TEXT: &str = "Engaged";
const ENGAGED_COLOR: Color = Color::srgb(0.95, 0.45, 0.35);
const INVITE_TITLE: &str = "Party invite";

fn hp_colour(pct: u8) -> Color {
    if pct <= LOW_HP_PCT {
        HP_LOW
    } else if pct <= MID_HP_PCT {
        HP_MID
    } else {
        HP_HIGH
    }
}

/// The header of a slim window: the title on the left and one changing text on the right. The
/// header moves the window.
pub(crate) fn spawn_slim_header<B: Bundle>(
    window: &mut ChildSpawnerCommands,
    title: &str,
    hint: Option<B>,
) {
    window
        .spawn((
            HudWindowTitleBar,
            Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::axes(Val::Px(HEADER_PAD_X_PX), Val::Px(HEADER_PAD_Y_PX)),
                border: UiRect::bottom(Val::Px(1.0)),
                border_radius: BorderRadius::top(Val::Px(SLIM_RADIUS_PX - SLIM_BORDER_PX)),
                ..default()
            },
            BackgroundColor(palette::TITLE_BAR_BG),
            BorderColor::all(palette::SLOT_EDGE),
        ))
        .with_children(|header| {
            header.spawn((
                Text::new(title),
                Typeface::Heading,
                style::text_font(HEADER_FONT_PX),
                TextColor(palette::HEADING),
                Pickable::IGNORE,
            ));
            if let Some(hint) = hint {
                header.spawn((
                    hint,
                    Text::new(""),
                    Typeface::Body,
                    style::text_font(HINT_FONT_PX),
                    TextColor(palette::MUTED),
                    Pickable::IGNORE,
                ));
            }
        });
}

fn slim_window_frame(width: f32) -> (Node, BackgroundColor, BorderColor) {
    (
        Node {
            width: Val::Px(width),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(Val::Px(SLIM_BORDER_PX)),
            border_radius: BorderRadius::all(Val::Px(SLIM_RADIUS_PX)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(palette::PANEL_BG.with_alpha(SLIM_OPACITY)),
        BorderColor::all(palette::EDGE),
    )
}

fn spawn_party_window(commands: &mut Commands) {
    commands
        .spawn((
            crate::components::InGameEntity,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::FlexEnd,
                padding: UiRect {
                    right: Val::Px(PARTY_RIGHT_PX),
                    bottom: Val::Px(PARTY_BOTTOM_PX),
                    ..default()
                },
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    PartyWindow,
                    HudWindow::at(Vec2::ZERO),
                    HudWindowName("party"),
                    slim_window_frame(PARTY_WIDTH_PX),
                ))
                .with_children(|party| {
                    spawn_slim_header(party, PARTY_TITLE, Some(PartyHint));
                    for slot in 0..MAX_PARTY_ROWS {
                        party.spawn((
                            PartyRow { slot, member: None },
                            Hovered::default(),
                            Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(ROW_GAP_PX),
                                padding: UiRect::axes(Val::Px(ROW_PAD_X_PX), Val::Px(ROW_PAD_Y_PX)),
                                border: UiRect::left(Val::Px(2.0)),
                                display: Display::None,
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(Color::NONE),
                        ));
                    }
                });
        });
}

/// The target window opens at the top of the screen, in the middle.
fn spawn_target_window(commands: &mut Commands) {
    commands
        .spawn((
            crate::components::InGameEntity,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexStart,
                padding: UiRect::top(Val::Px(TARGET_TOP_PX)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|screen| {
            let (mut frame, bg, border) = slim_window_frame(TARGET_WIDTH_PX);
            frame.display = Display::None;
            screen
                .spawn((
                    TargetWindow,
                    Hovered::default(),
                    HudWindow::at(Vec2::ZERO),
                    HudWindowName("target"),
                    frame,
                    bg,
                    border,
                ))
                .with_children(|target| {
                    spawn_slim_header(target, TARGET_TITLE, None::<PartyHint>);
                    target
                        .spawn((
                            TargetBody,
                            Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(ROW_GAP_PX),
                                padding: UiRect::axes(Val::Px(ROW_PAD_X_PX), Val::Px(ROW_PAD_Y_PX)),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(spawn_target_body);
                });
        });
}

fn target_text(part: TargetPart, typeface: Typeface, px: f32, colour: Color) -> impl Bundle {
    (
        part,
        Text::new(""),
        typeface,
        style::text_font(px),
        TextColor(colour),
        Pickable::IGNORE,
    )
}

fn spawn_target_body(body: &mut ChildSpawnerCommands) {
    body.spawn((
        Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|line| {
        line.spawn(target_text(
            TargetPart::Name,
            Typeface::BodyStrong,
            NAME_FONT_PX,
            palette::TEXT,
        ));
        line.spawn(target_text(
            TargetPart::Side,
            Typeface::Body,
            JOB_FONT_PX,
            palette::MUTED,
        ));
    });
    body.spawn((
        TargetHpBar,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(HP_BAR_HEIGHT_PX),
            border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX)),
            overflow: Overflow::clip(),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(palette::WELL),
        Pickable::IGNORE,
    ))
    .with_children(|bar| {
        bar.spawn((
            TargetHpFill,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                height: Val::Percent(100.0),
                width: Val::Percent(0.0),
                ..default()
            },
            BackgroundColor(HP_HIGH),
            Pickable::IGNORE,
        ));
        bar.spawn(target_text(
            TargetPart::HpText,
            Typeface::BodyStrong,
            BAR_TEXT_FONT_PX,
            palette::TEXT,
        ));
    });
    body.spawn(target_text(
        TargetPart::Range,
        Typeface::Body,
        JOB_FONT_PX,
        palette::MUTED,
    ));
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetView {
    name: String,
    hp_pct: Option<u8>,
    /// The distance to the target in yalms, to one decimal place.
    distance: Option<String>,
    engaged: bool,
}

fn target_view(snap: &kuluu_snapshot::SceneSnapshot, id: u32) -> TargetView {
    let entity = snap.entities.iter().find(|entity| entity.id == id);
    let is_self = snap.self_char_id == Some(id);
    let distance = entity.filter(|_| !is_self).map(|entity| {
        let me = snap.self_pos.pos;
        let (dx, dy, dz) = (
            entity.pos.x - me.x,
            entity.pos.y - me.y,
            entity.pos.z - me.z,
        );
        format!("{:.1}y", (dx * dx + dy * dy + dz * dz).sqrt())
    });
    TargetView {
        name: entity_name(snap, id),
        hp_pct: entity.and_then(|entity| entity.hp_pct).or_else(|| {
            snap.party
                .iter()
                .find(|member| member.id == id)
                .map(|member| member.hp_pct)
        }),
        distance,
        engaged: matches!(
            snap.current_goal,
            Some(kuluu_snapshot::ReactorGoal::Engaged { target_id, .. }) if target_id == id
        ),
    }
}

fn show_node(node: &mut Node, shown: bool) {
    let display = if shown { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
}

/// Shows the target window while the character has a target. A new value changes the text or the
/// bar that shows it, and no part of the window is made again.
pub fn update_target_window(
    state: Res<SceneState>,
    target: Res<Target>,
    mut window_q: Query<&mut Node, With<TargetWindow>>,
    mut texts: Query<(&TargetPart, &mut Text, &mut TextColor, &mut Node), Without<TargetWindow>>,
    mut bar_q: Query<
        &mut Node,
        (
            With<TargetHpBar>,
            Without<TargetWindow>,
            Without<TargetPart>,
            Without<TargetHpFill>,
        ),
    >,
    mut fill_q: Query<
        (&mut Node, &mut BackgroundColor),
        (
            With<TargetHpFill>,
            Without<TargetWindow>,
            Without<TargetPart>,
            Without<TargetHpBar>,
        ),
    >,
    mut shown: Local<Option<TargetView>>,
) {
    let Ok(mut node) = window_q.single_mut() else {
        *shown = None;
        return;
    };
    let view = target.id.map(|id| target_view(&state.snapshot, id));
    show_node(&mut node, view.is_some());
    if *shown == view {
        return;
    }
    if let Some(view) = &view {
        let distance = view.distance.clone().unwrap_or_default();
        for (part, mut text, mut colour, mut node) in &mut texts {
            let (want, tint, visible) = match part {
                TargetPart::Name => (view.name.clone(), palette::TEXT, true),
                TargetPart::Side if view.engaged => (ENGAGED_TEXT.to_string(), ENGAGED_COLOR, true),
                TargetPart::Side => (distance.clone(), palette::MUTED, true),
                TargetPart::HpText => (
                    view.hp_pct.map(|pct| format!("{pct}%")).unwrap_or_default(),
                    palette::TEXT,
                    true,
                ),
                TargetPart::Range => (distance.clone(), palette::MUTED, view.engaged),
            };
            if **text != want {
                **text = want;
            }
            if colour.0 != tint {
                colour.0 = tint;
            }
            show_node(&mut node, visible);
        }
        if let Ok(mut bar) = bar_q.single_mut() {
            show_node(&mut bar, view.hp_pct.is_some());
        }
        if let (Some(pct), Ok((mut fill, mut background))) = (view.hp_pct, fill_q.single_mut()) {
            let width = Val::Percent(f32::from(pct.min(100)));
            if fill.width != width {
                fill.width = width;
            }
            let tint = hp_colour(pct);
            if background.0 != tint {
                background.0 = tint;
            }
        }
    }
    *shown = view;
}

fn spawn_focus_window(commands: &mut Commands) {
    let (mut container, pick) = window::centring_container();
    container.display = Display::Flex;
    commands
        .spawn((crate::components::InGameEntity, container, pick))
        .with_children(|screen| {
            let (mut frame, bg, border) = slim_window_frame(FOCUS_WIDTH_PX);
            frame.left = Val::Px(FOCUS_OFFSET.x);
            frame.top = Val::Px(FOCUS_OFFSET.y);
            frame.display = Display::None;
            screen
                .spawn((
                    FocusWindow,
                    Hovered::default(),
                    HudWindow::at(FOCUS_OFFSET),
                    HudWindowName("focus"),
                    frame,
                    bg,
                    border,
                ))
                .with_children(|focus| {
                    spawn_slim_header(focus, FOCUS_TITLE, None::<PartyHint>);
                    focus.spawn((
                        FocusBody,
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(ROW_GAP_PX),
                            padding: UiRect::axes(Val::Px(ROW_PAD_X_PX), Val::Px(ROW_PAD_Y_PX)),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                });
        });
}

fn spawn_text_button(parent: &mut ChildSpawnerCommands, marker: impl Bundle, label: &str) {
    parent
        .spawn((
            marker,
            Hovered::default(),
            Node {
                padding: UiRect::axes(Val::Px(ROW_PAD_X_PX), Val::Px(ROW_PAD_Y_PX)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX * 2.0)),
                ..default()
            },
            BackgroundColor(palette::TITLE_BAR_BG),
            BorderColor::all(palette::EDGE),
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                Typeface::BodyStrong,
                style::text_font(NAME_FONT_PX),
                TextColor(palette::TITLE_TEXT),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_invite_window(commands: &mut Commands) {
    let (mut container, pick) = window::centring_container();
    container.display = Display::Flex;
    commands
        .spawn((crate::components::InGameEntity, container, pick))
        .with_children(|screen| {
            let (mut frame, bg, border) = window::window_frame();
            frame.width = Val::Px(INVITE_WIDTH_PX);
            frame.left = Val::Px(INVITE_OFFSET.x);
            frame.top = Val::Px(INVITE_OFFSET.y);
            frame.display = Display::None;
            screen
                .spawn((
                    InviteWindow,
                    HudWindow::at(INVITE_OFFSET),
                    HudWindowName("invite"),
                    frame,
                    bg,
                    border,
                ))
                .with_children(|invite| {
                    window::spawn_title_bar(invite, Text::new(INVITE_TITLE));
                    invite.spawn((
                        InviteText,
                        Text::new(""),
                        Typeface::Body,
                        style::text_font(NAME_FONT_PX),
                        TextColor(palette::TEXT),
                    ));
                    invite
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(INVITE_BUTTON_GAP_PX),
                            margin: UiRect::top(Val::Px(INVITE_TOP_PX)),
                            ..default()
                        })
                        .with_children(|buttons| {
                            spawn_text_button(buttons, InviteButton(true), "Accept");
                            spawn_text_button(buttons, InviteButton(false), "Decline");
                        });
                });
        });
}

fn spawn_context_menu(commands: &mut Commands) {
    commands.spawn((
        crate::components::InGameEntity,
        ContextMenuNode,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(MENU_WIDTH_PX),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(MENU_PAD_PX)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(MENU_RADIUS_PX)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(palette::PANEL_BG),
        BorderColor::all(palette::EDGE),
        GlobalZIndex(MENU_Z),
    ));
}

pub fn spawn_party_hud(mut commands: Commands) {
    if !root_grouped() {
        return;
    }
    spawn_party_window(&mut commands);
    spawn_target_window(&mut commands);
    spawn_focus_window(&mut commands);
    spawn_invite_window(&mut commands);
    spawn_context_menu(&mut commands);
}

fn spawn_bar(
    row: &mut ChildSpawnerCommands,
    height: f32,
    pct: u8,
    fill: Color,
    text: Option<String>,
) {
    row.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(height),
            border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX)),
            overflow: Overflow::clip(),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(palette::WELL),
        Pickable::IGNORE,
    ))
    .with_children(|bar| {
        bar.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                height: Val::Percent(100.0),
                width: Val::Percent(f32::from(pct.min(100))),
                ..default()
            },
            BackgroundColor(fill),
            Pickable::IGNORE,
        ));
        if let Some(text) = text {
            bar.spawn((
                Text::new(text),
                Typeface::BodyStrong,
                style::text_font(BAR_TEXT_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
        }
    });
}

fn spawn_row_body(
    row: &mut ChildSpawnerCommands,
    view: &RowView,
    icons: &[(u16, bool, Option<Handle<Image>>)],
) {
    row.spawn((
        Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|line| {
        let mark = if view.leader { LEADER_MARK } else { "" };
        let name_colour = if view.in_zone {
            palette::TEXT
        } else {
            palette::FAINT
        };
        line.spawn((
            Text::new(format!("{mark}{}", view.name)),
            Typeface::BodyStrong,
            style::text_font(NAME_FONT_PX),
            TextColor(name_colour),
            Pickable::IGNORE,
        ));
        line.spawn((
            Text::new(view.job.clone()),
            Typeface::Body,
            style::text_font(JOB_FONT_PX),
            TextColor(palette::MUTED),
            Pickable::IGNORE,
        ));
    });
    if !view.in_zone {
        row.spawn((
            Text::new(OUT_OF_ZONE_TEXT),
            Typeface::Body,
            style::text_font(JOB_FONT_PX),
            TextColor(palette::FAINT),
            Pickable::IGNORE,
        ));
        return;
    }
    spawn_bar(
        row,
        HP_BAR_HEIGHT_PX,
        view.hp_pct,
        hp_colour(view.hp_pct),
        Some(format!("{}   TP {}", view.hp_text, view.tp_text)),
    );
    spawn_bar(row, MP_BAR_HEIGHT_PX, view.mp_pct, MP_FILL, None);
    if icons.is_empty() {
        return;
    }
    row.spawn((
        Node {
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(ICON_GAP_PX),
            row_gap: Val::Px(ICON_GAP_PX),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|strip| {
        for (icon, cleansable, handle) in icons {
            let edge = if *cleansable {
                CLEANSE_EDGE
            } else {
                Color::NONE
            };
            let mut chip = strip.spawn((
                BuffIcon(*icon),
                Hovered::default(),
                Node {
                    width: Val::Px(ICON_SIZE_PX),
                    height: Val::Px(ICON_SIZE_PX),
                    border: UiRect::all(Val::Px(1.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(edge),
            ));
            match handle {
                Some(handle) => {
                    chip.insert(ImageNode::new(handle.clone()));
                }
                None => {
                    chip.insert(BackgroundColor(palette::WELL))
                        .with_children(|chip| {
                            chip.spawn((
                                Text::new(icon.to_string()),
                                style::text_font(ICON_FALLBACK_FONT_PX),
                                TextColor(palette::MUTED),
                                Pickable::IGNORE,
                            ));
                        });
                }
            }
        }
    });
}

/// Draws each party member, and draws a row again when its member changes.
pub fn update_party_window(
    state: Res<SceneState>,
    target: Res<Target>,
    focus: Res<FocusTarget>,
    dat_root: Res<StatusIconDatRoot>,
    mut cache: ResMut<StatusIconCache>,
    mut images: ResMut<Assets<Image>>,
    mut rows: Query<(
        Entity,
        &mut PartyRow,
        &Hovered,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    icons_q: Query<(&BuffIcon, &Hovered), Without<PartyRow>>,
    mut hint_q: Query<&mut Text, With<PartyHint>>,
    mut shown: Local<Vec<Option<RowView>>>,
    mut commands: Commands,
) {
    if rows.is_empty() {
        shown.clear();
        return;
    }
    let views = row_views(&state.snapshot, target.id, focus.id);
    shown.resize(MAX_PARTY_ROWS, None);
    for (entity, mut row, hovered, mut node, mut background, mut border) in &mut rows {
        let view = views.get(row.slot);
        let member = view.map(|view| view.id);
        if row.member != member {
            row.member = member;
        }
        let display = if view.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let fill = match view {
            Some(view) if view.targeted => palette::SELECT_BG,
            Some(_) if hovered.0 => palette::TITLE_BAR_BG,
            _ => Color::NONE,
        };
        if background.0 != fill {
            background.0 = fill;
        }
        let edge = BorderColor::all(match view {
            Some(view) if view.focused => FOCUS_MARK,
            _ => Color::NONE,
        });
        if *border != edge {
            *border = edge;
        }
        if shown[row.slot].as_ref() == view {
            continue;
        }
        shown[row.slot] = view.cloned();
        let mut entity = commands.entity(entity);
        entity.despawn_related::<Children>();
        if let Some(view) = view {
            let icons: Vec<(u16, bool, Option<Handle<Image>>)> = view
                .icons
                .iter()
                .map(|(icon, cleansable)| {
                    (
                        *icon,
                        *cleansable,
                        cache.ensure(*icon, &dat_root, &mut images),
                    )
                })
                .collect();
            entity.with_children(|row| spawn_row_body(row, view, &icons));
        }
    }
    if let Ok(mut hint) = hint_q.single_mut() {
        let want = icons_q
            .iter()
            .find(|(_, hovered)| hovered.0)
            .and_then(|(icon, _)| ffxi_vocab::status_names::lookup(icon.0))
            .unwrap_or("");
        if **hint != want {
            **hint = want.to_string();
        }
    }
}

/// A left click on a member makes the member the target. A right click opens the menu of the
/// member.
pub fn party_window_pointer_system(
    mut clicks: MessageReader<PointerClick>,
    parents: Query<&ChildOf>,
    rows: Query<&PartyRow>,
    focus_windows: Query<(), With<FocusWindow>>,
    target_windows: Query<(), With<TargetWindow>>,
    state: Res<SceneState>,
    pointer: Res<MousePointer>,
    focus: Res<FocusTarget>,
    mut target: ResMut<Target>,
    mut menu: ResMut<ContextMenu>,
) {
    for click in clicks.read() {
        let chain: Vec<Entity> = std::iter::once(click.entity)
            .chain(parents.iter_ancestors(click.entity))
            .collect();
        let member = chain
            .iter()
            .find_map(|e| rows.get(*e).ok())
            .and_then(|row| row.member)
            .or_else(|| {
                chain
                    .iter()
                    .any(|e| focus_windows.contains(*e))
                    .then_some(focus.id)
                    .flatten()
            })
            .or_else(|| {
                chain
                    .iter()
                    .any(|e| target_windows.contains(*e))
                    .then_some(target.id)
                    .flatten()
            });
        let Some(member) = member else {
            continue;
        };
        match click.button {
            PointerButton::Primary => {
                if target.id != Some(member) {
                    target.id = Some(member);
                }
            }
            PointerButton::Secondary => {
                if let Some(at) = pointer.cursor_pos {
                    menu.open_for(&state.snapshot, focus.id, member, at);
                }
            }
            PointerButton::Middle => {}
        }
    }
}

/// The focus key sets the focus to the target. With the focus on the target, or with no target,
/// the key clears the focus.
pub fn focus_key_system(
    keys: Res<ButtonInput<KeyCode>>,
    bindings: Res<Bindings>,
    mode: Res<InputMode>,
    target: Res<Target>,
    mut focus: ResMut<FocusTarget>,
) {
    if !root_grouped() || !matches!(*mode, InputMode::World) || !keys.just_pressed(FOCUS_KEY) {
        return;
    }
    if bindings
        .iter()
        .any(|(_, bind)| bind == KeyBind::new(FOCUS_KEY))
    {
        return;
    }
    focus.id = match target.id {
        Some(id) if focus.id != Some(id) => Some(id),
        _ => None,
    };
}

#[derive(Debug, Clone, PartialEq)]
pub struct FocusView {
    name: String,
    hp_pct: Option<u8>,
}

/// Shows the focus frame while the character has a focus.
pub fn update_focus_window(
    state: Res<SceneState>,
    focus: Res<FocusTarget>,
    mut window_q: Query<&mut Node, With<FocusWindow>>,
    body_q: Query<Entity, With<FocusBody>>,
    mut shown: Local<Option<FocusView>>,
    mut commands: Commands,
) {
    let Ok(mut node) = window_q.single_mut() else {
        *shown = None;
        return;
    };
    let snap = &state.snapshot;
    let view = focus.id.map(|id| FocusView {
        name: entity_name(snap, id),
        hp_pct: snap
            .entities
            .iter()
            .find(|entity| entity.id == id)
            .and_then(|entity| entity.hp_pct)
            .or_else(|| {
                snap.party
                    .iter()
                    .find(|member| member.id == id)
                    .map(|member| member.hp_pct)
            }),
    });
    let display = if view.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
    if *shown == view {
        return;
    }
    if let Ok(body) = body_q.single() {
        let mut body = commands.entity(body);
        body.despawn_related::<Children>();
        if let Some(view) = &view {
            body.with_children(|body| {
                body.spawn((
                    Text::new(view.name.clone()),
                    Typeface::BodyStrong,
                    style::text_font(NAME_FONT_PX),
                    TextColor(palette::TEXT),
                    Pickable::IGNORE,
                ));
                match view.hp_pct {
                    Some(pct) => spawn_bar(
                        body,
                        HP_BAR_HEIGHT_PX,
                        pct,
                        hp_colour(pct),
                        Some(format!("{pct}%")),
                    ),
                    None => {
                        body.spawn((
                            Text::new("Out of range"),
                            Typeface::Body,
                            style::text_font(JOB_FONT_PX),
                            TextColor(palette::FAINT),
                            Pickable::IGNORE,
                        ));
                    }
                }
            });
        }
    }
    *shown = view;
}

/// Draws the context menu at the pointer, and reports the entry the player selects. A press
/// outside the menu, or the cancel key, closes it.
pub fn context_menu_system(
    mut menu: ResMut<ContextMenu>,
    mut presses: MessageReader<PointerPress>,
    mut clicks: MessageReader<PointerClick>,
    keys: Res<ButtonInput<KeyCode>>,
    parents: Query<&ChildOf>,
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_scale: Option<Res<UiScale>>,
    mut node_q: Query<(Entity, &mut Node), With<ContextMenuNode>>,
    entries: Query<(&ContextEntry, &Hovered)>,
    mut entry_fill: Query<(&Hovered, &mut BackgroundColor), With<ContextEntry>>,
    mut capture: ResMut<HudDragCapture>,
    mut chosen: MessageWriter<ContextActionChosen>,
    mut shown: Local<Option<ContextMenuState>>,
    mut commands: Commands,
) {
    let Ok((node_entity, mut node)) = node_q.single_mut() else {
        presses.clear();
        clicks.clear();
        return;
    };
    let on_menu = |entity: Entity| {
        entity == node_entity || parents.iter_ancestors(entity).any(|e| e == node_entity)
    };
    let was_open = shown.is_some();
    for press in presses.read() {
        if on_menu(press.entity) {
            capture.0 = true;
        } else if was_open && menu.open == *shown {
            menu.open = None;
        }
    }
    for click in clicks.read() {
        if click.button != PointerButton::Primary {
            continue;
        }
        if let Ok((entry, _)) = entries.get(click.entity) {
            chosen.write(ContextActionChosen(entry.0.clone()));
            menu.open = None;
        }
    }
    if keys.just_pressed(KeyCode::Escape) && menu.open.is_some() {
        menu.open = None;
    }
    for (hovered, mut fill) in &mut entry_fill {
        let want = if hovered.0 {
            palette::SELECT_BG
        } else {
            Color::NONE
        };
        if fill.0 != want {
            fill.0 = want;
        }
    }
    if menu.open == *shown {
        return;
    }
    *shown = menu.open.clone();
    let mut entity = commands.entity(node_entity);
    entity.despawn_related::<Children>();
    let Some(state) = &menu.open else {
        node.display = Display::None;
        return;
    };
    let scale = ui_scale.map_or(1.0, |s| s.0).max(f32::EPSILON);
    let view = windows
        .single()
        .map(|w| Vec2::new(w.width(), w.height()))
        .unwrap_or(Vec2::ZERO);
    let at = state.at / scale;
    let view = view / scale;
    // The menu opens toward the middle of the screen, so that it stays on the screen.
    (node.left, node.right) = if state.at.x * 2.0 > view.x * scale {
        (Val::Auto, Val::Px(view.x - at.x))
    } else {
        (Val::Px(at.x), Val::Auto)
    };
    (node.top, node.bottom) = if state.at.y * 2.0 > view.y * scale {
        (Val::Auto, Val::Px(view.y - at.y))
    } else {
        (Val::Px(at.y), Val::Auto)
    };
    node.display = Display::Flex;
    entity.with_children(|menu| {
        menu.spawn((
            Text::new(state.title.clone()),
            Typeface::Heading,
            style::text_font(HEADER_FONT_PX),
            TextColor(palette::HEADING),
            Node {
                margin: UiRect::all(Val::Px(MENU_PAD_PX)),
                ..default()
            },
            Pickable::IGNORE,
        ));
        for (label, action) in &state.entries {
            menu.spawn((
                ContextEntry(action.clone()),
                Hovered::default(),
                Node {
                    padding: UiRect::axes(Val::Px(ROW_PAD_X_PX), Val::Px(ROW_PAD_Y_PX)),
                    border_radius: BorderRadius::all(Val::Px(BAR_RADIUS_PX * 2.0)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
            ))
            .with_children(|entry| {
                entry.spawn((
                    Text::new(label.clone()),
                    Typeface::Body,
                    style::text_font(MENU_FONT_PX),
                    TextColor(palette::TEXT),
                    Pickable::IGNORE,
                ));
            });
        }
    });
}

/// Shows the invite prompt while an invite waits, and reports the answer of the player. The
/// close button of the prompt declines the invite.
pub fn invite_prompt_system(
    state: Res<SceneState>,
    mut clicks: MessageReader<PointerClick>,
    mut closes: MessageReader<window::HudWindowCloseRequested>,
    mut layers: ResMut<window::HudWindowStack>,
    mut window_q: Query<(Entity, &mut Node), With<InviteWindow>>,
    mut text_q: Query<&mut Text, With<InviteText>>,
    buttons: Query<&InviteButton>,
    mut chosen: MessageWriter<ContextActionChosen>,
    mut commands: Commands,
) {
    let Ok((window, mut node)) = window_q.single_mut() else {
        clicks.clear();
        return;
    };
    let invite = state.snapshot.party_invite.as_ref();
    if closes.read().any(|close| close.window == window) && invite.is_some() {
        chosen.write(ContextActionChosen(ContextAction::AnswerInvite(false)));
    }
    let display = if invite.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
        if invite.is_some() {
            commands.entity(window).insert(GlobalZIndex(layers.raise()));
        }
    }
    if let (Some(invite), Ok(mut text)) = (invite, text_q.single_mut()) {
        let group = if invite.alliance {
            "an alliance"
        } else {
            "a party"
        };
        let want = format!("{} invites you to {group}.", invite.from_name);
        if **text != want {
            **text = want;
        }
    }
    for click in clicks.read() {
        if click.button != PointerButton::Primary || invite.is_none() {
            continue;
        }
        if let Ok(button) = buttons.get(click.entity) {
            chosen.write(ContextActionChosen(ContextAction::AnswerInvite(button.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: u32 = 1;
    const FRIEND: u32 = 2;
    const STRANGER: u32 = 3;
    const WHITE_MAGE: u8 = 3;
    const POISON: u16 = 3;
    const PROTECT: u16 = 40;

    fn member(id: u32, name: &str, leader: bool) -> kuluu_snapshot::PartyMember {
        kuluu_snapshot::PartyMember {
            id,
            act_index: 1,
            name: Some(name.to_string()),
            hp: 100,
            mp: 50,
            tp: 0,
            hp_pct: 100,
            mp_pct: 100,
            zone_no: 230,
            main_job: WHITE_MAGE,
            main_job_lv: 20,
            sub_job: 0,
            sub_job_lv: 0,
            is_party_leader: leader,
            is_alliance_leader: false,
            party_no: 0,
            in_mog_house: false,
        }
    }

    fn snapshot(members: Vec<kuluu_snapshot::PartyMember>) -> kuluu_snapshot::SceneSnapshot {
        kuluu_snapshot::SceneSnapshot {
            self_char_id: Some(ME),
            zone_id: Some(230),
            party: members,
            ..Default::default()
        }
    }

    fn labels(entries: &[(String, ContextAction)]) -> Vec<&str> {
        entries.iter().map(|(label, _)| label.as_str()).collect()
    }

    #[test]
    fn the_spell_ids_and_effect_ids_have_the_names_of_the_server() {
        assert_eq!(
            ffxi_vocab::spell_names::lookup(SPELL_POISONA),
            Some("Poisona")
        );
        assert_eq!(
            ffxi_vocab::spell_names::lookup(SPELL_CURSNA),
            Some("Cursna")
        );
        assert_eq!(ffxi_vocab::spell_names::lookup(SPELL_ERASE), Some("Erase"));
        assert_eq!(removal_spell(POISON), Some(SPELL_POISONA));
        assert_eq!(removal_spell(PROTECT), None);
    }

    #[test]
    fn a_status_the_character_can_remove_is_marked_and_comes_first() {
        let mut snap = snapshot(vec![
            member(ME, "Me", true),
            member(FRIEND, "Friend", false),
        ]);
        snap.party_effects = vec![kuluu_snapshot::PartyMemberEffects {
            id: FRIEND,
            icons: vec![PROTECT, POISON],
        }];
        let rows = row_views(&snap, None, None);
        assert_eq!(rows[1].icons, vec![(PROTECT, false), (POISON, false)]);
        snap.spells_known = vec![SPELL_POISONA];
        let rows = row_views(&snap, None, None);
        assert_eq!(rows[1].icons, vec![(POISON, true), (PROTECT, false)]);
    }

    #[test]
    fn a_solo_player_can_invite_a_player_in_the_world() {
        let snap = snapshot(vec![member(ME, "Me", false)]);
        let entries = context_entries(&snap, None, STRANGER);
        assert_eq!(
            labels(&entries),
            vec!["Target", "Set focus", "Invite to party", "Check"]
        );
    }

    #[test]
    fn the_leader_can_kick_a_member_and_a_member_cannot() {
        let lead = snapshot(vec![
            member(ME, "Me", true),
            member(FRIEND, "Friend", false),
        ]);
        assert_eq!(
            labels(&context_entries(&lead, None, FRIEND)),
            vec!["Target", "Set focus", "Make leader", "Kick", "Leave party"]
        );
        let follow = snapshot(vec![
            member(ME, "Me", false),
            member(FRIEND, "Friend", true),
        ]);
        assert_eq!(
            labels(&context_entries(&follow, Some(FRIEND), FRIEND)),
            vec!["Target", "Clear focus", "Leave party"]
        );
        assert_eq!(
            labels(&context_entries(&follow, None, STRANGER)),
            vec!["Target", "Set focus", "Check"]
        );
    }

    #[test]
    fn the_own_row_offers_to_leave_only_in_a_party() {
        let solo = snapshot(vec![member(ME, "Me", false)]);
        assert_eq!(
            labels(&context_entries(&solo, None, ME)),
            vec![
                "Character",
                "Equipment",
                "Items",
                "Spellbook",
                "Check",
                "Set focus"
            ]
        );
        let party = snapshot(vec![
            member(ME, "Me", false),
            member(FRIEND, "Friend", true),
        ]);
        assert_eq!(
            labels(&context_entries(&party, None, ME)),
            vec![
                "Character",
                "Equipment",
                "Items",
                "Spellbook",
                "Check",
                "Set focus",
                "Leave party"
            ]
        );
    }
}
