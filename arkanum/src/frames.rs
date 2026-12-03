//! The frames of the character and of the party. Tier: client-only.
//!
//! The first row is the character of the player. The rows under it are the
//! other members of the party. Each row is made one time and each value
//! changes in its place. A left click on a row makes that member the target.
//! Each row has the icons of the status effects of its member. The pointer on
//! an icon shows the name of the effect, and the time that it has left when the
//! effect is on the character of the player. A right click on an icon of the
//! character removes the effect, when the game lets the player remove it.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::action_bar::{SlotIcon, SlotIconLoader};
use kuluu_render::hud::style::text_font;
use kuluu_render::snapshot::resolve_self;
use kuluu_render::{MousePointer, SceneState, Target};
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{PartyMember, SceneSnapshot};

use crate::orders::{spawn_orders, OrderButton};
use crate::ui::{palette, Movable, UiBlock, UnderPointer};

/// The character and five other members.
const MAX_ROWS: usize = 6;
const WINDOW_WIDTH_PX: f32 = 230.0;
const WINDOW_EDGE_GAP_PX: f32 = 16.0;
const WINDOW_PAD_PX: f32 = 6.0;
const WINDOW_GAP_PX: f32 = 6.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 6.0;
const ROW_PAD_PX: f32 = 4.0;
const ROW_GAP_PX: f32 = 2.0;
const ROW_RADIUS_PX: f32 = 4.0;
const NAME_FONT_PX: f32 = 14.0;
const JOB_FONT_PX: f32 = 11.0;
const BAR_FONT_PX: f32 = 10.0;
const HEALTH_BAR_PX: f32 = 14.0;
const SMALL_BAR_PX: f32 = 11.0;
const BAR_RADIUS_PX: f32 = 3.0;
const PERCENT_FULL: f32 = 100.0;
/// Each row shows this many status effects.
const ICONS_PER_ROW: usize = 20;
const STATUS_ICON_PX: f32 = 18.0;
const STATUS_GAP_PX: f32 = 2.0;
const TIP_FONT_PX: f32 = 12.0;
const SECS_PER_MINUTE: u32 = 60;
const SECS_PER_HOUR: u32 = 3600;
/// The TP value that fills the TP bar.
const TP_FULL: u32 = 3000;
const MANA: Color = Color::srgb(0.24, 0.46, 0.80);
const TP: Color = Color::srgb(0.80, 0.66, 0.26);
const ROW_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const ROW_TARGET: Color = Color::srgba(0.71, 0.64, 0.48, 0.28);
const LEADER_MARK: &str = "* ";
const ELSEWHERE: &str = "in a different area";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bar {
    Health,
    Mana,
    Tp,
}

#[derive(Component)]
pub struct FrameRow(usize);

/// An icon of a status effect: the row, then the place in the row.
#[derive(Component)]
pub struct FrameIcon(usize, usize);

/// The line that names the status effect under the pointer.
#[derive(Component)]
pub struct FrameTip;

#[derive(Component)]
pub struct FrameName(usize);

#[derive(Component)]
pub struct FrameJob(usize);

#[derive(Component)]
pub struct FrameBarFill(usize, Bar);

#[derive(Component)]
pub struct FrameBarText(usize, Bar);

/// The member that each row shows on this frame.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct FrameMembers(Vec<u32>);

impl FrameMembers {
    pub(crate) fn member(&self, row: usize) -> Option<u32> {
        self.0.get(row).copied()
    }
}

fn spawn_bar(row: &mut ChildSpawnerCommands, index: usize, bar: Bar) {
    let (height, colour) = match bar {
        Bar::Health => (HEALTH_BAR_PX, palette::HEALTH),
        Bar::Mana => (SMALL_BAR_PX, MANA),
        Bar::Tp => (SMALL_BAR_PX, TP),
    };
    row.spawn((
        Node {
            width: Val::Percent(PERCENT_FULL),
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
    .with_children(|track| {
        track.spawn((
            FrameBarFill(index, bar),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(0.0),
                height: Val::Percent(PERCENT_FULL),
                ..default()
            },
            BackgroundColor(colour),
            Pickable::IGNORE,
        ));
        track.spawn((
            FrameBarText(index, bar),
            Text::new(""),
            text_font(BAR_FONT_PX),
            TextColor(palette::TEXT),
            Pickable::IGNORE,
        ));
    });
}

pub fn spawn_frames(mut commands: Commands) {
    let home = Vec2::splat(WINDOW_EDGE_GAP_PX);
    commands
        .spawn((
            UiBlock,
            Movable::at("party", home),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                width: Val::Px(WINDOW_WIDTH_PX),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(WINDOW_GAP_PX),
                padding: UiRect::all(Val::Px(WINDOW_PAD_PX)),
                border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(WINDOW_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::PANEL),
            BorderColor::all(palette::EDGE),
        ))
        .with_children(|window| {
            for index in 0..MAX_ROWS {
                window
                    .spawn((
                        FrameRow(index),
                        Node {
                            display: Display::None,
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(ROW_GAP_PX),
                            padding: UiRect::all(Val::Px(ROW_PAD_PX)),
                            border_radius: BorderRadius::all(Val::Px(ROW_RADIUS_PX)),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                    ))
                    .with_children(|row| {
                        row.spawn((
                            Node {
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|header| {
                            header.spawn((
                                FrameName(index),
                                Text::new(""),
                                text_font(NAME_FONT_PX),
                                TextColor(palette::TEXT),
                                Pickable::IGNORE,
                            ));
                            header.spawn((
                                FrameJob(index),
                                Text::new(""),
                                text_font(JOB_FONT_PX),
                                TextColor(palette::MUTED),
                                Pickable::IGNORE,
                            ));
                        });
                        for bar in [Bar::Health, Bar::Mana, Bar::Tp] {
                            spawn_bar(row, index, bar);
                        }
                        spawn_orders(row, index);
                        row.spawn((
                            Node {
                                flex_wrap: FlexWrap::Wrap,
                                column_gap: Val::Px(STATUS_GAP_PX),
                                row_gap: Val::Px(STATUS_GAP_PX),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|strip| {
                            for place in 0..ICONS_PER_ROW {
                                strip.spawn((
                                    FrameIcon(index, place),
                                    ImageNode::default(),
                                    Node {
                                        display: Display::None,
                                        width: Val::Px(STATUS_ICON_PX),
                                        height: Val::Px(STATUS_ICON_PX),
                                        ..default()
                                    },
                                ));
                            }
                        });
                    });
            }
            window.spawn((
                FrameTip,
                Text::new(""),
                text_font(TIP_FONT_PX),
                TextColor(palette::NOTICE),
                Node {
                    display: Display::None,
                    ..default()
                },
                Pickable::IGNORE,
            ));
        });
}

/// A status effect of a member: the icon, and the time of its end when the server gives one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Effect {
    icon: u16,
    /// The Unix time of the end. Zero is an effect with no end.
    ends_at: u32,
}

fn member_effects(snap: &SceneSnapshot, id: u32) -> Vec<Effect> {
    if Some(id) == snap.self_char_id {
        return snap
            .status_icons
            .iter()
            .enumerate()
            .map(|(place, icon)| Effect {
                icon: *icon,
                ends_at: snap.status_icon_expiries.get(place).copied().unwrap_or(0),
            })
            .collect();
    }
    snap.party_effects
        .iter()
        .find(|member| member.id == id)
        .map(|member| {
            member
                .icons
                .iter()
                .map(|icon| Effect {
                    icon: *icon,
                    ends_at: 0,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn time_left(seconds: u32) -> String {
    let (hours, minutes) = (
        seconds / SECS_PER_HOUR,
        (seconds % SECS_PER_HOUR) / SECS_PER_MINUTE,
    );
    if hours > 0 {
        format!("{hours} h {minutes:02} min")
    } else {
        format!("{minutes}:{:02}", seconds % SECS_PER_MINUTE)
    }
}

/// The line for the status effect under the pointer.
fn effect_line(effect: Effect, now: u32, own: bool) -> String {
    let name = ffxi_vocab::status_names::lookup(effect.icon)
        .map_or_else(|| format!("Effect {}", effect.icon), str::to_string);
    let left = effect.ends_at.saturating_sub(now);
    let removable = own && ffxi_vocab::status_effects::is_cancelable(effect.icon);
    match (left > 0, removable) {
        (true, true) => format!("{name}  {}  (right click removes it)", time_left(left)),
        (true, false) => format!("{name}  {}", time_left(left)),
        (false, true) => format!("{name}  (right click removes it)"),
        (false, false) => name,
    }
}

fn unix_now() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as u32)
}

/// The icons of the status effects, the line for the icon under the pointer, and the right click
/// that removes an effect of the character.
#[allow(clippy::too_many_arguments)]
pub fn update_frame_icons(
    scene: Res<SceneState>,
    members: Res<FrameMembers>,
    under: Res<UnderPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    cmd_tx: Option<Res<CommandTx>>,
    mut loader: SlotIconLoader,
    mut icons: Query<(Entity, &FrameIcon, &mut ImageNode, &mut Node), Without<FrameTip>>,
    mut tip: Query<(&mut Text, &mut Node), With<FrameTip>>,
) {
    let snap = &scene.snapshot;
    let effects: Vec<Vec<Effect>> = members
        .0
        .iter()
        .map(|id| member_effects(snap, *id))
        .collect();
    let mut hovered = None;
    for (entity, icon, mut image, mut node) in &mut icons {
        let effect = effects.get(icon.0).and_then(|row| row.get(icon.1)).copied();
        let display = if effect.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let Some(effect) = effect else {
            continue;
        };
        if let Some(handle) = loader.image(SlotIcon::Status(effect.icon)) {
            if image.image != handle {
                image.image = handle;
            }
        }
        if under.0.contains(&entity) {
            hovered = Some((icon.0, effect));
        }
    }
    let own_row = |row: usize| members.0.get(row).copied() == snap.self_char_id;
    let line = hovered.map(|(row, effect)| effect_line(effect, unix_now(), own_row(row)));
    if let Ok((mut text, mut node)) = tip.single_mut() {
        let display = if line.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if let Some(line) = line {
            if text.0 != line {
                text.0 = line;
            }
        }
    }
    let asked = buttons.just_released(MouseButton::Right)
        && !pointer.right_dragged
        && !pointer.right_drag_ended;
    if let (Some((row, effect)), true, Some(cmd_tx)) = (hovered, asked, cmd_tx) {
        if own_row(row) && ffxi_vocab::status_effects::is_cancelable(effect.icon) {
            let _ = cmd_tx
                .0
                .try_send(AgentCommand::CancelBuff { icon: effect.icon });
        }
    }
}

/// The members that the rows show: the members of the party of the character. The order does
/// not change when the player takes control of a different member.
pub(crate) fn shown_members(snap: &SceneSnapshot) -> Vec<&PartyMember> {
    let Some(me) = resolve_self(&snap.party, snap.self_char_id) else {
        return Vec::new();
    };
    let mut shown: Vec<&PartyMember> = snap
        .party
        .iter()
        .filter(|m| m.party_no == me.party_no)
        .collect();
    shown.sort_by_key(|m| m.id);
    shown.truncate(MAX_ROWS);
    shown
}

fn member_name<'a>(member: &'a PartyMember, snap: &'a SceneSnapshot) -> &'a str {
    let own_name = || {
        (Some(member.id) == snap.self_char_id)
            .then_some(snap.char_name.as_deref())
            .flatten()
    };
    member.name.as_deref().or_else(own_name).unwrap_or("?")
}

fn job_line(member: &PartyMember) -> String {
    let name = |job: u8| ffxi_vocab::job_names::abbrev(u16::from(job));
    match (name(member.main_job), name(member.sub_job)) {
        (Some(main), Some(sub)) if member.sub_job_lv > 0 => {
            format!("{main}{}/{sub}{}", member.main_job_lv, member.sub_job_lv)
        }
        (Some(main), _) => format!("{main}{}", member.main_job_lv),
        _ => String::new(),
    }
}

/// The part of the bar that is full, from 0 to 100, and the number in the bar.
fn bar_value(member: &PartyMember, bar: Bar) -> (f32, String) {
    match bar {
        Bar::Health => (f32::from(member.hp_pct), member.hp.to_string()),
        Bar::Mana => (f32::from(member.mp_pct), member.mp.to_string()),
        Bar::Tp => (
            PERCENT_FULL * member.tp.min(TP_FULL) as f32 / TP_FULL as f32,
            member.tp.to_string(),
        ),
    }
}

fn set_text(text: &mut Text, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_frames(
    scene: Res<SceneState>,
    target: Res<Target>,
    under: Res<UnderPointer>,
    mut members: ResMut<FrameMembers>,
    mut rows: Query<(Entity, &FrameRow, &mut Node, &mut BackgroundColor), Without<FrameBarFill>>,
    mut names: Query<
        (&FrameName, &mut Text, &mut TextColor),
        (Without<FrameJob>, Without<FrameBarText>),
    >,
    mut jobs: Query<(&FrameJob, &mut Text), (Without<FrameName>, Without<FrameBarText>)>,
    mut fills: Query<(&FrameBarFill, &mut Node), Without<FrameRow>>,
    mut texts: Query<(&FrameBarText, &mut Text), (Without<FrameName>, Without<FrameJob>)>,
) {
    let snap = &scene.snapshot;
    let shown = shown_members(snap);
    let ids: Vec<u32> = shown.iter().map(|m| m.id).collect();
    if members.0 != ids {
        members.0 = ids;
    }
    // The server does not always give the name and the zone of the character in its own row.
    let own = |member: &PartyMember| Some(member.id) == snap.self_char_id;
    let here = |member: &PartyMember| {
        // The server gives area 0 for a member that is in the area of the character.
        own(member) || member.zone_no == 0 || snap.zone_id.is_none_or(|zone| member.zone_no == zone)
    };
    for (entity, row, mut node, mut fill) in &mut rows {
        let member = shown.get(row.0);
        let display = if member.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let wanted = match member {
            Some(m) if target.id == Some(m.id) => ROW_TARGET,
            Some(_) if under.0.contains(&entity) => ROW_HOVER,
            _ => Color::NONE,
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    for (name, mut text, mut colour) in &mut names {
        let Some(member) = shown.get(name.0) else {
            continue;
        };
        let mark = if member.is_party_leader && shown.len() > 1 {
            LEADER_MARK
        } else {
            ""
        };
        set_text(&mut text, format!("{mark}{}", member_name(member, snap)));
        let wanted = if own(member) && shown.len() > 1 {
            palette::NOTICE
        } else if here(member) {
            palette::TEXT
        } else {
            palette::MUTED
        };
        if colour.0 != wanted {
            colour.0 = wanted;
        }
    }
    for (job, mut text) in &mut jobs {
        let Some(member) = shown.get(job.0) else {
            continue;
        };
        let line = if here(member) {
            job_line(member)
        } else {
            ELSEWHERE.to_string()
        };
        set_text(&mut text, line);
    }
    for (fill, mut node) in &mut fills {
        let Some(member) = shown.get(fill.0) else {
            continue;
        };
        let width = Val::Percent(bar_value(member, fill.1).0.min(PERCENT_FULL));
        if node.width != width {
            node.width = width;
        }
    }
    for (label, mut text) in &mut texts {
        let Some(member) = shown.get(label.0) else {
            continue;
        };
        set_text(&mut text, bar_value(member, label.1).1);
    }
}

/// A left click on a row makes its member the target.
pub fn frame_click_system(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    members: Res<FrameMembers>,
    rows: Query<&FrameRow>,
    icons: Query<(), With<FrameIcon>>,
    orders: Query<(), With<OrderButton>>,
    mut target: ResMut<Target>,
    mut player_menu: ResMut<crate::party::PlayerMenu>,
) {
    // A click on an order button is for the button, so the target does not change.
    let on_order = under.0.iter().any(|entity| orders.contains(*entity));
    let clicked = buttons.just_released(MouseButton::Left)
        && !pointer.left_dragged
        && !pointer.left_drag_ended
        && !on_order;
    // A right click on a status icon is for the icon, not for the menu of the member.
    let on_icon = under.0.iter().any(|entity| icons.contains(*entity));
    let menu_asked = buttons.just_released(MouseButton::Right)
        && !pointer.right_dragged
        && !pointer.right_drag_ended
        && !on_icon;
    if !clicked && !menu_asked {
        return;
    }
    let member = under
        .0
        .iter()
        .find_map(|entity| rows.get(*entity).ok())
        .and_then(|row| members.0.get(row.0));
    if let Some(id) = member {
        if target.id != Some(*id) {
            target.id = Some(*id);
        }
        if menu_asked {
            player_menu.request = Some(*id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROTECT: u16 = 40;

    #[test]
    fn the_character_has_the_time_of_its_effects_and_a_member_has_the_icons_only() {
        let mut snap = SceneSnapshot {
            self_char_id: Some(5),
            status_icons: vec![PROTECT, 41],
            status_icon_expiries: vec![1_000, 0],
            ..default()
        };
        snap.party_effects = vec![kuluu_snapshot::PartyMemberEffects {
            id: 2,
            icons: vec![PROTECT],
        }];
        let own = member_effects(&snap, 5);
        assert_eq!(own.len(), 2);
        assert_eq!(own[0].ends_at, 1_000);
        assert_eq!(
            member_effects(&snap, 2),
            vec![Effect {
                icon: PROTECT,
                ends_at: 0
            }]
        );
        assert!(member_effects(&snap, 9).is_empty());
        let line = effect_line(own[0], 900, false);
        assert_eq!(line, "Protect  1:40");
        assert_eq!(effect_line(own[1], 900, false), "Shell");
        assert_eq!(
            time_left(2 * SECS_PER_HOUR + 5 * SECS_PER_MINUTE),
            "2 h 05 min"
        );
    }

    fn member(id: u32, party_no: u8) -> PartyMember {
        PartyMember {
            id,
            act_index: 0,
            name: None,
            hp: 100,
            mp: 50,
            tp: 1500,
            hp_pct: 80,
            mp_pct: 40,
            zone_no: 230,
            main_job: 1,
            main_job_lv: 30,
            sub_job: 2,
            sub_job_lv: 15,
            is_party_leader: false,
            is_alliance_leader: false,
            party_no,
            in_mog_house: false,
        }
    }

    #[test]
    fn the_rows_keep_their_order_and_other_parties_are_not_shown() {
        let snap = SceneSnapshot {
            self_char_id: Some(2),
            party: vec![member(1, 0), member(2, 0), member(3, 1)],
            ..default()
        };
        let ids: Vec<u32> = shown_members(&snap).iter().map(|m| m.id).collect();
        assert_eq!(ids, vec![1, 2]);
    }

    #[test]
    fn the_bars_show_the_part_that_is_full_and_the_number() {
        let m = member(1, 0);
        assert_eq!(bar_value(&m, Bar::Health), (80.0, "100".to_string()));
        assert_eq!(bar_value(&m, Bar::Tp), (50.0, "1500".to_string()));
        assert_eq!(job_line(&m), "WAR30/MNK15");
    }
}
