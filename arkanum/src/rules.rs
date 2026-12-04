//! The rules of a companion, in the companions window. Tier: enhanced.
//!
//! A rule has a target, up to four conditions and an action. The server module
//! does the first rule whose conditions are true, each second, for a character
//! that no client controls. The pane has a list with one line for each rule. A
//! click on a rule opens it: a click on one of its parts shows the options for
//! that part, and each change goes to the server module at once. The pane also
//! has the stance and the party role of the character.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::companion::CompanionRequest;
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{CompanionBook, CompanionRule, CompanionRules};

use crate::companions::{picked_entry, CharacterPart, CompanionsUi, Pane};
use crate::rule_text::{
    new_rule, options, part_after, part_label, summary, with_new_condition, without_condition,
    RulePart, ROLES, RULE_CONDITIONS, RULE_SLOTS,
};
use crate::ui::{palette, UnderPointer};

const PANE_WIDTH_PX: f32 = 756.0;
const SUMMARY_WIDTH_PX: f32 = 580.0;
const ENABLED_WIDTH_PX: f32 = 40.0;
const JOIN_WIDTH_PX: f32 = 44.0;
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
/// The window has a button for this many options at most.
const PICK_CELLS: usize = 192;
const STANCE_HEADING: &str = "In a fight it";
const ROLE_HEADING: &str = "Its part in the party is";
const LIST_HEADING: &str = "When you do not control the character, it does the first rule that is \
                            true. Click a rule to change it.";
const EDIT_HEADING: &str = "Click a part of the rule to change it. A line with \"or\" belongs to \
                            the line above it: one of them must be true.";
const NO_PICK: &str = "Click a character to see its rules.";
const NO_ACTIONS: &str = "Bring the character along to add a rule or to change an action.";
const STARTER_LABEL: &str = "Starter rules for its jobs";
const STARTER_CONFIRM_LABEL: &str = "Click again to replace all its rules";
/// The label of each stance, by the number of the server.
const STANCES: [&str; 3] = [
    "attacks with you",
    "stays back and does its rules",
    "does nothing",
];

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RulesUi {
    /// The slot of the rule that is open.
    editing: Option<u8>,
    /// The part of the open rule that the options are for.
    part: Option<RulePart>,
    /// The player clicked the starter rules once, and they replace the rules that are there.
    confirm_starter: bool,
}

#[derive(Component)]
pub struct RulesPane;

/// A part of the pane that shows only at some times.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulesBlock {
    /// The line of one rule in the list, by its slot.
    Row(u8),
    /// The open rule.
    Edit,
    /// One condition of the open rule.
    Condition(u8),
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleButton {
    /// One stance, by the number of the server.
    Stance(u8),
    /// One party role, by the number of the server.
    Role(u8),
    Enabled(u8),
    Open(u8),
    /// Do this rule before the rule above it.
    Up(u8),
    Remove(u8),
    Add,
    Starter,
    Back,
    EditEnabled,
    Part(RulePart),
    /// "And" or "or" between a condition and the one before it.
    Join(u8),
    AddCondition,
    RemoveCondition(u8),
    /// One option for the part, by its place in the list.
    Pick(usize),
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulesText {
    Heading,
    Hint,
}

fn spawn_button(parent: &mut ChildSpawnerCommands, button: RuleButton, label: &str) {
    spawn_wide_button(parent, button, label, Val::Auto);
}

fn spawn_wide_button(
    parent: &mut ChildSpawnerCommands,
    button: RuleButton,
    label: &str,
    width: Val,
) {
    parent.spawn((
        button,
        Node {
            width,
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

fn spawn_text(parent: &mut ChildSpawnerCommands, block: RulesText, font_px: f32) {
    parent.spawn((
        block,
        Text::new(""),
        text_font(font_px),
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

fn column_node(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(gap),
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
            flex_shrink: 0.0,
            ..column_node(PANE_GAP_PX)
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
        pane.spawn((parts_node(), Pickable::IGNORE))
            .with_children(|roles| {
                spawn_word(roles, ROLE_HEADING);
                for (role, label) in ROLES.iter().enumerate() {
                    spawn_button(roles, RuleButton::Role(role as u8), label);
                }
            });
        spawn_text(pane, RulesText::Heading, HEADING_FONT_PX);
        spawn_list(pane);
        spawn_editor(pane);
        spawn_text(pane, RulesText::Hint, TEXT_FONT_PX);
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

fn spawn_list(pane: &mut ChildSpawnerCommands) {
    pane.spawn((column_node(ROW_GAP_PX), Pickable::IGNORE))
        .with_children(|rows| {
            for slot in 0..RULE_SLOTS as u8 {
                rows.spawn((
                    RulesBlock::Row(slot),
                    Node {
                        display: Display::None,
                        ..parts_node()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|parts| {
                    let enabled = RuleButton::Enabled(slot);
                    spawn_wide_button(parts, enabled, "", Val::Px(ENABLED_WIDTH_PX));
                    let open = RuleButton::Open(slot);
                    spawn_wide_button(parts, open, "", Val::Px(SUMMARY_WIDTH_PX));
                    spawn_button(parts, RuleButton::Remove(slot), "Remove");
                    spawn_button(parts, RuleButton::Up(slot), "Up");
                });
            }
        });
    pane.spawn((parts_node(), Pickable::IGNORE))
        .with_children(|foot| {
            spawn_button(foot, RuleButton::Add, "Add a rule");
            spawn_button(foot, RuleButton::Starter, STARTER_LABEL);
        });
}

fn spawn_editor(pane: &mut ChildSpawnerCommands) {
    pane.spawn((
        RulesBlock::Edit,
        Node {
            display: Display::None,
            ..column_node(ROW_GAP_PX)
        },
        Pickable::IGNORE,
    ))
    .with_children(|edit| {
        edit.spawn((parts_node(), Pickable::IGNORE))
            .with_children(|parts| {
                spawn_button(parts, RuleButton::Back, "Back to the list");
                let enabled = RuleButton::EditEnabled;
                spawn_wide_button(parts, enabled, "", Val::Px(ENABLED_WIDTH_PX));
                spawn_word(parts, "Do");
                spawn_button(parts, RuleButton::Part(RulePart::Action), "");
                spawn_word(parts, "on");
                spawn_button(parts, RuleButton::Part(RulePart::Target), "");
                spawn_word(parts, "then wait");
                spawn_button(parts, RuleButton::Part(RulePart::Wait), "");
            });
        for place in 0..RULE_CONDITIONS as u8 {
            edit.spawn((
                RulesBlock::Condition(place),
                Node {
                    display: Display::None,
                    ..parts_node()
                },
                Pickable::IGNORE,
            ))
            .with_children(|parts| {
                if place == 0 {
                    parts
                        .spawn((
                            Node {
                                width: Val::Px(JOIN_WIDTH_PX),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|cell| spawn_word(cell, "when"));
                } else {
                    let join = RuleButton::Join(place);
                    spawn_wide_button(parts, join, "", Val::Px(JOIN_WIDTH_PX));
                }
                for part in [
                    RulePart::Subject(place),
                    RulePart::Amount(place),
                    RulePart::Condition(place),
                    RulePart::Value(place),
                ] {
                    spawn_button(parts, RuleButton::Part(part), "");
                }
                spawn_button(parts, RuleButton::RemoveCondition(place), "X");
            });
        }
        edit.spawn((Node::default(), Pickable::IGNORE))
            .with_children(|foot| {
                spawn_button(foot, RuleButton::AddCondition, "Add a condition");
            });
    });
}

/// The first slot that has no rule.
fn free_slot(rules: &[CompanionRule]) -> Option<u8> {
    (0..RULE_SLOTS as u8).find(|slot| rules.iter().all(|rule| rule.slot != *slot))
}

/// The rule that the server does before the rule in this slot.
fn rule_above(rules: &[CompanionRule], slot: u8) -> Option<&CompanionRule> {
    rules
        .iter()
        .filter(|rule| rule.slot < slot)
        .max_by_key(|rule| rule.slot)
}

/// The two rules after the rule in the slot went above the rule before it: each rule takes the
/// slot of the other.
fn moved_up(rules: &[CompanionRule], slot: u8) -> Option<[CompanionRule; 2]> {
    let rule = rules.iter().find(|rule| rule.slot == slot)?;
    let above = rule_above(rules, slot)?;
    Some([
        CompanionRule {
            slot: above.slot,
            ..rule.clone()
        },
        CompanionRule {
            slot,
            ..above.clone()
        },
    ])
}

fn picked_rules<'a>(book: &'a CompanionBook, ui: &CompanionsUi) -> Option<&'a CompanionRules> {
    let picked = ui.picked?;
    book.rules.iter().find(|entry| entry.char_id == picked)
}

/// The changes to the rules after a click on one of the buttons.
fn click(button: RuleButton, entry: &CompanionRules, ui: &mut RulesUi) -> Vec<CompanionRequest> {
    let char_id = entry.char_id;
    let set = |rule: CompanionRule| vec![CompanionRequest::SetRule { char_id, rule }];
    let in_slot = |slot: u8| entry.rules.iter().find(|rule| rule.slot == slot);
    let open = ui.editing.and_then(in_slot);
    let switched = |rule: &CompanionRule| CompanionRule {
        enabled: !rule.enabled,
        ..rule.clone()
    };
    let confirmed = std::mem::take(&mut ui.confirm_starter);
    match button {
        RuleButton::Stance(stance) if stance != entry.stance => {
            vec![CompanionRequest::Stance { char_id, stance }]
        }
        RuleButton::Role(role) if role != entry.role => {
            vec![CompanionRequest::Role { char_id, role }]
        }
        RuleButton::Enabled(slot) => in_slot(slot).map(switched).map(set).unwrap_or_default(),
        RuleButton::Open(slot) => {
            ui.editing = Some(slot);
            ui.part = None;
            Vec::new()
        }
        RuleButton::Up(slot) => moved_up(&entry.rules, slot)
            .into_iter()
            .flatten()
            .flat_map(set)
            .collect(),
        RuleButton::Remove(slot) => vec![CompanionRequest::RemoveRule { char_id, slot }],
        RuleButton::Add => match (free_slot(&entry.rules), entry.actions.first()) {
            (Some(slot), Some(action)) => {
                ui.editing = Some(slot);
                ui.part = Some(RulePart::Action);
                set(new_rule(slot, *action))
            }
            _ => Vec::new(),
        },
        RuleButton::Starter if confirmed || entry.rules.is_empty() => {
            vec![CompanionRequest::StarterRules { char_id }]
        }
        RuleButton::Starter => {
            ui.confirm_starter = true;
            Vec::new()
        }
        RuleButton::Back => {
            ui.editing = None;
            ui.part = None;
            Vec::new()
        }
        RuleButton::EditEnabled => open.map(switched).map(set).unwrap_or_default(),
        RuleButton::Part(part) => {
            ui.part = Some(part).filter(|part| ui.part != Some(*part));
            Vec::new()
        }
        RuleButton::Join(place) => open
            .and_then(|rule| {
                let mut next = rule.clone();
                let condition = next.conditions.get_mut(usize::from(place))?;
                condition.or = !condition.or;
                Some(set(next))
            })
            .unwrap_or_default(),
        RuleButton::AddCondition => match open.and_then(with_new_condition) {
            Some(next) => {
                ui.part = Some(RulePart::Condition(next.conditions.len() as u8 - 1));
                set(next)
            }
            None => Vec::new(),
        },
        RuleButton::RemoveCondition(place) => {
            ui.part = None;
            open.and_then(|rule| without_condition(rule, place))
                .map(set)
                .unwrap_or_default()
        }
        RuleButton::Pick(place) => {
            let (Some(rule), Some(part)) = (open, ui.part) else {
                return Vec::new();
            };
            let Some((_, next)) = options(rule, part, &entry.actions).into_iter().nth(place) else {
                return Vec::new();
            };
            ui.part = part_after(&next, part);
            if next == *rule {
                Vec::new()
            } else {
                set(next)
            }
        }
        RuleButton::Stance(_) | RuleButton::Role(_) => Vec::new(),
    }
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
        if asked.0 != picked {
            *ui = RulesUi::default();
        }
        *asked = (picked, live);
        if let Some(char_id) = picked {
            ask(CompanionRequest::Rules { char_id });
        }
    }
    let Some(char_id) = picked else {
        return;
    };
    let left =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    if !left {
        return;
    }
    let Some(button) = under.0.iter().find_map(|e| buttons.get(*e).ok()) else {
        return;
    };
    let empty = CompanionRules {
        char_id,
        ..default()
    };
    let entry = picked_rules(book, &companions).unwrap_or(&empty);
    for request in click(*button, entry, &mut ui) {
        ask(request);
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

/// How a button shows: its text, and if it is the current choice.
type Face = (String, bool);

/// The face of a button, or `None` for a button that does not show.
fn face(
    button: RuleButton,
    entry: &CompanionRules,
    ui: &RulesUi,
    picks: &[(String, CompanionRule)],
) -> Option<Face> {
    let plain = |label: &str| Some((label.to_string(), false));
    let on_off = |rule: &CompanionRule| plain(if rule.enabled { "On" } else { "Off" });
    let in_slot = |slot: u8| entry.rules.iter().find(|rule| rule.slot == slot);
    let open = ui.editing.and_then(in_slot);
    let listed = open.is_none();
    let has_actions = !entry.actions.is_empty();
    match button {
        RuleButton::Stance(stance) => STANCES
            .get(usize::from(stance))
            .map(|label| (label.to_string(), stance == entry.stance)),
        RuleButton::Role(role) => ROLES
            .get(usize::from(role))
            .map(|label| (label.to_string(), role == entry.role)),
        RuleButton::Enabled(slot) => in_slot(slot).and_then(on_off),
        RuleButton::Open(slot) => in_slot(slot).map(|rule| (summary(rule), false)),
        RuleButton::Up(slot) => rule_above(&entry.rules, slot).and_then(|_| plain("Up")),
        RuleButton::Remove(_) => plain("Remove"),
        RuleButton::Add => (listed && has_actions && free_slot(&entry.rules).is_some())
            .then(|| plain("Add a rule"))
            .flatten(),
        RuleButton::Starter if !listed || !has_actions => None,
        RuleButton::Starter if ui.confirm_starter => Some((STARTER_CONFIRM_LABEL.into(), true)),
        RuleButton::Starter => plain(STARTER_LABEL),
        RuleButton::Back => plain("Back to the list"),
        RuleButton::EditEnabled => open.and_then(on_off),
        RuleButton::Part(part) => {
            let label = open.and_then(|rule| part_label(rule, part))?;
            Some((label, ui.part == Some(part)))
        }
        RuleButton::Join(place) => {
            let condition = open?.conditions.get(usize::from(place))?;
            plain(if condition.or { "or" } else { "and" })
        }
        RuleButton::AddCondition => {
            with_new_condition(open?)?;
            plain("Add a condition")
        }
        RuleButton::RemoveCondition(place) => {
            without_condition(open?, place)?;
            plain("X")
        }
        RuleButton::Pick(place) => {
            let (label, next) = picks.get(place)?;
            Some((label.clone(), Some(next) == open))
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn update_rules(
    scene: Res<SceneState>,
    companions: Res<CompanionsUi>,
    ui: Res<RulesUi>,
    under: Res<UnderPointer>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<RulesPane>>,
        Query<&mut Node, With<CharacterPart>>,
        Query<(&RulesBlock, &mut Node)>,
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
    for mut part in &mut nodes.p1() {
        set_display(&mut part, !shown);
    }
    if !companions.open || !shown {
        return;
    }
    let book = &scene.snapshot.companions;
    let empty = CompanionRules::default();
    let entry = picked_rules(book, &companions).unwrap_or(&empty);
    let has_pick = picked_entry(book, &companions).is_some();
    let in_slot = |slot: u8| entry.rules.iter().find(|rule| rule.slot == slot);
    let open = ui.editing.and_then(in_slot);
    let picks = match (open, ui.part) {
        (Some(rule), Some(part)) => options(rule, part, &entry.actions),
        _ => Vec::new(),
    };

    for (block, mut node) in &mut nodes.p2() {
        let visible = match block {
            RulesBlock::Row(slot) => open.is_none() && in_slot(*slot).is_some(),
            RulesBlock::Edit => open.is_some(),
            RulesBlock::Condition(place) => {
                open.is_some_and(|rule| usize::from(*place) < rule.conditions.len())
            }
        };
        set_display(&mut node, has_pick && visible);
    }
    for (entity, button, mut node, mut fill, mut text) in &mut nodes.p3() {
        let face = face(*button, entry, &ui, &picks).filter(|_| has_pick);
        set_display(&mut node, face.is_some());
        let Some((label, chosen)) = face else {
            continue;
        };
        if text.0 != label {
            text.0 = label;
        }
        let wanted = match (chosen, under.0.contains(&entity)) {
            (true, _) => BUTTON_PICKED,
            (false, true) => BUTTON_HOVER,
            (false, false) => BUTTON_IDLE,
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    for (block, mut text) in &mut texts {
        let value = match block {
            RulesText::Heading if open.is_some() => EDIT_HEADING,
            RulesText::Heading => LIST_HEADING,
            RulesText::Hint if !has_pick => NO_PICK,
            RulesText::Hint if entry.actions.is_empty() => NO_ACTIONS,
            RulesText::Hint => "",
        };
        if text.0 != value {
            text.0 = value.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::{CompanionAction, CompanionCondition};

    const CHAR_ID: u32 = 5;

    fn rule(slot: u8, action: u16) -> CompanionRule {
        CompanionRule {
            slot,
            enabled: true,
            conditions: vec![CompanionCondition::default()],
            action_kind: 9,
            action,
            ..default()
        }
    }

    fn entry(rules: Vec<CompanionRule>) -> CompanionRules {
        let action = |id| CompanionAction {
            kind: 9,
            id,
            select: 0,
        };
        CompanionRules {
            char_id: CHAR_ID,
            rules,
            actions: vec![action(1), action(2)],
            ..default()
        }
    }

    fn set(rule: CompanionRule) -> CompanionRequest {
        CompanionRequest::SetRule {
            char_id: CHAR_ID,
            rule,
        }
    }

    #[test]
    fn a_new_rule_goes_in_the_first_free_slot_and_opens() {
        let mut ui = RulesUi::default();
        let asked = click(RuleButton::Add, &entry(vec![rule(1, 1)]), &mut ui);
        let [CompanionRequest::SetRule { rule: made, .. }] = asked.as_slice() else {
            panic!("the click adds one rule");
        };
        assert_eq!((made.slot, made.enabled), (0, false));
        assert_eq!(ui.editing, Some(0));
        assert_eq!(ui.part, Some(RulePart::Action));

        let full = (0..RULE_SLOTS as u8).map(|slot| rule(slot, 1)).collect();
        assert!(click(RuleButton::Add, &entry(full), &mut RulesUi::default()).is_empty());
    }

    #[test]
    fn a_rule_that_moves_up_takes_the_slot_of_the_rule_above() {
        let entry = entry(vec![rule(0, 1), rule(2, 9)]);
        let mut ui = RulesUi::default();
        assert!(click(RuleButton::Up(0), &entry, &mut ui).is_empty());
        assert_eq!(
            click(RuleButton::Up(2), &entry, &mut ui),
            [set(rule(0, 9)), set(rule(2, 1))]
        );
    }

    #[test]
    fn the_starter_rules_need_a_second_click_when_there_are_rules() {
        let starter = CompanionRequest::StarterRules { char_id: CHAR_ID };
        let mut ui = RulesUi::default();
        assert_eq!(
            click(RuleButton::Starter, &entry(Vec::new()), &mut ui),
            [starter.clone()]
        );
        let entry = entry(vec![rule(0, 1)]);
        assert!(click(RuleButton::Starter, &entry, &mut ui).is_empty());
        // A click on a different button takes the question away.
        click(RuleButton::Back, &entry, &mut ui);
        assert!(click(RuleButton::Starter, &entry, &mut ui).is_empty());
        assert_eq!(click(RuleButton::Starter, &entry, &mut ui), [starter]);
    }

    #[test]
    fn a_click_on_an_option_changes_the_open_rule() {
        let entry = entry(vec![rule(3, 1)]);
        let mut ui = RulesUi::default();
        click(RuleButton::Open(3), &entry, &mut ui);
        click(RuleButton::Part(RulePart::Action), &entry, &mut ui);
        assert_eq!(
            click(RuleButton::Pick(1), &entry, &mut ui),
            [set(rule(3, 2))]
        );
        assert_eq!(ui.part, None);
        // The option that the rule already has changes nothing.
        click(RuleButton::Part(RulePart::Action), &entry, &mut ui);
        assert!(click(RuleButton::Pick(0), &entry, &mut ui).is_empty());
        assert!(click(RuleButton::Pick(0), &entry, &mut ui).is_empty());
    }

    #[test]
    fn a_condition_changes_from_and_to_or() {
        let mut two = rule(0, 1);
        two.conditions.push(CompanionCondition::default());
        let mut ui = RulesUi {
            editing: Some(0),
            ..default()
        };
        let mut next = two.clone();
        next.conditions[1].or = true;
        assert_eq!(
            click(RuleButton::Join(1), &entry(vec![two]), &mut ui),
            [set(next)]
        );
    }
}
