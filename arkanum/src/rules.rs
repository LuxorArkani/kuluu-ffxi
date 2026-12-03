//! The rules of a companion, in the companions window. Tier: enhanced.
//!
//! A rule has a target, a condition and an action. The server module does the
//! first rule whose condition is true, each second, for a character that no
//! client controls. This module shows the rules of the character that the
//! player picked, and sends each change to the server module at once. A left
//! click on a part of a rule gives its next value, and a right click gives its
//! value before. A click on the action shows the actions that the character
//! can do. The pane also has the stance of the character: what it does in a
//! fight when no client controls it.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{CompanionAction, CompanionBook, CompanionRule, CompanionRules};

use crate::companions::{picked_entry, CharacterPane, CompanionsUi, Pane};
use crate::ui::{palette, UnderPointer};

const PANE_WIDTH_PX: f32 = 756.0;
const PANE_GAP_PX: f32 = 8.0;
const ROW_GAP_PX: f32 = 4.0;
const PART_GAP_PX: f32 = 6.0;
const HEADING_FONT_PX: f32 = 12.0;
const TEXT_FONT_PX: f32 = 13.0;
const BUTTON_PAD_X_PX: f32 = 8.0;
const BUTTON_PAD_Y_PX: f32 = 4.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const BUTTON_PICKED: Color = Color::srgba(0.98, 0.86, 0.52, 0.22);
/// The server keeps this many rules for one character.
const RULE_SLOTS: usize = 8;
/// The window has a button for this many actions at most.
const PICK_CELLS: usize = 160;
const STANCE_HEADING: &str = "Without your control, in a fight it";
const HEADING: &str =
    "The character does the first rule that is true, when you do not control it. \
     A left click gives the next value, and a right click the value before.";
const NO_PICK: &str = "Click a character to see its rules.";
const NO_ACTIONS: &str = "Bring the character along to add a rule or to change an action.";
const PICK_HEADING: &str = "Click the action for the rule.";
/// The label of each stance, by the number of the server.
const STANCES: [&str; 3] = [
    "attacks with you",
    "stays back and does its rules",
    "does nothing",
];

/// The numbers of the rules of the trusts of the server.
mod number {
    pub const SELF: u8 = 0;
    pub const PARTY: u8 = 1;
    pub const ENEMY: u8 = 2;
    pub const PARTNER: u8 = 3;
    pub const FALLEN: u8 = 10;

    pub const ALWAYS: u8 = 0;
    pub const HP_BELOW: u8 = 1;
    pub const HP_AT_LEAST: u8 = 2;
    pub const MP_BELOW: u8 = 3;
    pub const MP_AT_LEAST: u8 = 4;
    pub const TP_BELOW: u8 = 5;
    pub const TP_AT_LEAST: u8 = 6;
    pub const HAS_STATUS: u8 = 9;
    pub const NO_STATUS: u8 = 10;
    pub const READIES_SKILL: u8 = 17;
    pub const CASTS: u8 = 20;

    pub const SPELL: u8 = 2;
    pub const ABILITY: u8 = 3;
    pub const WEAPON_SKILL: u8 = 4;

    /// The action is the best spell that the character can cast of the family of the spell.
    pub const SELECT_BEST: u8 = 1;
}

const TARGETS: [u8; 5] = [
    number::SELF,
    number::PARTNER,
    number::PARTY,
    number::ENEMY,
    number::FALLEN,
];
const CONDITIONS: [u8; 11] = [
    number::ALWAYS,
    number::HP_BELOW,
    number::HP_AT_LEAST,
    number::MP_BELOW,
    number::MP_AT_LEAST,
    number::TP_BELOW,
    number::TP_AT_LEAST,
    number::HAS_STATUS,
    number::NO_STATUS,
    number::CASTS,
    number::READIES_SKILL,
];
const PERCENTAGES: [u16; 11] = [10, 20, 25, 30, 40, 50, 60, 70, 75, 80, 90];
const TP_AMOUNTS: [u16; 5] = [1000, 1500, 2000, 2500, 3000];
/// The statuses that a rule can look for: the bad statuses that a spell removes, then the good
/// statuses that a spell or an ability gives.
const STATUSES: [u16; 25] = [
    3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 2, 33, 40, 41, 42, 43, 36, 37, 39, 66, 56, 57, 58, 68, 113,
];
const WAITS: [u16; 9] = [0, 5, 10, 15, 30, 60, 120, 180, 300];

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RulesUi {
    /// The slot of the rule that the player picks an action for.
    picking: Option<u8>,
}

#[derive(Component)]
pub struct RulesPane;

/// The row of one rule, by its slot.
#[derive(Component)]
pub struct RuleRow(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulePart {
    Enabled,
    Target,
    Condition,
    Value,
    Action,
    Wait,
    /// Do this rule before the rule above it.
    Up,
    Remove,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleButton {
    Part(u8, RulePart),
    Add,
    /// One action that the player can pick, by its place in the list.
    Pick(usize),
    /// One stance, by the number of the server.
    Stance(u8),
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulesText {
    Hint,
    PickHeading,
}

fn spawn_button(parent: &mut ChildSpawnerCommands, button: RuleButton, label: &str) {
    parent.spawn((
        button,
        Node {
            padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(BUTTON_IDLE),
        Text::new(label),
        text_font(TEXT_FONT_PX),
        TextColor(palette::TEXT),
    ));
}

fn spawn_word(parent: &mut ChildSpawnerCommands, word: &str) {
    parent.spawn((
        Text::new(word),
        text_font(TEXT_FONT_PX),
        TextColor(palette::MUTED),
        Pickable::IGNORE,
    ));
}

fn parts_node() -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(PART_GAP_PX),
        ..default()
    }
}

/// The pane of the rules, as a child of the row of the companions window.
pub fn spawn_rules(row: &mut ChildSpawnerCommands) {
    row.spawn((
        RulesPane,
        Node {
            display: Display::None,
            width: Val::Px(PANE_WIDTH_PX),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(PANE_GAP_PX),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|pane| {
        pane.spawn((parts_node(), Pickable::IGNORE))
            .with_children(|stances| {
                spawn_word(stances, STANCE_HEADING);
                for (stance, label) in STANCES.iter().enumerate() {
                    spawn_button(stances, RuleButton::Stance(stance as u8), label);
                }
            });
        pane.spawn((
            Text::new(HEADING),
            text_font(HEADING_FONT_PX),
            TextColor(palette::MUTED),
            Pickable::IGNORE,
        ));
        pane.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(ROW_GAP_PX),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|rows| {
            for slot in 0..RULE_SLOTS as u8 {
                rows.spawn((
                    RuleRow(slot),
                    Node {
                        display: Display::None,
                        ..parts_node()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|parts| {
                    let part = |part| RuleButton::Part(slot, part);
                    spawn_button(parts, part(RulePart::Enabled), "");
                    spawn_word(parts, "For");
                    spawn_button(parts, part(RulePart::Target), "");
                    spawn_word(parts, "when");
                    spawn_button(parts, part(RulePart::Condition), "");
                    spawn_button(parts, part(RulePart::Value), "");
                    spawn_word(parts, "do");
                    spawn_button(parts, part(RulePart::Action), "");
                    spawn_word(parts, "then wait");
                    spawn_button(parts, part(RulePart::Wait), "");
                    spawn_button(parts, part(RulePart::Up), "Up");
                    spawn_button(parts, part(RulePart::Remove), "Remove");
                });
            }
        });
        pane.spawn((Node::default(), Pickable::IGNORE))
            .with_children(|foot| spawn_button(foot, RuleButton::Add, "Add a rule"));
        pane.spawn((
            RulesText::Hint,
            Text::new(""),
            text_font(TEXT_FONT_PX),
            TextColor(palette::MUTED),
            Pickable::IGNORE,
        ));
        pane.spawn((
            RulesText::PickHeading,
            Text::new(""),
            text_font(HEADING_FONT_PX),
            TextColor(palette::NOTICE),
            Pickable::IGNORE,
        ));
        pane.spawn((
            Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(ROW_GAP_PX),
                row_gap: Val::Px(ROW_GAP_PX),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|picks| {
            for place in 0..PICK_CELLS {
                spawn_button(picks, RuleButton::Pick(place), "");
            }
        });
    });
}

fn target_label(target: u8) -> &'static str {
    match target {
        number::SELF => "itself",
        number::PARTY => "a party member",
        number::ENEMY => "the enemy",
        number::PARTNER => "you",
        number::FALLEN => "a fallen party member",
        _ => "?",
    }
}

fn condition_label(condition: u8) -> &'static str {
    match condition {
        number::ALWAYS => "always",
        number::HP_BELOW => "HP is below",
        number::HP_AT_LEAST => "HP is at least",
        number::MP_BELOW => "MP is below",
        number::MP_AT_LEAST => "MP is at least",
        number::TP_BELOW => "TP is below",
        number::TP_AT_LEAST => "TP is at least",
        number::HAS_STATUS => "it has",
        number::NO_STATUS => "it does not have",
        number::CASTS => "it casts a spell",
        number::READIES_SKILL => "it readies a skill",
        _ => "?",
    }
}

/// The values that the condition can have. A condition with no value gives an empty list.
fn value_options(condition: u8) -> Vec<u16> {
    match condition {
        number::HP_BELOW | number::HP_AT_LEAST | number::MP_BELOW | number::MP_AT_LEAST => {
            PERCENTAGES.to_vec()
        }
        number::TP_BELOW | number::TP_AT_LEAST => TP_AMOUNTS.to_vec(),
        number::HAS_STATUS | number::NO_STATUS => STATUSES
            .iter()
            .copied()
            .filter(|status| ffxi_vocab::status_names::lookup(*status).is_some())
            .collect(),
        _ => Vec::new(),
    }
}

fn value_label(condition: u8, value: u16) -> String {
    match condition {
        number::HP_BELOW | number::HP_AT_LEAST | number::MP_BELOW | number::MP_AT_LEAST => {
            format!("{value}%")
        }
        number::TP_BELOW | number::TP_AT_LEAST => value.to_string(),
        number::HAS_STATUS | number::NO_STATUS => ffxi_vocab::status_names::lookup(value)
            .map_or_else(|| format!("status {value}"), str::to_string),
        _ => String::new(),
    }
}

fn action_label(kind: u8, id: u16, select: u8) -> String {
    let (name, word) = match kind {
        number::SPELL => (ffxi_vocab::spell_names::lookup(id), "spell"),
        number::ABILITY => (ffxi_vocab::ability_names::lookup(id), "ability"),
        number::WEAPON_SKILL => (ffxi_vocab::weapon_skill_names::lookup(id), "weapon skill"),
        _ => (None, "action"),
    };
    let name = name.map_or_else(|| format!("{word} {id}"), str::to_string);
    if select == number::SELECT_BEST {
        format!("Best {name}")
    } else {
        name
    }
}

fn wait_label(wait: u16) -> String {
    match wait {
        0 => "no time".to_string(),
        wait => format!("{wait} s"),
    }
}

/// The option after the current one, or the option before it. A value that is not an option
/// gives the first option.
fn step<T: Copy + PartialEq>(options: &[T], current: T, back: bool) -> Option<T> {
    let count = options.len();
    let Some(place) = options.iter().position(|option| *option == current) else {
        return options.first().copied();
    };
    let next = if back {
        (place + count - 1) % count
    } else {
        (place + 1) % count
    };
    options.get(next).copied()
}

/// The rule after a click on one of its parts. A new condition gets its first value.
fn changed(rule: CompanionRule, part: RulePart, back: bool) -> CompanionRule {
    let mut next = rule;
    match part {
        RulePart::Enabled => next.enabled = !rule.enabled,
        RulePart::Target => next.target = step(&TARGETS, rule.target, back).unwrap_or(rule.target),
        RulePart::Condition => {
            next.condition = step(&CONDITIONS, rule.condition, back).unwrap_or(rule.condition);
            let options = value_options(next.condition);
            if !options.contains(&next.value) {
                next.value = options.first().copied().unwrap_or(0);
            }
        }
        RulePart::Value => {
            next.value = step(&value_options(rule.condition), rule.value, back).unwrap_or(0);
        }
        RulePart::Wait => next.wait = step(&WAITS, rule.wait, back).unwrap_or(0),
        RulePart::Action | RulePart::Up | RulePart::Remove => {}
    }
    next
}

/// The first slot that has no rule.
fn free_slot(rules: &[CompanionRule]) -> Option<u8> {
    (0..RULE_SLOTS as u8).find(|slot| rules.iter().all(|rule| rule.slot != *slot))
}

/// The rule that the server does before the rule in this slot.
fn rule_above(rules: &[CompanionRule], slot: u8) -> Option<CompanionRule> {
    rules
        .iter()
        .filter(|rule| rule.slot < slot)
        .max_by_key(|rule| rule.slot)
        .copied()
}

/// The two rules after the rule in the slot went above the rule before it: each rule takes the
/// slot of the other.
fn moved_up(rules: &[CompanionRule], slot: u8) -> Option<[CompanionRule; 2]> {
    let rule = rules.iter().find(|rule| rule.slot == slot).copied()?;
    let above = rule_above(rules, slot)?;
    Some([
        CompanionRule {
            slot: above.slot,
            ..rule
        },
        CompanionRule { slot, ..above },
    ])
}

/// A new rule in the slot: the action on the character itself, each time that it can. The rule
/// is off, so that the character does nothing before the player set the rule.
fn new_rule(slot: u8, action: CompanionAction) -> CompanionRule {
    CompanionRule {
        slot,
        enabled: false,
        target: number::SELF,
        condition: number::ALWAYS,
        value: 0,
        action_kind: action.kind,
        action: action.id,
        wait: 0,
        select: action.select,
    }
}

fn picked_rules<'a>(book: &'a CompanionBook, ui: &CompanionsUi) -> Option<&'a CompanionRules> {
    let picked = ui.picked?;
    book.rules.iter().find(|entry| entry.char_id == picked)
}

#[allow(clippy::too_many_arguments)]
pub fn rules_input_system(
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    cmd_tx: Option<Res<CommandTx>>,
    companions: Res<CompanionsUi>,
    buttons: Query<&RuleButton>,
    mut ui: ResMut<RulesUi>,
    mut asked: Local<(Option<u32>, Vec<u32>)>,
) {
    let book = &scene.snapshot.companions;
    let ask = |request: CompanionRequest| {
        if let Some(cmd_tx) = &cmd_tx {
            let _ = cmd_tx.0.try_send(AgentCommand::Companion { request });
        }
    };
    let shown = companions.open && companions.pane == Pane::Rules;
    let picked = companions.picked.filter(|_| shown);

    // Ask for the rules when the pane shows a different character, and when a character came or
    // went: the server knows the actions only of a character that is in the world.
    let live: Vec<u32> = book
        .roster
        .iter()
        .filter(|entry| entry.is_you || entry.with_you)
        .map(|entry| entry.char_id)
        .collect();
    if *asked != (picked, live.clone()) {
        *asked = (picked, live);
        ui.picking = None;
        if let Some(char_id) = picked {
            ask(CompanionRequest::Rules { char_id });
        }
    }
    let Some(char_id) = picked else {
        return;
    };
    let empty = CompanionRules::default();
    let entry = picked_rules(book, &companions).unwrap_or(&empty);

    let left =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let right = mouse.just_released(MouseButton::Right);
    if !left && !right {
        return;
    }
    let Some(button) = under.0.iter().find_map(|e| buttons.get(*e).ok()) else {
        return;
    };
    let rule_in = |slot: u8| entry.rules.iter().find(|rule| rule.slot == slot).copied();
    match *button {
        RuleButton::Stance(stance) => {
            if stance != entry.stance {
                ask(CompanionRequest::Stance { char_id, stance });
            }
        }
        RuleButton::Add => {
            if let (Some(slot), Some(action)) = (free_slot(&entry.rules), entry.actions.first()) {
                let rule = new_rule(slot, *action);
                ask(CompanionRequest::SetRule { char_id, rule });
                ui.picking = Some(slot);
            }
        }
        RuleButton::Part(slot, RulePart::Remove) => {
            ask(CompanionRequest::RemoveRule { char_id, slot });
            ui.picking = None;
        }
        RuleButton::Part(slot, RulePart::Up) => {
            if let Some(pair) = moved_up(&entry.rules, slot) {
                for rule in pair {
                    ask(CompanionRequest::SetRule { char_id, rule });
                }
                ui.picking = None;
            }
        }
        RuleButton::Part(slot, RulePart::Action) => {
            ui.picking = match ui.picking {
                Some(open) if open == slot => None,
                _ => Some(slot),
            };
        }
        RuleButton::Part(slot, part) => {
            if let Some(rule) = rule_in(slot) {
                let next = changed(rule, part, right);
                if next != rule {
                    ask(CompanionRequest::SetRule {
                        char_id,
                        rule: next,
                    });
                }
            }
        }
        RuleButton::Pick(place) => {
            let rule = ui.picking.and_then(rule_in);
            if let (Some(mut rule), Some(action)) = (rule, entry.actions.get(place)) {
                rule.action_kind = action.kind;
                rule.action = action.id;
                rule.select = action.select;
                ask(CompanionRequest::SetRule { char_id, rule });
                ui.picking = None;
            }
        }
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

/// The text of one part of a rule, or `None` for a part that does not show.
fn part_label(rules: &[CompanionRule], rule: &CompanionRule, part: RulePart) -> Option<String> {
    Some(match part {
        RulePart::Enabled => if rule.enabled { "On" } else { "Off" }.to_string(),
        RulePart::Target => target_label(rule.target).to_string(),
        RulePart::Condition => condition_label(rule.condition).to_string(),
        RulePart::Value => {
            let label = value_label(rule.condition, rule.value);
            if label.is_empty() {
                return None;
            }
            label
        }
        RulePart::Action => action_label(rule.action_kind, rule.action, rule.select),
        RulePart::Wait => wait_label(rule.wait),
        RulePart::Up => {
            rule_above(rules, rule.slot)?;
            "Up".to_string()
        }
        RulePart::Remove => "Remove".to_string(),
    })
}

#[allow(clippy::type_complexity)]
pub fn update_rules(
    scene: Res<SceneState>,
    companions: Res<CompanionsUi>,
    ui: Res<RulesUi>,
    under: Res<UnderPointer>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<RulesPane>>,
        Query<&mut Node, With<CharacterPane>>,
        Query<(&RuleRow, &mut Node)>,
        Query<(
            Entity,
            &RuleButton,
            &mut Node,
            &mut BackgroundColor,
            &mut Text,
        )>,
    )>,
    mut texts: Query<(&RulesText, &mut Text), Without<RuleButton>>,
) {
    let shown = companions.pane == Pane::Rules;
    if let Ok(mut pane) = nodes.p0().single_mut() {
        set_display(&mut pane, shown);
    }
    if let Ok(mut pane) = nodes.p1().single_mut() {
        set_display(&mut pane, !shown);
    }
    if !companions.open || !shown {
        return;
    }
    let book = &scene.snapshot.companions;
    let empty = CompanionRules::default();
    let entry = picked_rules(book, &companions).unwrap_or(&empty);
    let has_pick = picked_entry(book, &companions).is_some();
    let rule_in = |slot: u8| entry.rules.iter().find(|rule| rule.slot == slot);
    let picking = ui.picking.filter(|slot| rule_in(*slot).is_some());

    for (row, mut node) in &mut nodes.p2() {
        set_display(&mut node, has_pick && rule_in(row.0).is_some());
    }
    for (entity, button, mut node, mut fill, mut text) in &mut nodes.p3() {
        let mut wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        let label = match button {
            RuleButton::Stance(stance) => {
                if has_pick && *stance == entry.stance {
                    wanted = BUTTON_PICKED;
                }
                STANCES
                    .get(usize::from(*stance))
                    .map(|label| label.to_string())
            }
            RuleButton::Add => {
                (has_pick && free_slot(&entry.rules).is_some() && !entry.actions.is_empty())
                    .then(|| "Add a rule".to_string())
            }
            RuleButton::Part(slot, part) => {
                if *part == RulePart::Action && picking == Some(*slot) {
                    wanted = BUTTON_PICKED;
                }
                rule_in(*slot).and_then(|rule| part_label(&entry.rules, rule, *part))
            }
            RuleButton::Pick(place) => {
                let action = entry.actions.get(*place).filter(|_| picking.is_some());
                let current = picking.and_then(rule_in);
                if let (Some(action), Some(rule)) = (action, current) {
                    if (action.kind, action.id, action.select)
                        == (rule.action_kind, rule.action, rule.select)
                    {
                        wanted = BUTTON_PICKED;
                    }
                }
                action.map(|action| action_label(action.kind, action.id, action.select))
            }
        };
        set_display(&mut node, label.is_some());
        if let Some(label) = label {
            if text.0 != label {
                text.0 = label;
            }
        }
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    for (block, mut text) in &mut texts {
        let value = match block {
            RulesText::Hint if !has_pick => NO_PICK,
            RulesText::Hint if entry.actions.is_empty() => NO_ACTIONS,
            RulesText::PickHeading if picking.is_some() => PICK_HEADING,
            _ => "",
        };
        if text.0 != value {
            text.0 = value.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule() -> CompanionRule {
        CompanionRule {
            slot: 0,
            enabled: true,
            target: number::PARTY,
            condition: number::HP_BELOW,
            value: 50,
            action_kind: number::SPELL,
            action: 1,
            wait: 0,
            select: 0,
        }
    }

    #[test]
    fn a_click_gives_the_next_option_and_a_right_click_the_option_before() {
        assert_eq!(step(&WAITS, 0, false), Some(5));
        assert_eq!(step(&WAITS, 0, true), Some(300));
        assert_eq!(step(&WAITS, 300, false), Some(0));
        assert_eq!(step(&WAITS, 7, false), Some(0));
        assert_eq!(step::<u16>(&[], 7, false), None);
    }

    #[test]
    fn a_new_condition_gets_a_value_that_it_can_have() {
        let rule = rule();
        // HP at least keeps the percentage.
        let next = changed(rule, RulePart::Condition, false);
        assert_eq!((next.condition, next.value), (number::HP_AT_LEAST, 50));
        // Always has no value.
        let always = changed(rule, RulePart::Condition, true);
        assert_eq!((always.condition, always.value), (number::ALWAYS, 0));
        let tp = CompanionRule {
            condition: number::MP_AT_LEAST,
            ..rule
        };
        let tp = changed(tp, RulePart::Condition, false);
        assert_eq!((tp.condition, tp.value), (number::TP_BELOW, 1000));
        let casts = CompanionRule {
            condition: number::NO_STATUS,
            ..rule
        };
        let casts = changed(casts, RulePart::Condition, false);
        assert_eq!((casts.condition, casts.value), (number::CASTS, 0));
        assert_eq!(changed(rule, RulePart::Value, false).value, 60);
        assert!(!changed(rule, RulePart::Enabled, false).enabled);
        assert_eq!(changed(rule, RulePart::Target, false).target, number::ENEMY);
    }

    #[test]
    fn each_part_of_a_rule_has_a_text() {
        let rule = rule();
        let rules = [rule];
        let label = |part| part_label(&rules, &rule, part);
        assert_eq!(label(RulePart::Enabled).as_deref(), Some("On"));
        assert_eq!(label(RulePart::Target).as_deref(), Some("a party member"));
        assert_eq!(label(RulePart::Value).as_deref(), Some("50%"));
        assert_eq!(label(RulePart::Wait).as_deref(), Some("no time"));
        // The first rule has no rule above it.
        assert_eq!(label(RulePart::Up), None);
        let always = CompanionRule {
            condition: number::ALWAYS,
            ..rule
        };
        assert_eq!(part_label(&rules, &always, RulePart::Value), None);
        assert_eq!(
            label(RulePart::Action),
            Some(action_label(number::SPELL, 1, 0))
        );
        assert_eq!(action_label(9, 4, 0), "action 4");
        assert_eq!(
            action_label(number::SPELL, 1, number::SELECT_BEST),
            format!("Best {}", action_label(number::SPELL, 1, 0))
        );
    }

    #[test]
    fn a_new_rule_goes_in_the_first_free_slot() {
        let mut rules = vec![rule()];
        assert_eq!(free_slot(&rules), Some(1));
        rules[0].slot = 1;
        assert_eq!(free_slot(&rules), Some(0));
        let full: Vec<CompanionRule> = (0..RULE_SLOTS as u8)
            .map(|slot| CompanionRule { slot, ..rule() })
            .collect();
        assert_eq!(free_slot(&full), None);
        let made = new_rule(
            3,
            CompanionAction {
                kind: number::ABILITY,
                id: 35,
                select: 0,
            },
        );
        assert_eq!((made.slot, made.action_kind, made.action), (3, 3, 35));
        assert!(!made.enabled);
    }

    #[test]
    fn a_rule_that_moves_up_takes_the_slot_of_the_rule_above() {
        let first = rule();
        let third = CompanionRule {
            slot: 2,
            action: 9,
            ..rule()
        };
        let rules = [first, third];
        assert_eq!(moved_up(&rules, 0), None);
        let Some([up, down]) = moved_up(&rules, 2) else {
            panic!("the third rule has a rule above it");
        };
        assert_eq!((up.slot, up.action), (0, 9));
        assert_eq!((down.slot, down.action), (2, 1));
    }
}
