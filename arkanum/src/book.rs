//! The window of the spells, the abilities and the weapon skills. Tier: client-only.
//!
//! The P key, or the button on the screen, opens the window. A left click on a
//! row uses the action on the target, as a slot of the action bar does. A right
//! click puts the action in the first empty slot of the action bar. Each row
//! has the cost of the action and the time before the action is ready again.

use bevy::prelude::*;
use kuluu::view_native::action_bar::command_line;
use kuluu_render::hud::action_bar::{
    cooldown_seconds, picker_actions, tile_colour, timer_text, PickerTab, SlotAction, SlotIcon,
    SlotIconLoader,
};
use kuluu_render::hud::style::text_font;
use kuluu_render::snapshot::resolve_self;
use kuluu_render::{MousePointer, SceneState};
use kuluu_snapshot::SceneSnapshot;

use crate::chat::Commander;
use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const WINDOW_WIDTH_PX: f32 = 360.0;
const WINDOW_HOME: Vec2 = Vec2::new(-520.0, -230.0);
const WINDOW_PAD_PX: f32 = 10.0;
const WINDOW_GAP_PX: f32 = 6.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 6.0;
const HALF_PERCENT: f32 = 50.0;
const TITLE_FONT_PX: f32 = 15.0;
const ROW_FONT_PX: f32 = 13.0;
const INFO_FONT_PX: f32 = 12.0;
const ROW_HEIGHT_PX: f32 = 28.0;
const ROW_PAD_X_PX: f32 = 6.0;
const ROW_GAP_PX: f32 = 8.0;
const ROW_RADIUS_PX: f32 = 3.0;
const ICON_PX: f32 = 22.0;
const TAB_PAD_X_PX: f32 = 10.0;
const TAB_PAD_Y_PX: f32 = 4.0;
const TAB_GAP_PX: f32 = 4.0;
const TAB_RADIUS_PX: f32 = 4.0;
const TOGGLE_RIGHT_PX: f32 = 96.0;
const TOGGLE_BOTTOM_PX: f32 = 16.0;
/// The list shows this many rows at one time.
const LIST_ROWS: usize = 12;
/// One step of the wheel moves the list by this many rows.
const WHEEL_ROWS: usize = 3;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const TAB_ACTIVE: Color = Color::srgba(0.71, 0.64, 0.48, 0.35);
const ROW_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const TOO_DEAR: Color = Color::srgb(0.90, 0.45, 0.40);
const TOGGLE_LABEL: &str = "Spells (P)";
const FOOT_HINT: &str = "A click uses the action. A right click puts it on the action bar.";
const EMPTY_LINE: &str = "Your character has none of these.";

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookTab(PickerTab);

const TABS: [(PickerTab, &str); 3] = [
    (PickerTab::Magic, "Magic"),
    (PickerTab::Abilities, "Abilities"),
    (PickerTab::WeaponSkills, "Weapon skills"),
];

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BookUi {
    pub open: bool,
    tab: PickerTab,
    scroll: usize,
}

#[derive(Component)]
pub struct BookWindow;

#[derive(Component)]
pub struct BookToggle;

#[derive(Component)]
pub struct BookClose;

#[derive(Component)]
pub struct BookRow(usize);

#[derive(Component)]
pub struct BookIcon(usize);

#[derive(Component)]
pub struct BookName(usize);

#[derive(Component)]
pub struct BookInfo(usize);

#[derive(Component)]
pub struct BookEmpty;

fn button_node() -> Node {
    Node {
        padding: UiRect::axes(Val::Px(TAB_PAD_X_PX), Val::Px(TAB_PAD_Y_PX)),
        border_radius: BorderRadius::all(Val::Px(TAB_RADIUS_PX)),
        ..default()
    }
}

pub fn spawn_book(mut commands: Commands) {
    commands.spawn((
        BookToggle,
        UiBlock,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(TOGGLE_RIGHT_PX),
            bottom: Val::Px(TOGGLE_BOTTOM_PX),
            border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
            ..button_node()
        },
        BackgroundColor(palette::PANEL),
        BorderColor::all(palette::EDGE),
        Text::new(TOGGLE_LABEL),
        text_font(ROW_FONT_PX),
        TextColor(palette::TEXT),
    ));
    commands
        .spawn((
            BookWindow,
            UiBlock,
            Movable::at("book", WINDOW_HOME),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Percent(HALF_PERCENT),
                margin: UiRect {
                    left: Val::Px(WINDOW_HOME.x),
                    top: Val::Px(WINDOW_HOME.y),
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
            BackgroundColor(palette::WINDOW),
            BorderColor::all(palette::EDGE),
            GlobalZIndex(1),
        ))
        .with_children(|window| {
            window
                .spawn((
                    Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|header| {
                    header.spawn((
                        Text::new("Spells and abilities"),
                        text_font(TITLE_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                    header.spawn((
                        BookClose,
                        button_node(),
                        BackgroundColor(BUTTON_IDLE),
                        Text::new("X"),
                        text_font(ROW_FONT_PX),
                        TextColor(palette::TEXT),
                    ));
                });
            window
                .spawn((
                    Node {
                        column_gap: Val::Px(TAB_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|tabs| {
                    for (tab, label) in TABS {
                        tabs.spawn((
                            BookTab(tab),
                            button_node(),
                            BackgroundColor(BUTTON_IDLE),
                            Text::new(label),
                            text_font(ROW_FONT_PX),
                            TextColor(palette::TEXT),
                        ));
                    }
                });
            window
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        height: Val::Px(LIST_ROWS as f32 * ROW_HEIGHT_PX),
                        border_radius: BorderRadius::all(Val::Px(ROW_RADIUS_PX)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(palette::WELL),
                    Pickable::IGNORE,
                ))
                .with_children(|list| {
                    list.spawn((
                        BookEmpty,
                        Text::new(EMPTY_LINE),
                        text_font(ROW_FONT_PX),
                        TextColor(palette::MUTED),
                        Node {
                            display: Display::None,
                            margin: UiRect::all(Val::Px(ROW_PAD_X_PX)),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    for row in 0..LIST_ROWS {
                        list.spawn((
                            BookRow(row),
                            Node {
                                display: Display::None,
                                height: Val::Px(ROW_HEIGHT_PX),
                                flex_shrink: 0.0,
                                padding: UiRect::horizontal(Val::Px(ROW_PAD_X_PX)),
                                column_gap: Val::Px(ROW_GAP_PX),
                                align_items: AlignItems::Center,
                                border_radius: BorderRadius::all(Val::Px(ROW_RADIUS_PX)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                        ))
                        .with_children(|line| {
                            line.spawn((
                                BookIcon(row),
                                ImageNode::default(),
                                Node {
                                    width: Val::Px(ICON_PX),
                                    height: Val::Px(ICON_PX),
                                    flex_shrink: 0.0,
                                    border_radius: BorderRadius::all(Val::Px(ROW_RADIUS_PX)),
                                    ..default()
                                },
                                BackgroundColor(Color::NONE),
                                Pickable::IGNORE,
                            ));
                            line.spawn((
                                BookName(row),
                                Text::new(""),
                                text_font(ROW_FONT_PX),
                                TextColor(palette::TEXT),
                                Node {
                                    flex_grow: 1.0,
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                            line.spawn((
                                BookInfo(row),
                                Text::new(""),
                                text_font(INFO_FONT_PX),
                                TextColor(palette::MUTED),
                                Pickable::IGNORE,
                            ));
                        });
                    }
                });
            window.spawn((
                Text::new(FOOT_HINT),
                text_font(INFO_FONT_PX),
                TextColor(palette::MUTED),
                Pickable::IGNORE,
            ));
        });
}

fn last_scroll(count: usize) -> usize {
    count.saturating_sub(LIST_ROWS)
}

fn own_mp(snap: &SceneSnapshot) -> u32 {
    resolve_self(&snap.party, snap.self_char_id).map_or(0, |own| own.mp)
}

/// The cost of the action, and that the character does not have it.
fn cost(action: &SlotAction, snap: &SceneSnapshot) -> (String, bool) {
    match action {
        SlotAction::Spell(id) => match ffxi_vocab::job_book::spell(*id) {
            Some((mp, _)) => (format!("{mp} MP"), u32::from(mp) > own_mp(snap)),
            None => (String::new(), false),
        },
        SlotAction::Ability(id) => match ffxi_vocab::job_book::ability_recast_secs(*id) {
            Some(seconds) if seconds > 0 => (format!("each {}", timer_text(seconds.into())), false),
            _ => (String::new(), false),
        },
        SlotAction::WeaponSkill(_) => ("1000 TP".to_string(), false),
        SlotAction::Item(_) | SlotAction::Command(_) => (String::new(), false),
    }
}

/// The small line of a row, and that the action can not start now.
fn info_line(action: &SlotAction, snap: &SceneSnapshot, now: u32) -> (String, bool) {
    let wait = cooldown_seconds(action, snap, now);
    if wait > 0 {
        return (format!("ready in {}", timer_text(wait)), true);
    }
    cost(action, snap)
}

/// The slot that a right click puts the action in: the first empty slot.
fn free_slot(slots: &[Option<SlotAction>]) -> Option<usize> {
    slots.iter().position(Option::is_none)
}

#[allow(clippy::too_many_arguments)]
pub fn book_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    rows: Query<&BookRow>,
    tabs: Query<&BookTab>,
    windows: Query<(), With<BookWindow>>,
    toggles: Query<(), With<BookToggle>>,
    closes: Query<(), With<BookClose>>,
    mut ui: ResMut<BookUi>,
    mut focus: ResMut<TextFocus>,
    mut commander: Commander,
) {
    let mut next = *ui;
    let left =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let right = mouse.just_released(MouseButton::Right)
        && !pointer.right_dragged
        && !pointer.right_drag_ended;
    let over = |query: &Query<(), With<BookToggle>>| under.0.iter().any(|e| query.contains(*e));
    if focus.world_has_keys() {
        if keys.just_pressed(KeyCode::KeyP) {
            next.open = !next.open;
        } else if next.open && keys.just_pressed(KeyCode::Escape) {
            // Escape closes the window, and that press does nothing else.
            next.open = false;
            focus.closed_this_frame = true;
        }
    }
    if left && over(&toggles) {
        next.open = !next.open;
    }
    if next.open && ui.open {
        let actions = picker_actions(next.tab, &commander.scene.snapshot);
        if under.0.iter().any(|e| windows.contains(*e)) && pointer.wheel != 0.0 {
            next.scroll = if pointer.wheel < 0.0 {
                next.scroll.saturating_add(WHEEL_ROWS)
            } else {
                next.scroll.saturating_sub(WHEEL_ROWS)
            };
        }
        next.scroll = next.scroll.min(last_scroll(actions.len()));
        let tab = under.0.iter().find_map(|e| tabs.get(*e).ok());
        let row = under.0.iter().find_map(|e| rows.get(*e).ok());
        if left && under.0.iter().any(|e| closes.contains(*e)) {
            next.open = false;
        } else if let (Some(tab), true) = (tab, left) {
            if next.tab != tab.0 {
                next.tab = tab.0;
                next.scroll = 0;
            }
        } else if let Some(action) = row
            .filter(|_| left || right)
            .and_then(|row| actions.get(next.scroll + row.0))
        {
            if left {
                let snap = &commander.scene.snapshot;
                let target_kind = commander
                    .target
                    .id
                    .and_then(|id| snap.entities.iter().find(|e| e.id == id))
                    .map(|e| e.kind);
                match command_line(action, snap, target_kind) {
                    Ok(line) => commander.run(&line),
                    Err(notice) => commander.system_line(notice),
                }
            } else {
                let line = match free_slot(&commander.bar.slots) {
                    Some(slot) => {
                        commander.bar.slots[slot] = Some(action.clone());
                        format!(
                            "{} is on slot {} of the action bar.",
                            action.label(),
                            slot + 1
                        )
                    }
                    None => "The action bar has no empty slot.".to_string(),
                };
                commander.system_line(line);
            }
        }
    }
    if *ui != next {
        *ui = next;
    }
}

fn set_display(node: &mut Node, visible: bool) {
    let display = if visible {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
}

fn set_colour(colour: &mut Color, value: Color) {
    if *colour != value {
        *colour = value;
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_book(
    scene: Res<SceneState>,
    ui: Res<BookUi>,
    under: Res<UnderPointer>,
    mut loader: SlotIconLoader,
    mut nodes: ParamSet<(
        Query<&mut Node, With<BookWindow>>,
        Query<(Entity, &BookRow, &mut Node, &mut BackgroundColor), Without<BookIcon>>,
        Query<&mut Node, With<BookEmpty>>,
    )>,
    mut icons: Query<(&BookIcon, &mut ImageNode, &mut BackgroundColor), Without<BookRow>>,
    mut texts: ParamSet<(
        Query<(&BookName, &mut Text, &mut TextColor)>,
        Query<(&BookInfo, &mut Text, &mut TextColor)>,
    )>,
    mut buttons: Query<
        (Entity, Option<&BookTab>, &mut BackgroundColor),
        (
            Or<(With<BookTab>, With<BookClose>, With<BookToggle>)>,
            Without<BookRow>,
            Without<BookIcon>,
        ),
    >,
) {
    for (entity, tab, mut fill) in &mut buttons {
        let wanted = if tab.is_some_and(|tab| tab.0 == ui.tab) {
            TAB_ACTIVE
        } else if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        set_colour(&mut fill.0, wanted);
    }
    if let Ok(mut window) = nodes.p0().single_mut() {
        set_display(&mut window, ui.open);
    }
    if !ui.open {
        return;
    }
    let snap = &scene.snapshot;
    let actions = picker_actions(ui.tab, snap);
    let now = kuluu_snapshot::recast_now_unix();
    let at = |row: usize| actions.get(ui.scroll + row);
    if let Ok(mut empty) = nodes.p2().single_mut() {
        set_display(&mut empty, actions.is_empty());
    }
    for (entity, row, mut node, mut fill) in &mut nodes.p1() {
        set_display(&mut node, at(row.0).is_some());
        let wanted = if under.0.contains(&entity) {
            ROW_HOVER
        } else {
            Color::NONE
        };
        set_colour(&mut fill.0, wanted);
    }
    for (icon, mut image, mut fill) in &mut icons {
        let Some(action) = at(icon.0) else {
            continue;
        };
        let kind = action.icon();
        let handle = match kind {
            SlotIcon::Tile(_) => None,
            _ => loader.image(kind),
        };
        set_colour(
            &mut image.color,
            if handle.is_some() {
                Color::WHITE
            } else {
                Color::NONE
            },
        );
        set_colour(
            &mut fill.0,
            if handle.is_some() {
                Color::NONE
            } else {
                tile_colour(kind)
            },
        );
        if let Some(handle) = handle {
            if image.image != handle {
                image.image = handle;
            }
        }
    }
    for (name, mut text, mut colour) in &mut texts.p0() {
        let Some(action) = at(name.0) else {
            continue;
        };
        let label = action.label();
        if text.0 != label {
            text.0 = label;
        }
        let (_, blocked) = info_line(action, snap, now);
        set_colour(
            &mut colour.0,
            if blocked {
                palette::MUTED
            } else {
                palette::TEXT
            },
        );
    }
    for (info, mut text, mut colour) in &mut texts.p1() {
        let Some(action) = at(info.0) else {
            continue;
        };
        let (line, blocked) = info_line(action, snap, now);
        if text.0 != line {
            text.0 = line;
        }
        set_colour(
            &mut colour.0,
            if blocked { TOO_DEAR } else { palette::MUTED },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURE: u16 = 1;

    #[test]
    fn a_spell_shows_its_cost_and_then_the_time_before_it_is_ready() {
        let mut snap = SceneSnapshot::default();
        let cure = SlotAction::Spell(CURE);
        let (line, blocked) = info_line(&cure, &snap, 100);
        assert_eq!(line, "8 MP");
        assert!(blocked, "the snapshot has no MP");
        snap.spell_recasts = vec![(CURE, 130)];
        let (line, blocked) = info_line(&cure, &snap, 100);
        assert_eq!(line, "ready in 30");
        assert!(blocked);
    }

    #[test]
    fn a_right_click_takes_the_first_empty_slot() {
        let mut slots = vec![Some(SlotAction::Spell(CURE)), None, None];
        assert_eq!(free_slot(&slots), Some(1));
        slots[1] = Some(SlotAction::Spell(CURE));
        slots[2] = Some(SlotAction::Spell(CURE));
        assert_eq!(free_slot(&slots), None);
        assert_eq!(last_scroll(LIST_ROWS + 5), 5);
    }
}
