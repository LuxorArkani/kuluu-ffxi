//! What each job can learn: its spells and its job abilities, with the level of each one.
//! The data is from LSB `spell_list.sql` and `abilities.sql`.

include!(concat!(env!("OUT_DIR"), "/spell_book_table.rs"));
include!(concat!(env!("OUT_DIR"), "/ability_book_table.rs"));

/// The highest level a job can have. A spell with a higher level byte comes from job points,
/// not from the level of the job.
pub const MAX_JOB_LEVEL: u8 = 99;

/// The highest level a job can have on the server of this client.
fn job_level_cap() -> u8 {
    if crate::era::is_level_75_era() {
        crate::era::ERA_JOB_LEVEL
    } else {
        MAX_JOB_LEVEL
    }
}

/// vendor/server/sql/spell_list.sql `SET @ELEMENT_*`.
const ELEMENT_NAMES: [&str; 9] = [
    "None", "Fire", "Ice", "Wind", "Earth", "Thunder", "Water", "Light", "Dark",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpellEntry {
    pub id: u16,
    pub level: u8,
    pub mp_cost: u16,
    pub element: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbilityEntry {
    pub id: u16,
    pub level: u8,
    pub recast_secs: u16,
    /// A support job does not get the ability.
    pub main_only: bool,
}

/// The highest level a support job can have: half of the highest main job level.
pub const MAX_SUPPORT_JOB_LEVEL: u8 = MAX_JOB_LEVEL / 2;

fn job_slot(job: u8) -> Option<usize> {
    (job as usize).checked_sub(1)
}

/// The spells the job gets from its level, in level order.
pub fn spells_for_job(job: u8) -> Vec<SpellEntry> {
    let Some(slot) = job_slot(job) else {
        return Vec::new();
    };
    let mut spells: Vec<SpellEntry> = SPELL_BOOK
        .iter()
        .filter_map(|&(id, mp_cost, element, _, levels)| {
            let era = crate::era::spell(id);
            let mp_cost = era.as_ref().map_or(mp_cost, |spell| spell.mp_cost);
            let level = *era
                .as_ref()
                .map_or(levels.as_slice(), |spell| spell.levels)
                .get(slot)?;
            (1..=job_level_cap())
                .contains(&level)
                .then_some(SpellEntry {
                    id,
                    level,
                    mp_cost,
                    element,
                })
        })
        .collect();
    spells.sort_by_key(|spell| (spell.level, spell.id));
    spells
}

/// The job abilities of the job, in level order. An ability of level 0 in the table is there
/// from level 1.
pub fn abilities_for_job(job: u8) -> Vec<AbilityEntry> {
    if job == 0 {
        return Vec::new();
    }
    let mut abilities: Vec<AbilityEntry> = ABILITY_BOOK
        .iter()
        .filter(|&&(_, of_job, _, _, _)| of_job == job)
        .map(|&(id, _, level, recast_secs, main_only)| {
            let (level, recast_secs) = crate::era::ability(id)
                .map_or((level, recast_secs), |era| (era.level, era.recast_secs));
            AbilityEntry {
                id,
                level: level.max(1),
                recast_secs,
                main_only,
            }
        })
        .filter(|ability| ability.level <= job_level_cap())
        .collect();
    abilities.sort_by_key(|ability| (ability.level, ability.id));
    abilities
}

pub fn spell(id: u16) -> Option<(u16, u8)> {
    SPELL_BOOK
        .binary_search_by_key(&id, |&(k, _, _, _, _)| k)
        .ok()
        .map(|i| {
            let mp_cost = crate::era::spell(id).map_or(SPELL_BOOK[i].1, |spell| spell.mp_cost);
            (mp_cost, SPELL_BOOK[i].2)
        })
}

/// The status effect the spell gives, when the server's spell table names one.
pub fn spell_status(id: u16) -> Option<u16> {
    SPELL_BOOK
        .binary_search_by_key(&id, |&(k, _, _, _, _)| k)
        .ok()
        .map(|i| SPELL_BOOK[i].3)
        .filter(|status| *status != 0)
}

pub fn ability_recast_secs(id: u16) -> Option<u16> {
    ABILITY_BOOK
        .binary_search_by_key(&id, |&(k, _, _, _, _)| k)
        .ok()
        .map(|i| crate::era::ability(id).map_or(ABILITY_BOOK[i].3, |era| era.recast_secs))
}

pub fn element_name(element: u8) -> Option<&'static str> {
    ELEMENT_NAMES.get(element as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WARRIOR: u8 = 1;
    const WHITE_MAGE: u8 = 3;
    const CURE: u16 = 1;
    const PROVOKE: u16 = 35;
    const MIGHTY_STRIKES: u16 = 16;

    #[test]
    fn white_mage_gets_cure_at_level_one() {
        let spells = spells_for_job(WHITE_MAGE);
        let cure = spells.iter().find(|spell| spell.id == CURE).unwrap();
        assert_eq!((cure.level, cure.mp_cost), (1, 8));
        assert_eq!(element_name(cure.element), Some("Light"));
        assert_eq!(spells[0].level, 1);
    }

    #[test]
    fn protect_gives_the_protect_status() {
        const PROTECT_SPELL: u16 = 43;
        const PROTECT_STATUS: u16 = 40;
        assert_eq!(spell_status(PROTECT_SPELL), Some(PROTECT_STATUS));
        assert_eq!(spell_status(CURE), None);
    }

    #[test]
    fn warrior_gets_no_spells() {
        assert!(spells_for_job(WARRIOR).is_empty());
    }

    #[test]
    fn warrior_gets_provoke_at_level_five() {
        let abilities = abilities_for_job(WARRIOR);
        let provoke = abilities.iter().find(|a| a.id == PROVOKE).unwrap();
        assert_eq!((provoke.level, provoke.recast_secs), (5, 30));
        let first = abilities.first().unwrap();
        assert_eq!((first.id, first.level), (MIGHTY_STRIKES, 1));
        assert!(first.main_only);
        assert!(!provoke.main_only);
    }
}
