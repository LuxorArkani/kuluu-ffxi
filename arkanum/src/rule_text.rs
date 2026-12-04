//! The words of the rules of a companion, and the options for each part of a rule. Tier:
//! enhanced.
//!
//! The numbers are those of `modules/arkanum/companion_rules.h` in the server tree. A condition
//! reads as a sentence: who it looks at, what must be true, and the value. A condition that
//! counts has a number of characters in the place of the character.

use kuluu_snapshot::{CompanionAction, CompanionCondition, CompanionRule};

/// The server keeps this many rules for one character.
pub const RULE_SLOTS: usize = 12;
/// The server keeps this many conditions for one rule.
pub const RULE_CONDITIONS: usize = 4;

pub mod number {
    pub const SELF: u8 = 0;
    pub const PARTY: u8 = 1;
    pub const ENEMY: u8 = 2;
    pub const PARTNER: u8 = 3;
    pub const FALLEN: u8 = 10;

    pub const LOOK_AT_TARGET: u8 = 0;
    pub const LOOK_AT_SELF: u8 = 1;
    pub const LOOK_AT_PARTNER: u8 = 2;
    pub const LOOK_AT_ENEMY: u8 = 3;
    pub const LOOK_AT_ENEMY_TARGET: u8 = 4;

    pub const ALWAYS: u8 = 0;
    pub const HP_BELOW: u8 = 1;
    pub const HP_AT_LEAST: u8 = 2;
    pub const MP_BELOW: u8 = 3;
    pub const MP_AT_LEAST: u8 = 4;
    pub const TP_BELOW: u8 = 5;
    pub const TP_AT_LEAST: u8 = 6;
    pub const HAS_STATUS: u8 = 9;
    pub const NO_STATUS: u8 = 10;
    pub const ENEMY_ATTACKS_IT: u8 = 12;
    pub const READIES_SKILL: u8 = 17;
    pub const CASTS: u8 = 20;
    pub const ECOSYSTEM: u8 = 27;
    pub const ERASABLE: u8 = 64;
    pub const DISPELABLE: u8 = 65;
    pub const LACKS_EFFECT: u8 = 66;
    pub const BURST: u8 = 67;
    pub const SKILLCHAIN: u8 = 68;
    pub const HAS_ROLE: u8 = 69;
    pub const IN_FIGHT: u8 = 70;
    pub const PARTY_HP_BELOW: u8 = 71;
    pub const PARTY_HAS_STATUS: u8 = 72;
    pub const PARTY_LACKS_STATUS: u8 = 73;
    pub const ENEMIES_AT_LEAST: u8 = 74;

    pub const RANGED_ATTACK: u8 = 1;
    pub const SPELL: u8 = 2;
    pub const ABILITY: u8 = 3;
    pub const WEAPON_SKILL: u8 = 4;

    /// The action is the best spell that the character can cast of the family of the spell.
    pub const SELECT_BEST: u8 = 1;
    /// The action is the spell that removes a bad status of the target.
    pub const SELECT_STATUS_CURE: u8 = 2;
}

const TARGETS: [u8; 5] = [
    number::SELF,
    number::PARTNER,
    number::PARTY,
    number::ENEMY,
    number::FALLEN,
];
const SUBJECTS: [u8; 5] = [
    number::LOOK_AT_TARGET,
    number::LOOK_AT_SELF,
    number::LOOK_AT_PARTNER,
    number::LOOK_AT_ENEMY,
    number::LOOK_AT_ENEMY_TARGET,
];
/// Each condition that the player can pick, and if it must be false.
const CONDITIONS: [(u8, bool); 30] = [
    (number::ALWAYS, false),
    (number::IN_FIGHT, false),
    (number::IN_FIGHT, true),
    (number::HP_BELOW, false),
    (number::HP_AT_LEAST, false),
    (number::MP_BELOW, false),
    (number::MP_AT_LEAST, false),
    (number::TP_BELOW, false),
    (number::TP_AT_LEAST, false),
    (number::HAS_STATUS, false),
    (number::NO_STATUS, false),
    (number::LACKS_EFFECT, false),
    (number::ERASABLE, false),
    (number::DISPELABLE, false),
    (number::HAS_ROLE, false),
    (number::HAS_ROLE, true),
    (number::ENEMY_ATTACKS_IT, false),
    (number::ENEMY_ATTACKS_IT, true),
    (number::CASTS, false),
    (number::READIES_SKILL, false),
    (number::ECOSYSTEM, false),
    (number::ECOSYSTEM, true),
    (number::BURST, false),
    (number::SKILLCHAIN, false),
    (number::PARTY_HP_BELOW, false),
    (number::PARTY_HP_BELOW, true),
    (number::PARTY_HAS_STATUS, false),
    (number::PARTY_LACKS_STATUS, false),
    (number::ENEMIES_AT_LEAST, false),
    (number::ENEMIES_AT_LEAST, true),
];
const PERCENTAGES: [u16; 14] = [10, 15, 20, 25, 30, 40, 50, 60, 65, 70, 75, 80, 90, 100];
const TP_AMOUNTS: [u16; 6] = [500, 1000, 1500, 2000, 2500, 3000];
const MEMBER_AMOUNTS: [u8; 6] = [1, 2, 3, 4, 5, 6];
/// The statuses that a rule can look for: the bad statuses, then the good statuses that a spell,
/// a song or an ability gives.
const STATUSES: [u16; 44] = [
    2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15, 16, 31, 33, 40, 41, 42, 43, 36, 37, 39, 66, 113,
    116, 44, 45, 46, 48, 50, 56, 57, 58, 59, 60, 61, 64, 67, 68, 196, 198, 214, 353,
];
const WAITS: [u16; 9] = [0, 5, 10, 15, 30, 60, 120, 180, 300];
const DEFAULT_PERCENTAGE: u16 = 50;
const DEFAULT_TP: u16 = 1000;
const DEFAULT_MEMBERS: u8 = 2;

/// The party roles by the number of the server. Number 0 is the role of the job.
pub const ROLES: [&str; 6] = ["by its job", "tank", "fighter", "healer", "mage", "shooter"];
/// The types of the enemies that a rule can look for, with the number of the server.
const ECOSYSTEMS: [(u16, &str); 18] = [
    (1, "amorph"),
    (2, "aquan"),
    (3, "arcana"),
    (4, "archaic machine"),
    (5, "beast"),
    (6, "beastman"),
    (7, "bird"),
    (8, "demon"),
    (9, "dragon"),
    (10, "elemental"),
    (11, "empty"),
    (13, "lizard"),
    (14, "luminian"),
    (15, "luminion"),
    (16, "plantoid"),
    (18, "undead"),
    (19, "vermin"),
    (20, "voragean"),
];

/// One part of a rule that the player can pick a value for. The number is the place of the
/// condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulePart {
    Target,
    Action,
    Wait,
    Subject(u8),
    Amount(u8),
    Condition(u8),
    Value(u8),
}

/// The kind of the value of a condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValueKind {
    None,
    Percentage,
    Tp,
    Status,
    Role,
    Ecosystem,
}

fn value_kind(condition: u8) -> ValueKind {
    match condition {
        number::HP_BELOW
        | number::HP_AT_LEAST
        | number::MP_BELOW
        | number::MP_AT_LEAST
        | number::PARTY_HP_BELOW => ValueKind::Percentage,
        number::TP_BELOW | number::TP_AT_LEAST => ValueKind::Tp,
        number::HAS_STATUS
        | number::NO_STATUS
        | number::PARTY_HAS_STATUS
        | number::PARTY_LACKS_STATUS => ValueKind::Status,
        number::HAS_ROLE => ValueKind::Role,
        number::ECOSYSTEM => ValueKind::Ecosystem,
        _ => ValueKind::None,
    }
}

/// The condition counts party members or enemies.
fn counts(condition: u8) -> bool {
    matches!(
        condition,
        number::PARTY_HP_BELOW
            | number::PARTY_HAS_STATUS
            | number::PARTY_LACKS_STATUS
            | number::ENEMIES_AT_LEAST
    )
}

/// The condition looks at one character.
fn has_subject(condition: u8) -> bool {
    !counts(condition)
        && !matches!(
            condition,
            number::ALWAYS | number::IN_FIGHT | number::BURST | number::SKILLCHAIN
        )
}

pub fn target_label(target: u8) -> &'static str {
    match target {
        number::SELF => "itself",
        number::PARTY => "a party member",
        number::ENEMY => "the enemy",
        number::PARTNER => "your character",
        number::FALLEN => "a fallen party member",
        _ => "?",
    }
}

fn subject_label(subject: u8, target: u8) -> &'static str {
    match (subject, target) {
        (number::LOOK_AT_SELF, _) | (number::LOOK_AT_TARGET, number::SELF) => "the companion",
        (number::LOOK_AT_PARTNER, _) | (number::LOOK_AT_TARGET, number::PARTNER) => {
            "your character"
        }
        (number::LOOK_AT_ENEMY, _) | (number::LOOK_AT_TARGET, number::ENEMY) => "the enemy",
        (number::LOOK_AT_ENEMY_TARGET, _) => "the one that the enemy attacks",
        (number::LOOK_AT_TARGET, _) => "that member",
        _ => "?",
    }
}

fn counted_noun(condition: u8) -> &'static str {
    match condition {
        number::ENEMIES_AT_LEAST => "enemies",
        _ => "members",
    }
}

fn amount_label(condition: u8, not: bool, amount: u8) -> String {
    let noun = counted_noun(condition);
    if not {
        format!("fewer than {amount} {noun}")
    } else {
        format!("{amount} or more {noun}")
    }
}

fn condition_label(condition: u8, not: bool) -> &'static str {
    match (condition, not) {
        (number::ALWAYS, _) => "it can",
        (number::HP_BELOW, false) | (number::HP_AT_LEAST, true) => "has HP below",
        (number::HP_AT_LEAST, false) | (number::HP_BELOW, true) => "has HP of at least",
        (number::MP_BELOW, false) | (number::MP_AT_LEAST, true) => "has MP below",
        (number::MP_AT_LEAST, false) | (number::MP_BELOW, true) => "has MP of at least",
        (number::TP_BELOW, false) | (number::TP_AT_LEAST, true) => "has TP below",
        (number::TP_AT_LEAST, false) | (number::TP_BELOW, true) => "has TP of at least",
        (number::HAS_STATUS, false) | (number::NO_STATUS, true) => "has the status",
        (number::NO_STATUS, false) | (number::HAS_STATUS, true) => "does not have the status",
        (number::ENEMY_ATTACKS_IT, false) => "is under attack",
        (number::ENEMY_ATTACKS_IT, true) => "is not under attack",
        (number::READIES_SKILL, false) => "readies a skill",
        (number::READIES_SKILL, true) => "does not ready a skill",
        (number::CASTS, false) => "casts a spell",
        (number::CASTS, true) => "does not cast a spell",
        (number::ECOSYSTEM, false) => "is of the type",
        (number::ECOSYSTEM, true) => "is not of the type",
        (number::ERASABLE, false) => "has a status for Erase",
        (number::ERASABLE, true) => "has no status for Erase",
        (number::DISPELABLE, false) => "has a status for Dispel",
        (number::DISPELABLE, true) => "has no status for Dispel",
        (number::LACKS_EFFECT, false) => "does not have the effect yet",
        (number::LACKS_EFFECT, true) => "has the effect",
        (number::BURST, false) => "the spell makes a magic burst",
        (number::BURST, true) => "the spell makes no magic burst",
        (number::SKILLCHAIN, false) => "the weapon skill makes a skillchain",
        (number::SKILLCHAIN, true) => "the weapon skill makes no skillchain",
        (number::HAS_ROLE, false) => "is a",
        (number::HAS_ROLE, true) => "is not a",
        (number::IN_FIGHT, false) => "there is a fight",
        (number::IN_FIGHT, true) => "there is no fight",
        (number::PARTY_HP_BELOW, _) => "have HP below",
        (number::PARTY_HAS_STATUS, _) => "have the status",
        (number::PARTY_LACKS_STATUS, _) => "do not have the status",
        (number::ENEMIES_AT_LEAST, _) => "fight the party",
        _ => "?",
    }
}

/// The text of a condition in the list of the options, where it has no subject and no value.
fn condition_option_label(condition: u8, not: bool) -> String {
    let label = condition_label(condition, not);
    if condition == number::HAS_ROLE {
        return format!("{label} tank, healer, ...");
    }
    if !counts(condition) {
        return label.to_string();
    }
    format!("{} {label}", amount_label(condition, not, DEFAULT_MEMBERS))
}

fn status_label(status: u16) -> String {
    ffxi_vocab::status_names::lookup(status)
        .map_or_else(|| format!("status {status}"), str::to_string)
}

fn value_label(condition: u8, value: u16) -> String {
    match value_kind(condition) {
        ValueKind::None => String::new(),
        ValueKind::Percentage => format!("{value}%"),
        ValueKind::Tp => value.to_string(),
        ValueKind::Status => status_label(value),
        ValueKind::Role => ROLES.get(usize::from(value)).unwrap_or(&"?").to_string(),
        ValueKind::Ecosystem => ECOSYSTEMS
            .iter()
            .find(|(id, _)| *id == value)
            .map_or_else(|| format!("type {value}"), |(_, name)| name.to_string()),
    }
}

/// The values that the condition can have. A condition with no value gives an empty list.
fn value_options(condition: u8) -> Vec<u16> {
    match value_kind(condition) {
        ValueKind::None => Vec::new(),
        ValueKind::Percentage => PERCENTAGES.to_vec(),
        ValueKind::Tp => TP_AMOUNTS.to_vec(),
        ValueKind::Status => STATUSES
            .into_iter()
            .filter(|status| ffxi_vocab::status_names::lookup(*status).is_some())
            .collect(),
        ValueKind::Role => (1..ROLES.len() as u16).collect(),
        ValueKind::Ecosystem => ECOSYSTEMS.iter().map(|(id, _)| *id).collect(),
    }
}

fn action_label(kind: u8, id: u16, select: u8) -> String {
    if select == number::SELECT_STATUS_CURE {
        return "Remove a bad status".to_string();
    }
    let (name, word) = match kind {
        number::RANGED_ATTACK => return "Ranged attack".to_string(),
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

/// The text of one part of the rule, or `None` for a part that the rule does not have.
pub fn part_label(rule: &CompanionRule, part: RulePart) -> Option<String> {
    let condition = |place: u8| rule.conditions.get(usize::from(place));
    match part {
        RulePart::Target => Some(target_label(rule.target).to_string()),
        RulePart::Action => Some(action_label(rule.action_kind, rule.action, rule.select)),
        RulePart::Wait => Some(wait_label(rule.wait)),
        RulePart::Subject(place) => condition(place)
            .filter(|condition| has_subject(condition.kind))
            .map(|condition| subject_label(condition.subject, rule.target).to_string()),
        RulePart::Amount(place) => condition(place)
            .filter(|condition| counts(condition.kind))
            .map(|condition| amount_label(condition.kind, condition.not, condition.amount)),
        RulePart::Condition(place) => condition(place)
            .map(|condition| condition_label(condition.kind, condition.not).to_string()),
        RulePart::Value(place) => condition(place)
            .filter(|condition| value_kind(condition.kind) != ValueKind::None)
            .map(|condition| value_label(condition.kind, condition.value)),
    }
}

/// The rule in one line. A condition does not name its character again when the condition before
/// it has the same one.
pub fn summary(rule: &CompanionRule) -> String {
    let mut line = format!(
        "{} on {}",
        action_label(rule.action_kind, rule.action, rule.select),
        target_label(rule.target)
    );
    let mut named = None;
    for (place, condition) in rule.conditions.iter().enumerate() {
        line.push(' ');
        line.push_str(match place {
            0 => "when",
            _ if condition.or => "or",
            _ => "and",
        });
        let place = place as u8;
        let subject = part_label(rule, RulePart::Subject(place));
        let labels = [
            subject.clone().filter(|_| subject != named),
            part_label(rule, RulePart::Amount(place)),
            part_label(rule, RulePart::Condition(place)),
            part_label(rule, RulePart::Value(place)),
        ];
        for label in labels.into_iter().flatten() {
            line.push(' ');
            line.push_str(&label);
        }
        named = subject;
    }
    if rule.wait > 0 {
        line.push_str(&format!(", then wait {}", wait_label(rule.wait)));
    }
    line
}

/// The condition after the player picked a different kind. It keeps the value when the new kind
/// can have it.
fn with_kind(condition: CompanionCondition, kind: u8, not: bool) -> CompanionCondition {
    let options = value_options(kind);
    let keeps =
        value_kind(kind) == value_kind(condition.kind) && options.contains(&condition.value);
    let value = if keeps {
        condition.value
    } else {
        match value_kind(kind) {
            ValueKind::Percentage => DEFAULT_PERCENTAGE,
            ValueKind::Tp => DEFAULT_TP,
            _ => options.first().copied().unwrap_or_default(),
        }
    };
    CompanionCondition {
        or: condition.or,
        not,
        subject: if has_subject(kind) {
            condition.subject
        } else {
            number::LOOK_AT_TARGET
        },
        kind,
        amount: match (counts(kind), condition.amount) {
            (false, _) => 0,
            (true, 0) => DEFAULT_MEMBERS,
            (true, amount) => amount,
        },
        value,
    }
}

/// One option for a part of a rule: its text, and the rule after the player picks it.
pub type RuleOption = (String, CompanionRule);

/// The options for one part of the rule.
pub fn options(
    rule: &CompanionRule,
    part: RulePart,
    actions: &[CompanionAction],
) -> Vec<RuleOption> {
    let with_condition = |place: u8, condition: CompanionCondition| {
        let mut next = rule.clone();
        next.conditions[usize::from(place)] = condition;
        next
    };
    let condition = |place: u8| rule.conditions.get(usize::from(place)).copied();
    match part {
        RulePart::Target => TARGETS
            .into_iter()
            .map(|target| {
                let next = CompanionRule {
                    target,
                    ..rule.clone()
                };
                (target_label(target).to_string(), next)
            })
            .collect(),
        RulePart::Action => actions
            .iter()
            .map(|action| {
                let next = CompanionRule {
                    action_kind: action.kind,
                    action: action.id,
                    select: action.select,
                    ..rule.clone()
                };
                (action_label(action.kind, action.id, action.select), next)
            })
            .collect(),
        RulePart::Wait => WAITS
            .into_iter()
            .map(|wait| {
                let next = CompanionRule {
                    wait,
                    ..rule.clone()
                };
                (wait_label(wait), next)
            })
            .collect(),
        RulePart::Subject(place) => {
            let Some(condition) = condition(place) else {
                return Vec::new();
            };
            let mut found: Vec<RuleOption> = Vec::new();
            for subject in SUBJECTS {
                let label = subject_label(subject, rule.target);
                if found.iter().all(|(other, _)| other != label) {
                    let next = with_condition(
                        place,
                        CompanionCondition {
                            subject,
                            ..condition
                        },
                    );
                    found.push((label.to_string(), next));
                }
            }
            found
        }
        RulePart::Amount(place) => {
            let Some(condition) = condition(place) else {
                return Vec::new();
            };
            MEMBER_AMOUNTS
                .into_iter()
                .map(|amount| {
                    (
                        amount_label(condition.kind, condition.not, amount),
                        with_condition(
                            place,
                            CompanionCondition {
                                amount,
                                ..condition
                            },
                        ),
                    )
                })
                .collect()
        }
        RulePart::Condition(place) => {
            let Some(condition) = condition(place) else {
                return Vec::new();
            };
            CONDITIONS
                .into_iter()
                .map(|(kind, not)| {
                    (
                        condition_option_label(kind, not),
                        with_condition(place, with_kind(condition, kind, not)),
                    )
                })
                .collect()
        }
        RulePart::Value(place) => {
            let Some(condition) = condition(place) else {
                return Vec::new();
            };
            value_options(condition.kind)
                .into_iter()
                .map(|value| {
                    (
                        value_label(condition.kind, value),
                        with_condition(place, CompanionCondition { value, ..condition }),
                    )
                })
                .collect()
        }
    }
}

/// The part that the player sets after this one: a new condition needs its value.
pub fn part_after(rule: &CompanionRule, part: RulePart) -> Option<RulePart> {
    let RulePart::Condition(place) = part else {
        return None;
    };
    let value = RulePart::Value(place);
    part_label(rule, value).map(|_| value)
}

/// The rule with one more condition, which is always true until the player sets it.
pub fn with_new_condition(rule: &CompanionRule) -> Option<CompanionRule> {
    if rule.conditions.len() >= RULE_CONDITIONS {
        return None;
    }
    let mut next = rule.clone();
    next.conditions.push(CompanionCondition::default());
    Some(next)
}

/// The rule without one of its conditions. The last condition stays.
pub fn without_condition(rule: &CompanionRule, place: u8) -> Option<CompanionRule> {
    let place = usize::from(place);
    if rule.conditions.len() < 2 || place >= rule.conditions.len() {
        return None;
    }
    let mut next = rule.clone();
    next.conditions.remove(place);
    next.conditions[0].or = false;
    Some(next)
}

/// A new rule in the slot: the action on the character itself, each time that it can. The rule
/// is off, so that the character does nothing before the player set the rule.
pub fn new_rule(slot: u8, action: CompanionAction) -> CompanionRule {
    CompanionRule {
        slot,
        enabled: false,
        target: number::SELF,
        conditions: vec![CompanionCondition::default()],
        action_kind: action.kind,
        action: action.id,
        wait: 0,
        select: action.select,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn when(kind: u8, value: u16) -> CompanionCondition {
        CompanionCondition {
            kind,
            value,
            ..Default::default()
        }
    }

    fn cure() -> CompanionRule {
        CompanionRule {
            slot: 0,
            enabled: true,
            target: number::PARTY,
            conditions: vec![when(number::HP_BELOW, 50)],
            action_kind: number::SPELL,
            action: 1,
            wait: 0,
            select: number::SELECT_BEST,
        }
    }

    fn pick(rule: &CompanionRule, part: RulePart, label: &str) -> CompanionRule {
        options(rule, part, &[])
            .into_iter()
            .find(|(text, _)| text == label)
            .map(|(_, next)| next)
            .unwrap_or_else(|| panic!("no option {label}"))
    }

    #[test]
    fn a_rule_reads_as_a_sentence() {
        assert_eq!(
            summary(&cure()),
            "Best Cure on a party member when that member has HP below 50%"
        );
        let shout = CompanionRule {
            target: number::ENEMY,
            conditions: vec![
                CompanionCondition {
                    not: true,
                    subject: number::LOOK_AT_ENEMY_TARGET,
                    ..when(number::HAS_ROLE, 1)
                },
                CompanionCondition {
                    or: true,
                    amount: 3,
                    ..when(number::PARTY_HP_BELOW, 40)
                },
                when(number::IN_FIGHT, 0),
            ],
            wait: 30,
            action_kind: 9,
            action: 4,
            select: 0,
            ..cure()
        };
        assert_eq!(
            summary(&shout),
            "action 4 on the enemy when the one that the enemy attacks is not a tank or 3 or more \
             members have HP below 40% and there is a fight, then wait 30 s"
        );
        let haste = CompanionRule {
            conditions: vec![
                when(number::LACKS_EFFECT, 0),
                when(number::HAS_ROLE, 2),
                CompanionCondition {
                    or: true,
                    ..when(number::HAS_ROLE, 1)
                },
            ],
            ..shout
        };
        assert_eq!(
            summary(&haste),
            "action 4 on the enemy when the enemy does not have the effect yet and is a fighter \
             or is a tank, then wait 30 s"
        );
    }

    #[test]
    fn a_new_condition_gets_a_value_that_it_can_have() {
        let part = RulePart::Condition(0);
        let next = pick(&cure(), part, "has HP of at least");
        assert_eq!(next.conditions, [when(number::HP_AT_LEAST, 50)]);
        assert_eq!(part_after(&next, part), Some(RulePart::Value(0)));
        let next = pick(&next, part, "has TP of at least");
        assert_eq!(next.conditions, [when(number::TP_AT_LEAST, DEFAULT_TP)]);
        let next = pick(&next, part, "2 or more members have HP below");
        assert_eq!(next.conditions[0].amount, DEFAULT_MEMBERS);
        assert_eq!(next.conditions[0].value, DEFAULT_PERCENTAGE);
        let next = pick(&next, RulePart::Amount(0), "3 or more members");
        assert_eq!(next.conditions[0].amount, 3);
        let next = pick(&next, part, "it can");
        assert_eq!(next.conditions, [when(number::ALWAYS, 0)]);
        assert_eq!(part_after(&next, part), None);
    }

    #[test]
    fn a_value_does_not_go_to_a_condition_of_a_different_kind() {
        let sick = pick(&cure(), RulePart::Condition(0), "has the status");
        let role = pick(&sick, RulePart::Condition(0), "is a tank, healer, ...");
        assert_eq!(role.conditions[0].value, 1);
        let next = pick(&role, RulePart::Value(0), "healer");
        assert_eq!(next.conditions[0].value, 3);
    }

    #[test]
    fn each_option_has_a_text_of_its_own() {
        for part in [
            RulePart::Target,
            RulePart::Wait,
            RulePart::Subject(0),
            RulePart::Condition(0),
            RulePart::Value(0),
        ] {
            let found = options(&cure(), part, &[]);
            let mut labels: Vec<_> = found.iter().map(|(label, _)| label.clone()).collect();
            assert!(labels.iter().all(|label| !label.contains('?')), "{part:?}");
            labels.sort();
            labels.dedup();
            assert_eq!(labels.len(), found.len(), "{part:?}");
        }
        // The target of this rule is the enemy, so the list has the enemy only once.
        let on_enemy = CompanionRule {
            target: number::ENEMY,
            ..cure()
        };
        let subjects = options(&on_enemy, RulePart::Subject(0), &[]);
        assert_eq!(subjects.len(), SUBJECTS.len() - 1);
    }

    #[test]
    fn a_condition_comes_and_goes_and_one_stays() {
        let mut rule = cure();
        assert_eq!(without_condition(&rule, 0), None);
        for _ in 1..RULE_CONDITIONS {
            rule = with_new_condition(&rule).unwrap();
        }
        assert_eq!(with_new_condition(&rule), None);
        rule.conditions[1].or = true;
        let rule = without_condition(&rule, 0).unwrap();
        assert_eq!(rule.conditions.len(), RULE_CONDITIONS - 1);
        assert!(!rule.conditions[0].or);
    }

    #[test]
    fn the_actions_have_their_names() {
        assert_eq!(action_label(9, 4, 0), "action 4");
        assert_eq!(action_label(number::RANGED_ATTACK, 0, 0), "Ranged attack");
        assert_eq!(
            action_label(number::SPELL, 14, number::SELECT_STATUS_CURE),
            "Remove a bad status"
        );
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
}
