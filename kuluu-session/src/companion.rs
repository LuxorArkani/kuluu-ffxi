//! Enhanced (Arkanum companions): the lines that the client sends to the server module, and the
//! packet with which the module answers.
//!
//! A companion is a different character of the account of the player. The server module puts it
//! in the world with no client. The client asks with lines in the Say channel, which the module
//! reads and does not show. The module answers with packet 0x1F0, which no packet of the game
//! uses. The layout is that of `modules/arkanum/companion.cpp` in the server tree, and for the
//! world settings that of `modules/arkanum/world_settings.cpp`. The offsets
//! here are in the body of the packet, which starts after the 4 bytes of the header.

use kuluu_snapshot::{
    CompanionAction, CompanionBag, CompanionCondition, CompanionEntry, CompanionItem,
    CompanionRule, CompanionSheet, WorldSetting, WorldSettingKind,
};
use serde::{Deserialize, Serialize};

/// The id of the packet of the server module.
pub const ARKANUM_PACKET: u16 = 0x1F0;

const KIND_OFFSET: usize = 0;
const COUNT_OFFSET: usize = 1;

const KIND_ROSTER: u8 = 1;
const KIND_SHEET: u8 = 2;
const KIND_BAG: u8 = 3;
const KIND_ACTIONS: u8 = 5;
const KIND_CONTROL: u8 = 6;
const KIND_GIVEN: u8 = 7;
const KIND_ORDERED: u8 = 8;
const KIND_LOOTED: u8 = 9;
const KIND_CALLED: u8 = 10;
const KIND_SETTING: u8 = 11;
const KIND_RULES: u8 = 12;
const KIND_PAGE: u8 = 13;
const KIND_EQUIPPED: u8 = 14;

const PAGE_SERIAL_OFFSET: usize = 2;
const PAGE_PART_OFFSET: usize = 4;
const PAGE_PARTS_OFFSET: usize = 6;
const PAGE_LENGTH_OFFSET: usize = 8;
const PAGE_TEXT_OFFSET: usize = 10;

const SETTING_INDEX_OFFSET: usize = 2;
const SETTING_KIND_OFFSET: usize = 3;
const SETTING_VALUE_OFFSET: usize = 4;
const SETTING_NORMAL_OFFSET: usize = 8;
const SETTING_LOW_OFFSET: usize = 12;
const SETTING_HIGH_OFFSET: usize = 16;
const SETTING_STEP_OFFSET: usize = 20;
const SETTING_TEXTS_OFFSET: usize = 24;
/// The client keeps the numbers of a setting in thousandths.
const SETTING_SCALE: f32 = 1000.0;

const CALLED_STATE_OFFSET: usize = 2;
const CALLED_WAY_OFFSET: usize = 3;
const CALLED_ID_OFFSET: usize = 4;
const CALLED_TIME_OFFSET: usize = 12;
/// The state of a call that the server began.
pub const CALL_STARTED: u8 = 0;
/// The state of a call that could not begin. The call that runs goes on.
pub const CALL_NOT_NOW: u8 = 3;

const LOOTED_CAUSE_OFFSET: usize = 2;
const LOOTED_ID_OFFSET: usize = 4;
const LOOTED_SLOT_OFFSET: usize = 8;

const ORDERED_CAUSE_OFFSET: usize = 2;
const ORDERED_ID_OFFSET: usize = 4;

const EQUIPPED_CAUSE_OFFSET: usize = 2;
const EQUIPPED_SLOT_OFFSET: usize = 3;
const EQUIPPED_ID_OFFSET: usize = 4;
const EQUIPPED_ITEM_OFFSET: usize = 8;

const GIVEN_CAUSE_OFFSET: usize = 2;
const GIVEN_FROM_OFFSET: usize = 4;
const GIVEN_TO_OFFSET: usize = 8;

const CONTROL_ID_OFFSET: usize = 4;
const CONTROL_OLD_ID_OFFSET: usize = 8;
const CONTROL_INDEX_OFFSET: usize = 12;
const CONTROL_HEADING_OFFSET: usize = 14;
const CONTROL_ENEMY_OFFSET: usize = 16;
const CONTROL_POSITION_OFFSET: usize = 20;

const ROSTER_FIRST_ENTRY: usize = 4;
const ROSTER_ENTRY_SIZE: usize = 28;
const ROSTER_NAME_OFFSET: usize = 12;
const ROSTER_NAME_SIZE: usize = 16;
const ROSTER_FLAG_YOU: u8 = 0x01;
const ROSTER_FLAG_WITH_YOU: u8 = 0x02;
const ROSTER_FLAG_STAYS: u8 = 0x04;

const SHEET_ID_OFFSET: usize = 4;
const SHEET_HP_OFFSET: usize = 8;
const SHEET_MP_OFFSET: usize = 10;
const SHEET_JOBS_OFFSET: usize = 12;
const SHEET_LEVEL_OFFSET: usize = 16;
const SHEET_EQUIP_OFFSET: usize = 40;
const SHEET_GIL_OFFSET: usize = 72;
const SHEET_LIVE_OFFSET: usize = 76;
const SHEET_MAX_HP_OFFSET: usize = 78;
const SHEET_MAX_MP_OFFSET: usize = 80;
const SHEET_STATS_OFFSET: usize = 82;
const SHEET_SIZE: usize = 96;
const SHEET_JOB_COUNT: usize = 24;
const SHEET_EQUIP_SLOTS: usize = 16;
const SHEET_STAT_COUNT: usize = 7;

const BAG_ID_OFFSET: usize = 4;
const BAG_CONTAINER_OFFSET: usize = 8;
const BAG_FIRST_ENTRY: usize = 12;
const BAG_ENTRY_SIZE: usize = 6;

const RULES_STANCE_OFFSET: usize = 2;
const RULES_ROLE_OFFSET: usize = 3;
const RULES_ID_OFFSET: usize = 4;
const RULES_FIRST_ENTRY: usize = 8;
/// The size of a rule without its conditions, which come after it.
const RULE_SIZE: usize = 10;
const CONDITION_SIZE: usize = 6;
const CONDITION_FLAG_OR: u8 = 0x01;
const CONDITION_FLAG_NOT: u8 = 0x02;

const ACTIONS_ID_OFFSET: usize = 4;
const ACTIONS_PART_OFFSET: usize = 8;
const ACTIONS_FIRST_ENTRY: usize = 12;
const ACTIONS_ENTRY_SIZE: usize = 4;

/// What the player tells one companion to do now. The number is the number of the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanionOrder {
    Stand = 0,
    Rest = 1,
    Follow = 2,
    Stay = 3,
    Attack = 4,
    Stop = 5,
}

/// What one character does with an item of the treasure pool. The number is that of the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LootAction {
    /// The character gets the item. The server does it only when no different player shares the
    /// pool.
    Assign = 0,
    Lot = 1,
    Pass = 2,
}

/// What the player asks of the server module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "request", rename_all = "snake_case")]
pub enum CompanionRequest {
    /// The characters of the account.
    List,
    /// The jobs, the equipment and the bags of one character of the account.
    View { char_id: u32 },
    /// Make that character the companion.
    Summon { char_id: u32 },
    /// Send one companion away.
    Dismiss { char_id: u32 },
    /// What one character of the account does in a fight when no client controls it.
    Stance { char_id: u32, stance: u8 },
    /// The rules of one character of the account, and the actions that it can do.
    Rules { char_id: u32 },
    /// Set one rule of one character of the account.
    SetRule { char_id: u32, rule: CompanionRule },
    /// Remove one rule of one character of the account.
    RemoveRule { char_id: u32, slot: u8 },
    /// Replace all the rules of one character in the world with the rules for its jobs.
    StarterRules { char_id: u32 },
    /// The party role of one character of the account. 0 is the role of its job.
    Role { char_id: u32, role: u8 },
    /// Move one item to the main bag of one more character of the team. Quantity 0 is all of
    /// the items in the slot.
    Give {
        from: u32,
        container: u8,
        slot: u8,
        quantity: u32,
        to: u32,
    },
    /// That character wears the item at that place of its bags. Bag slot 0 takes off the item of
    /// that equip slot. The server answers with `CompanionUpdate::Equipped`.
    Equip {
        char_id: u32,
        equip_slot: u8,
        container: u8,
        bag_slot: u8,
    },
    /// Tell one companion what to do now. Only an order to attack uses the enemy.
    Order {
        char_id: u32,
        order: CompanionOrder,
        enemy: u32,
    },
    /// One item of the treasure pool, for one character of the team.
    Loot {
        char_id: u32,
        action: LootAction,
        slot: u8,
    },
    /// The rules of the world that a player can change.
    Settings,
    /// Change one rule of the world. The value is in thousandths. No value is the normal value.
    SetSetting { name: String, value: Option<i32> },
    /// A line for a script of the server, such as "hunts zone". The scripts answer with documents.
    Line { text: String },
}

fn condition_flags(condition: &CompanionCondition) -> u8 {
    let mut flags = 0;
    if condition.or {
        flags |= CONDITION_FLAG_OR;
    }
    if condition.not {
        flags |= CONDITION_FLAG_NOT;
    }
    flags
}

/// The rule that starts at this place in the body, and the place after it.
fn decode_rule(body: &[u8], at: usize) -> Option<(CompanionRule, usize)> {
    let entry = body.get(at..at + RULE_SIZE)?;
    let first = at + RULE_SIZE;
    let end = first + usize::from(entry[9]) * CONDITION_SIZE;
    let conditions = body
        .get(first..end)?
        .chunks_exact(CONDITION_SIZE)
        .map(|part| CompanionCondition {
            or: part[0] & CONDITION_FLAG_OR != 0,
            not: part[0] & CONDITION_FLAG_NOT != 0,
            subject: part[1],
            kind: part[2],
            amount: part[3],
            value: u16::from_le_bytes([part[4], part[5]]),
        })
        .collect();
    let rule = CompanionRule {
        slot: entry[0],
        enabled: entry[1] != 0,
        target: entry[2],
        conditions,
        action_kind: entry[3],
        action: u16_at(entry, 4)?,
        wait: u16_at(entry, 6)?,
        select: entry[8],
    };
    Some((rule, end))
}

impl CompanionRequest {
    /// The line that the server module reads.
    pub fn line(&self) -> String {
        match self {
            CompanionRequest::List => "!!list".to_string(),
            CompanionRequest::View { char_id } => format!("!!view {char_id}"),
            CompanionRequest::Summon { char_id } => format!("!!summon {char_id}"),
            CompanionRequest::Dismiss { char_id } => format!("!!dismiss {char_id}"),
            CompanionRequest::Stance { char_id, stance } => format!("!!stance {char_id} {stance}"),
            CompanionRequest::Rules { char_id } => format!("!!rules {char_id}"),
            CompanionRequest::SetRule { char_id, rule } => {
                let mut line = format!(
                    "!!rule {char_id} {} {} {} {} {} {} {}",
                    rule.slot,
                    u8::from(rule.enabled),
                    rule.target,
                    rule.action_kind,
                    rule.action,
                    rule.wait,
                    rule.select
                );
                for condition in &rule.conditions {
                    line.push_str(&format!(
                        " {} {} {} {} {}",
                        condition_flags(condition),
                        condition.subject,
                        condition.kind,
                        condition.amount,
                        condition.value
                    ));
                }
                line
            }
            CompanionRequest::RemoveRule { char_id, slot } => format!("!!ruledel {char_id} {slot}"),
            CompanionRequest::StarterRules { char_id } => format!("!!starter {char_id}"),
            CompanionRequest::Role { char_id, role } => format!("!!role {char_id} {role}"),
            CompanionRequest::Give {
                from,
                container,
                slot,
                quantity,
                to,
            } => format!("!!give {from} {container} {slot} {quantity} {to}"),
            CompanionRequest::Equip {
                char_id,
                equip_slot,
                container,
                bag_slot,
            } => format!("!!equip {char_id} {equip_slot} {container} {bag_slot}"),
            CompanionRequest::Order {
                char_id,
                order,
                enemy,
            } => format!("!!order {char_id} {} {enemy}", *order as u8),
            CompanionRequest::Loot {
                char_id,
                action,
                slot,
            } => format!("!!loot {char_id} {} {slot}", *action as u8),
            CompanionRequest::Settings => "!!settings".to_string(),
            CompanionRequest::SetSetting { name, value } => match value {
                Some(value) => format!("!!setting {name} {}", *value as f32 / SETTING_SCALE),
                None => format!("!!setting {name} default"),
            },
            CompanionRequest::Line { text } => format!("!!{text}"),
        }
    }
}

/// One answer of the server module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CompanionUpdate {
    Roster {
        roster: Vec<CompanionEntry>,
    },
    /// The sheet comes after the bags of the character.
    Sheet {
        sheet: Box<CompanionSheet>,
    },
    Bag {
        char_id: u32,
        bag: CompanionBag,
    },
    Rules {
        char_id: u32,
        stance: u8,
        role: u8,
        rules: Vec<CompanionRule>,
    },
    /// The list of the actions comes in parts. Part 0 starts the list again.
    Actions {
        char_id: u32,
        part: u8,
        actions: Vec<CompanionAction>,
    },
    /// The answer to a request to give an item. Cause 0 is an item that moved.
    Given {
        cause: u8,
        from: u32,
        to: u32,
    },
    /// The answer to a request to equip an item. Cause 0 is a slot that changed. The item is
    /// the item that the slot has now, 0 when it is empty.
    Equipped {
        cause: u8,
        slot: u8,
        char_id: u32,
        item_id: u16,
    },
    /// The answer to an order. Cause 0 is an order that the companion does.
    Ordered {
        cause: u8,
        char_id: u32,
    },
    /// The answer to a request about an item of the treasure pool. Cause 0 is a request that the
    /// server did.
    Looted {
        cause: u8,
        char_id: u32,
        slot: u8,
    },
    /// A companion comes or goes. The server tells when the call starts and when it ends.
    Called {
        state: u8,
        goes: bool,
        char_id: u32,
        total_ms: u32,
    },
    /// One rule of the world. The server sends each of them, and one again after a change.
    Setting {
        setting: Box<WorldSetting>,
    },
    /// One part of a document of a script. All parts of one document have the same serial number.
    Page {
        serial: u16,
        part: u16,
        parts: u16,
        text: String,
    },
}

/// The answer of the server to a request for the control of a companion. The client stays in
/// the zone: only the character that it controls changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlChange {
    /// False when the server refused. `char_id` is then the character that the client has.
    pub changed: bool,
    /// The character that the client controls now.
    pub char_id: u32,
    /// The character that the client controlled before.
    pub old_id: u32,
    /// The zone index of the character.
    pub act_index: u16,
    pub heading: u8,
    /// The enemy that the character fights. 0 when it does not fight.
    pub enemy_id: u32,
    /// The position in the axes of the client: x, y, and z up.
    pub pos: [f32; 3],
}

/// Reads the answer to a request for control. Each other kind of the packet gives `None`.
pub fn decode_control(body: &[u8]) -> Option<ControlChange> {
    if *body.get(KIND_OFFSET)? != KIND_CONTROL {
        return None;
    }
    // The server gives the position with y up.
    let x = f32_at(body, CONTROL_POSITION_OFFSET)?;
    let up = f32_at(body, CONTROL_POSITION_OFFSET + 4)?;
    let y = f32_at(body, CONTROL_POSITION_OFFSET + 8)?;
    Some(ControlChange {
        changed: *body.get(COUNT_OFFSET)? != 0,
        char_id: u32_at(body, CONTROL_ID_OFFSET)?,
        old_id: u32_at(body, CONTROL_OLD_ID_OFFSET)?,
        act_index: u16_at(body, CONTROL_INDEX_OFFSET)?,
        heading: *body.get(CONTROL_HEADING_OFFSET)?,
        enemy_id: u32_at(body, CONTROL_ENEMY_OFFSET)?,
        pos: [x, y, up],
    })
}

fn f32_at(body: &[u8], at: usize) -> Option<f32> {
    Some(f32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?))
}

fn u16_at(body: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(body.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(body: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?))
}

fn thousandths_at(body: &[u8], at: usize) -> Option<i32> {
    Some((f32_at(body, at)? * SETTING_SCALE).round() as i32)
}

fn decode_setting(body: &[u8]) -> Option<WorldSetting> {
    let mut texts = body
        .get(SETTING_TEXTS_OFFSET..)?
        .split(|byte| *byte == 0)
        .map(|text| String::from_utf8_lossy(text).into_owned());
    Some(WorldSetting {
        index: *body.get(SETTING_INDEX_OFFSET)?,
        kind: match *body.get(SETTING_KIND_OFFSET)? {
            0 => WorldSettingKind::Switch,
            1 => WorldSettingKind::Rate,
            2 => WorldSettingKind::Percent,
            _ => WorldSettingKind::Number,
        },
        value: thousandths_at(body, SETTING_VALUE_OFFSET)?,
        normal: thousandths_at(body, SETTING_NORMAL_OFFSET)?,
        low: thousandths_at(body, SETTING_LOW_OFFSET)?,
        high: thousandths_at(body, SETTING_HIGH_OFFSET)?,
        step: thousandths_at(body, SETTING_STEP_OFFSET)?,
        name: texts.next()?,
        section: texts.next()?,
        label: texts.next()?,
        unit: texts.next()?,
        explanation: texts.next()?,
    })
}

/// Reads the body of the packet. A body that is too short for what it says gives `None`.
pub fn decode(body: &[u8]) -> Option<CompanionUpdate> {
    let kind = *body.get(KIND_OFFSET)?;
    let count = usize::from(*body.get(COUNT_OFFSET)?);
    match kind {
        KIND_ROSTER => {
            let mut roster = Vec::with_capacity(count);
            for index in 0..count {
                let at = ROSTER_FIRST_ENTRY + index * ROSTER_ENTRY_SIZE;
                let entry = body.get(at..at + ROSTER_ENTRY_SIZE)?;
                let name = &entry[ROSTER_NAME_OFFSET..ROSTER_NAME_OFFSET + ROSTER_NAME_SIZE];
                let end = name.iter().position(|b| *b == 0).unwrap_or(name.len());
                let flags = entry[10];
                roster.push(CompanionEntry {
                    char_id: u32_at(entry, 0)?,
                    name: String::from_utf8_lossy(&name[..end]).into_owned(),
                    zone: u16_at(entry, 4)?,
                    main_job: entry[6],
                    main_level: entry[7],
                    sub_job: entry[8],
                    sub_level: entry[9],
                    is_you: flags & ROSTER_FLAG_YOU != 0,
                    with_you: flags & ROSTER_FLAG_WITH_YOU != 0,
                    stays: flags & ROSTER_FLAG_STAYS != 0,
                });
            }
            Some(CompanionUpdate::Roster { roster })
        }
        KIND_SHEET => {
            if body.len() < SHEET_SIZE {
                return None;
            }
            let mut equipment = Vec::with_capacity(SHEET_EQUIP_SLOTS);
            for slot in 0..SHEET_EQUIP_SLOTS {
                equipment.push(u16_at(body, SHEET_EQUIP_OFFSET + slot * 2)?);
            }
            let mut stats = Vec::with_capacity(SHEET_STAT_COUNT);
            for stat in 0..SHEET_STAT_COUNT {
                stats.push(u16_at(body, SHEET_STATS_OFFSET + stat * 2)?);
            }
            Some(CompanionUpdate::Sheet {
                sheet: Box::new(CompanionSheet {
                    char_id: u32_at(body, SHEET_ID_OFFSET)?,
                    hp: u16_at(body, SHEET_HP_OFFSET)?,
                    mp: u16_at(body, SHEET_MP_OFFSET)?,
                    main_job: body[SHEET_JOBS_OFFSET],
                    sub_job: body[SHEET_JOBS_OFFSET + 1],
                    main_level: body[SHEET_JOBS_OFFSET + 2],
                    sub_level: body[SHEET_JOBS_OFFSET + 3],
                    job_levels: body[SHEET_LEVEL_OFFSET..SHEET_LEVEL_OFFSET + SHEET_JOB_COUNT]
                        .to_vec(),
                    equipment,
                    gil: u32_at(body, SHEET_GIL_OFFSET)?,
                    live: body[SHEET_LIVE_OFFSET] != 0,
                    max_hp: u16_at(body, SHEET_MAX_HP_OFFSET)?,
                    max_mp: u16_at(body, SHEET_MAX_MP_OFFSET)?,
                    stats,
                    bags: Vec::new(),
                }),
            })
        }
        KIND_BAG => {
            let mut items = Vec::with_capacity(count);
            for index in 0..count {
                let at = BAG_FIRST_ENTRY + index * BAG_ENTRY_SIZE;
                let entry = body.get(at..at + BAG_ENTRY_SIZE)?;
                items.push(CompanionItem {
                    slot: entry[0],
                    item_id: u16_at(entry, 2)?,
                    quantity: u16_at(entry, 4)?,
                });
            }
            Some(CompanionUpdate::Bag {
                char_id: u32_at(body, BAG_ID_OFFSET)?,
                bag: CompanionBag {
                    container: *body.get(BAG_CONTAINER_OFFSET)?,
                    items,
                },
            })
        }
        KIND_RULES => {
            let mut rules = Vec::with_capacity(count);
            let mut at = RULES_FIRST_ENTRY;
            for _ in 0..count {
                let (rule, end) = decode_rule(body, at)?;
                rules.push(rule);
                at = end;
            }
            Some(CompanionUpdate::Rules {
                char_id: u32_at(body, RULES_ID_OFFSET)?,
                stance: *body.get(RULES_STANCE_OFFSET)?,
                role: *body.get(RULES_ROLE_OFFSET)?,
                rules,
            })
        }
        KIND_PAGE => {
            let length = usize::from(u16_at(body, PAGE_LENGTH_OFFSET)?);
            let text = body.get(PAGE_TEXT_OFFSET..PAGE_TEXT_OFFSET + length)?;
            Some(CompanionUpdate::Page {
                serial: u16_at(body, PAGE_SERIAL_OFFSET)?,
                part: u16_at(body, PAGE_PART_OFFSET)?,
                parts: u16_at(body, PAGE_PARTS_OFFSET)?,
                text: String::from_utf8_lossy(text).into_owned(),
            })
        }
        KIND_GIVEN => Some(CompanionUpdate::Given {
            cause: *body.get(GIVEN_CAUSE_OFFSET)?,
            from: u32_at(body, GIVEN_FROM_OFFSET)?,
            to: u32_at(body, GIVEN_TO_OFFSET)?,
        }),
        KIND_EQUIPPED => Some(CompanionUpdate::Equipped {
            cause: *body.get(EQUIPPED_CAUSE_OFFSET)?,
            slot: *body.get(EQUIPPED_SLOT_OFFSET)?,
            char_id: u32_at(body, EQUIPPED_ID_OFFSET)?,
            item_id: u16_at(body, EQUIPPED_ITEM_OFFSET)?,
        }),
        KIND_ORDERED => Some(CompanionUpdate::Ordered {
            cause: *body.get(ORDERED_CAUSE_OFFSET)?,
            char_id: u32_at(body, ORDERED_ID_OFFSET)?,
        }),
        KIND_LOOTED => Some(CompanionUpdate::Looted {
            cause: *body.get(LOOTED_CAUSE_OFFSET)?,
            char_id: u32_at(body, LOOTED_ID_OFFSET)?,
            slot: *body.get(LOOTED_SLOT_OFFSET)?,
        }),
        KIND_CALLED => Some(CompanionUpdate::Called {
            state: *body.get(CALLED_STATE_OFFSET)?,
            goes: *body.get(CALLED_WAY_OFFSET)? != 0,
            char_id: u32_at(body, CALLED_ID_OFFSET)?,
            total_ms: u32_at(body, CALLED_TIME_OFFSET)?,
        }),
        KIND_SETTING => Some(CompanionUpdate::Setting {
            setting: Box::new(decode_setting(body)?),
        }),
        KIND_ACTIONS => {
            let mut actions = Vec::with_capacity(count);
            for index in 0..count {
                let at = ACTIONS_FIRST_ENTRY + index * ACTIONS_ENTRY_SIZE;
                let entry = body.get(at..at + ACTIONS_ENTRY_SIZE)?;
                actions.push(CompanionAction {
                    kind: entry[0],
                    id: u16_at(entry, 2)?,
                    select: entry[1],
                });
            }
            Some(CompanionUpdate::Actions {
                char_id: u32_at(body, ACTIONS_ID_OFFSET)?,
                part: *body.get(ACTIONS_PART_OFFSET)?,
                actions,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_has_its_place_in_the_document() {
        let mut body = vec![KIND_PAGE, 1, 7, 0, 1, 0, 3, 0, 4, 0];
        body.extend_from_slice(
            b"a	b
  ",
        );
        assert_eq!(
            decode(&body),
            Some(CompanionUpdate::Page {
                serial: 7,
                part: 1,
                parts: 3,
                text: "a	b
"
                .to_string(),
            })
        );
        assert_eq!(decode(&body[..11]), None);
    }

    #[test]
    fn the_answer_to_a_control_request_gives_the_new_character() {
        let mut body = vec![0u8; 32];
        body[KIND_OFFSET] = KIND_CONTROL;
        body[COUNT_OFFSET] = 1;
        body[CONTROL_ID_OFFSET..CONTROL_ID_OFFSET + 4].copy_from_slice(&5u32.to_le_bytes());
        body[CONTROL_OLD_ID_OFFSET..CONTROL_OLD_ID_OFFSET + 4].copy_from_slice(&2u32.to_le_bytes());
        body[CONTROL_INDEX_OFFSET..CONTROL_INDEX_OFFSET + 2]
            .copy_from_slice(&1025u16.to_le_bytes());
        body[CONTROL_HEADING_OFFSET] = 64;
        body[CONTROL_ENEMY_OFFSET..CONTROL_ENEMY_OFFSET + 4].copy_from_slice(&77u32.to_le_bytes());
        for (place, value) in [1.0f32, -3.0, 2.0].into_iter().enumerate() {
            let at = CONTROL_POSITION_OFFSET + place * 4;
            body[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        assert_eq!(
            decode_control(&body),
            Some(ControlChange {
                changed: true,
                char_id: 5,
                old_id: 2,
                act_index: 1025,
                heading: 64,
                enemy_id: 77,
                pos: [1.0, 2.0, -3.0],
            })
        );
        assert_eq!(decode(&body), None);
        body[KIND_OFFSET] = KIND_ROSTER;
        assert_eq!(decode_control(&body), None);
    }

    #[test]
    fn each_request_has_the_line_of_the_server_module() {
        assert_eq!(CompanionRequest::List.line(), "!!list");
        assert_eq!(CompanionRequest::View { char_id: 7 }.line(), "!!view 7");
        assert_eq!(
            CompanionRequest::Summon { char_id: 12 }.line(),
            "!!summon 12"
        );
        assert_eq!(
            CompanionRequest::Dismiss { char_id: 5 }.line(),
            "!!dismiss 5"
        );
        assert_eq!(
            CompanionRequest::Stance {
                char_id: 5,
                stance: 1
            }
            .line(),
            "!!stance 5 1"
        );
        assert_eq!(CompanionRequest::Rules { char_id: 2 }.line(), "!!rules 2");
        assert_eq!(
            CompanionRequest::SetRule {
                char_id: 2,
                rule: haste_rule()
            }
            .line(),
            "!!rule 2 3 1 1 2 57 10 1 0 0 70 0 0 0 0 69 0 2 1 3 69 0 1 2 1 1 3 500"
        );
        assert_eq!(
            CompanionRequest::RemoveRule {
                char_id: 2,
                slot: 3
            }
            .line(),
            "!!ruledel 2 3"
        );
        assert_eq!(
            CompanionRequest::StarterRules { char_id: 2 }.line(),
            "!!starter 2"
        );
        assert_eq!(
            CompanionRequest::Role {
                char_id: 2,
                role: 1
            }
            .line(),
            "!!role 2 1"
        );
    }

    fn haste_rule() -> CompanionRule {
        CompanionRule {
            slot: 3,
            enabled: true,
            target: 1,
            conditions: vec![
                CompanionCondition {
                    kind: 70,
                    ..Default::default()
                },
                CompanionCondition {
                    kind: 69,
                    value: 2,
                    ..Default::default()
                },
                CompanionCondition {
                    or: true,
                    subject: 3,
                    kind: 69,
                    value: 1,
                    ..Default::default()
                },
                CompanionCondition {
                    not: true,
                    subject: 1,
                    kind: 1,
                    amount: 3,
                    value: 500,
                    ..Default::default()
                },
            ],
            action_kind: 2,
            action: 57,
            wait: 10,
            select: 1,
        }
    }

    #[test]
    fn the_longest_rule_fits_in_a_line_of_the_chat() {
        const CHAT_LINE_MAX: usize = 127;
        let condition = CompanionCondition {
            or: true,
            not: true,
            subject: 4,
            kind: 74,
            amount: 18,
            value: 3000,
        };
        let rule = CompanionRule {
            slot: 11,
            enabled: true,
            target: 10,
            conditions: vec![condition; 4],
            action_kind: 4,
            action: 1023,
            wait: 300,
            select: 2,
        };
        let line = CompanionRequest::SetRule {
            char_id: 16_777_215,
            rule,
        }
        .line();
        assert!(line.len() <= CHAT_LINE_MAX, "{} characters", line.len());
    }

    #[test]
    fn the_rules_and_the_actions_of_a_character_decode() {
        let mut body = vec![KIND_RULES, 2, 2, 4];
        body.extend_from_slice(&2u32.to_le_bytes());
        body.extend_from_slice(&[0, 0, 2, 4, 35, 0, 0, 0, 0, 0]);
        body.extend_from_slice(&[3, 1, 1, 2, 57, 0, 10, 0, 1, 4]);
        body.extend_from_slice(&[0, 0, 70, 0, 0, 0]);
        body.extend_from_slice(&[0, 0, 69, 0, 2, 0]);
        body.extend_from_slice(&[1, 3, 69, 0, 1, 0]);
        body.extend_from_slice(&[2, 1, 1, 3]);
        body.extend_from_slice(&500u16.to_le_bytes());
        assert_eq!(
            decode(&body),
            Some(CompanionUpdate::Rules {
                char_id: 2,
                stance: 2,
                role: 4,
                rules: vec![
                    CompanionRule {
                        target: 2,
                        action_kind: 4,
                        action: 35,
                        ..Default::default()
                    },
                    haste_rule(),
                ],
            })
        );
        body.pop();
        assert_eq!(decode(&body), None);

        let mut body = vec![0u8; ACTIONS_FIRST_ENTRY + ACTIONS_ENTRY_SIZE];
        body[KIND_OFFSET] = KIND_ACTIONS;
        body[COUNT_OFFSET] = 1;
        body[ACTIONS_ID_OFFSET..ACTIONS_ID_OFFSET + 4].copy_from_slice(&2u32.to_le_bytes());
        body[ACTIONS_PART_OFFSET] = 1;
        body[ACTIONS_FIRST_ENTRY] = 3;
        body[ACTIONS_FIRST_ENTRY + 1] = 1;
        body[ACTIONS_FIRST_ENTRY + 2..ACTIONS_FIRST_ENTRY + 4]
            .copy_from_slice(&35u16.to_le_bytes());
        assert_eq!(
            decode(&body),
            Some(CompanionUpdate::Actions {
                char_id: 2,
                part: 1,
                actions: vec![CompanionAction {
                    kind: 3,
                    id: 35,
                    select: 1
                }],
            })
        );
    }

    #[test]
    fn a_roster_gives_each_character_with_its_flags() {
        let mut body = vec![0u8; ROSTER_FIRST_ENTRY + 2 * ROSTER_ENTRY_SIZE];
        body[KIND_OFFSET] = KIND_ROSTER;
        body[COUNT_OFFSET] = 2;
        let first = ROSTER_FIRST_ENTRY;
        body[first..first + 4].copy_from_slice(&5u32.to_le_bytes());
        body[first + 4..first + 6].copy_from_slice(&100u16.to_le_bytes());
        body[first + 6] = 3;
        body[first + 7] = 1;
        body[first + 10] = ROSTER_FLAG_YOU;
        body[first + ROSTER_NAME_OFFSET..first + ROSTER_NAME_OFFSET + 6].copy_from_slice(b"Embers");
        let second = first + ROSTER_ENTRY_SIZE;
        body[second..second + 4].copy_from_slice(&2u32.to_le_bytes());
        body[second + 6] = 1;
        body[second + 7] = 20;
        body[second + 8] = 3;
        body[second + 9] = 10;
        body[second + 10] = ROSTER_FLAG_WITH_YOU;
        body[second + ROSTER_NAME_OFFSET..second + ROSTER_NAME_OFFSET + 6]
            .copy_from_slice(b"Smokey");

        let Some(CompanionUpdate::Roster { roster }) = decode(&body) else {
            panic!("the body is a roster");
        };
        assert_eq!(roster.len(), 2);
        assert_eq!(roster[0].name, "Embers");
        assert_eq!(roster[0].zone, 100);
        assert!(roster[0].is_you && !roster[0].with_you);
        assert_eq!(roster[1].name, "Smokey");
        assert_eq!((roster[1].main_job, roster[1].main_level), (1, 20));
        assert_eq!((roster[1].sub_job, roster[1].sub_level), (3, 10));
        assert!(roster[1].with_you && !roster[1].is_you);
    }

    #[test]
    fn a_sheet_gives_the_jobs_the_equipment_and_the_gil() {
        let mut body = vec![0u8; SHEET_SIZE];
        body[KIND_OFFSET] = KIND_SHEET;
        body[SHEET_ID_OFFSET..SHEET_ID_OFFSET + 4].copy_from_slice(&2u32.to_le_bytes());
        body[SHEET_HP_OFFSET..SHEET_HP_OFFSET + 2].copy_from_slice(&127u16.to_le_bytes());
        body[SHEET_JOBS_OFFSET] = 1;
        body[SHEET_JOBS_OFFSET + 2] = 20;
        body[SHEET_LEVEL_OFFSET + 1] = 20;
        body[SHEET_LEVEL_OFFSET + 3] = 10;
        body[SHEET_EQUIP_OFFSET..SHEET_EQUIP_OFFSET + 2].copy_from_slice(&16535u16.to_le_bytes());
        body[SHEET_GIL_OFFSET..SHEET_GIL_OFFSET + 4].copy_from_slice(&70_000u32.to_le_bytes());
        body[SHEET_LIVE_OFFSET] = 1;
        body[SHEET_STATS_OFFSET..SHEET_STATS_OFFSET + 2].copy_from_slice(&33u16.to_le_bytes());

        let Some(CompanionUpdate::Sheet { sheet }) = decode(&body) else {
            panic!("the body is a sheet");
        };
        assert_eq!(sheet.char_id, 2);
        assert_eq!(sheet.hp, 127);
        assert_eq!((sheet.main_job, sheet.main_level), (1, 20));
        assert_eq!(sheet.job_levels[1], 20);
        assert_eq!(sheet.job_levels[3], 10);
        assert_eq!(sheet.equipment[0], 16535);
        assert_eq!(sheet.gil, 70_000);
        assert!(sheet.live);
        assert_eq!(sheet.stats[0], 33);
    }

    #[test]
    fn a_bag_gives_its_items() {
        let mut body = vec![0u8; BAG_FIRST_ENTRY + BAG_ENTRY_SIZE];
        body[KIND_OFFSET] = KIND_BAG;
        body[COUNT_OFFSET] = 1;
        body[BAG_ID_OFFSET..BAG_ID_OFFSET + 4].copy_from_slice(&2u32.to_le_bytes());
        body[BAG_CONTAINER_OFFSET] = 5;
        body[BAG_FIRST_ENTRY] = 9;
        body[BAG_FIRST_ENTRY + 2..BAG_FIRST_ENTRY + 4].copy_from_slice(&4112u16.to_le_bytes());
        body[BAG_FIRST_ENTRY + 4..BAG_FIRST_ENTRY + 6].copy_from_slice(&12u16.to_le_bytes());

        let Some(CompanionUpdate::Bag { char_id, bag }) = decode(&body) else {
            panic!("the body is a bag");
        };
        assert_eq!(char_id, 2);
        assert_eq!(bag.container, 5);
        assert_eq!(
            bag.items,
            vec![CompanionItem {
                slot: 9,
                item_id: 4112,
                quantity: 12
            }]
        );
    }

    #[test]
    fn the_give_line_and_its_answer() {
        let give = CompanionRequest::Give {
            from: 2,
            container: 0,
            slot: 7,
            quantity: 0,
            to: 5,
        };
        assert_eq!(give.line(), "!!give 2 0 7 0 5");
        let mut body = vec![0u8; 12];
        body[KIND_OFFSET] = KIND_GIVEN;
        body[GIVEN_CAUSE_OFFSET] = 3;
        body[GIVEN_FROM_OFFSET..GIVEN_FROM_OFFSET + 4].copy_from_slice(&2u32.to_le_bytes());
        body[GIVEN_TO_OFFSET..GIVEN_TO_OFFSET + 4].copy_from_slice(&5u32.to_le_bytes());
        assert_eq!(
            decode(&body),
            Some(CompanionUpdate::Given {
                cause: 3,
                from: 2,
                to: 5
            })
        );
    }

    #[test]
    fn the_equip_line_and_its_answer() {
        let equip = CompanionRequest::Equip {
            char_id: 5,
            equip_slot: 4,
            container: 8,
            bag_slot: 12,
        };
        assert_eq!(equip.line(), "!!equip 5 4 8 12");
        let mut body = vec![0u8; 12];
        body[KIND_OFFSET] = KIND_EQUIPPED;
        body[EQUIPPED_CAUSE_OFFSET] = 4;
        body[EQUIPPED_SLOT_OFFSET] = 4;
        body[EQUIPPED_ID_OFFSET..EQUIPPED_ID_OFFSET + 4].copy_from_slice(&5u32.to_le_bytes());
        body[EQUIPPED_ITEM_OFFSET..EQUIPPED_ITEM_OFFSET + 2]
            .copy_from_slice(&12_552u16.to_le_bytes());
        assert_eq!(
            decode(&body),
            Some(CompanionUpdate::Equipped {
                cause: 4,
                slot: 4,
                char_id: 5,
                item_id: 12_552
            })
        );
    }

    #[test]
    fn the_order_line_and_its_answer() {
        let order = CompanionRequest::Order {
            char_id: 5,
            order: CompanionOrder::Attack,
            enemy: 17_187_000,
        };
        assert_eq!(order.line(), "!!order 5 4 17187000");
        let mut body = vec![0u8; 8];
        body[KIND_OFFSET] = KIND_ORDERED;
        body[ORDERED_CAUSE_OFFSET] = 2;
        body[ORDERED_ID_OFFSET] = 5;
        assert_eq!(
            decode(&body),
            Some(CompanionUpdate::Ordered {
                cause: 2,
                char_id: 5
            })
        );
    }

    #[test]
    fn the_loot_line_and_its_answer() {
        let loot = CompanionRequest::Loot {
            char_id: 5,
            action: LootAction::Pass,
            slot: 3,
        };
        assert_eq!(loot.line(), "!!loot 5 2 3");
        let mut body = vec![0u8; 12];
        body[KIND_OFFSET] = KIND_LOOTED;
        body[LOOTED_CAUSE_OFFSET] = 4;
        body[LOOTED_ID_OFFSET] = 5;
        body[LOOTED_SLOT_OFFSET] = 3;
        assert_eq!(
            decode(&body),
            Some(CompanionUpdate::Looted {
                cause: 4,
                char_id: 5,
                slot: 3
            })
        );
    }

    #[test]
    fn a_call_has_its_state_its_way_and_its_time() {
        let mut body = vec![0u8; 16];
        body[KIND_OFFSET] = KIND_CALLED;
        body[CALLED_STATE_OFFSET] = 2;
        body[CALLED_WAY_OFFSET] = 1;
        body[CALLED_ID_OFFSET] = 5;
        body[CALLED_TIME_OFFSET..CALLED_TIME_OFFSET + 4].copy_from_slice(&2000u32.to_le_bytes());
        assert_eq!(
            decode(&body),
            Some(CompanionUpdate::Called {
                state: 2,
                goes: true,
                char_id: 5,
                total_ms: 2000
            })
        );
    }

    #[test]
    fn a_world_setting_has_its_numbers_and_its_texts() {
        let mut body = vec![KIND_SETTING, 38, 5, 1];
        for number in [1.5f32, 1.0, 0.0, 10.0, 0.05] {
            body.extend_from_slice(&number.to_le_bytes());
        }
        body.extend_from_slice(b"drops\0Loot\0Items\0\0The chance.\0\0\0");
        let Some(CompanionUpdate::Setting { setting }) = decode(&body) else {
            panic!("the body is a setting");
        };
        assert_eq!(
            *setting,
            WorldSetting {
                index: 5,
                kind: WorldSettingKind::Rate,
                value: 1500,
                normal: 1000,
                low: 0,
                high: 10_000,
                step: 50,
                name: "drops".to_string(),
                section: "Loot".to_string(),
                label: "Items".to_string(),
                unit: String::new(),
                explanation: "The chance.".to_string(),
            }
        );
        let set = |value| CompanionRequest::SetSetting {
            name: "drops".to_string(),
            value,
        };
        assert_eq!(CompanionRequest::Settings.line(), "!!settings");
        assert_eq!(set(Some(1250)).line(), "!!setting drops 1.25");
        assert_eq!(set(Some(2000)).line(), "!!setting drops 2");
        assert_eq!(set(None).line(), "!!setting drops default");
    }

    #[test]
    fn a_body_that_is_too_short_gives_nothing() {
        assert_eq!(decode(&[]), None);
        assert_eq!(decode(&[KIND_ROSTER, 3, 0, 0]), None);
        assert_eq!(decode(&[KIND_SHEET, 0, 0, 0]), None);
        assert_eq!(decode(&[KIND_BAG, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None);
        assert_eq!(decode(&[KIND_LOOTED, 0, 0, 0]), None);
        assert_eq!(decode(&[KIND_CALLED, 1, 0, 0]), None);
        assert_eq!(decode(&[KIND_SETTING, 0, 0, 0]), None);
        assert_eq!(decode(&[12, 0, 0, 0]), None);
    }
}
