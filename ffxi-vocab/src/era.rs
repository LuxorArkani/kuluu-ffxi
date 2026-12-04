//! The values of a server of the level 75 era. The other tables of this crate have the values
//! of the retail game. When a client connects to an era server, it calls [`use_level_75_era`],
//! and the costs, times and levels of `job_book` and `cast_time` are then those of that server.

use std::sync::atomic::{AtomicBool, Ordering};

include!("era_table.rs");
include!("era_names_table.rs");

/// The highest level of a job on an era server.
pub const ERA_JOB_LEVEL: u8 = 75;

static LEVEL_75_ERA: AtomicBool = AtomicBool::new(false);

pub fn use_level_75_era() {
    LEVEL_75_ERA.store(true, Ordering::Relaxed);
}

pub fn is_level_75_era() -> bool {
    LEVEL_75_ERA.load(Ordering::Relaxed)
}

pub(crate) struct EraSpell {
    pub mp_cost: u16,
    pub cast_ms: u16,
    pub recast_ms: u32,
    pub levels: &'static [u8],
}

/// The cast time of a spell that the era changes, for a caller that has the time of the game files.
pub fn spell_cast_time_ms(id: u16) -> Option<u16> {
    spell(id).map(|spell| spell.cast_ms)
}

/// The values of a spell that the era changes. None when the era is off.
pub(crate) fn spell(id: u16) -> Option<EraSpell> {
    if !is_level_75_era() {
        return None;
    }
    spell_of_table(id)
}

pub(crate) struct EraAbility {
    pub level: u8,
    pub recast_secs: u16,
    /// The number of the recast timer.
    pub timer: u16,
}

/// The values of an ability that the era changes. None when the era is off.
pub(crate) fn ability(id: u16) -> Option<EraAbility> {
    if !is_level_75_era() {
        return None;
    }
    let index = ERA_ABILITIES.binary_search_by_key(&id, |row| row.0).ok()?;
    let (_, level, recast_secs, timer) = ERA_ABILITIES[index];
    Some(EraAbility {
        level,
        recast_secs,
        timer,
    })
}

/// The jobs that can use an item that the era changes. Bit 0 is job 1. None when the era is off.
pub fn equipment_jobs(item: u16) -> Option<u32> {
    if !is_level_75_era() {
        return None;
    }
    let index = ERA_EQUIPMENT_JOBS
        .binary_search_by_key(&item, |row| row.0)
        .ok()?;
    Some(ERA_EQUIPMENT_JOBS[index].1)
}

/// The name of a monster or an NPC of the era versions of Dynamis and Limbus. The game files have
/// a different name for its id. None when the era is off.
pub fn entity_name(id: u32) -> Option<&'static str> {
    if !is_level_75_era() {
        return None;
    }
    name_of_table(id)
}

fn name_of_table(id: u32) -> Option<&'static str> {
    let index = ERA_NAMES.binary_search_by_key(&id, |row| row.0).ok()?;
    Some(ERA_NAMES[index].1)
}

fn spell_of_table(id: u16) -> Option<EraSpell> {
    let index = ERA_SPELLS.binary_search_by_key(&id, |row| row.0).ok()?;
    let (_, mp_cost, cast_ms, recast_ms, levels) = &ERA_SPELLS[index];
    Some(EraSpell {
        mp_cost: *mp_cost,
        cast_ms: *cast_ms,
        recast_ms: *recast_ms,
        levels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The switch is for the whole process, so these tests read the table and do not set it.
    #[test]
    fn the_table_has_the_era_values_in_id_order() {
        const FIRE: u16 = 144;
        const RERAISE: u16 = 135;
        const WHITE_MAGE: usize = 3;
        let fire = spell_of_table(FIRE).unwrap();
        assert_eq!(
            (fire.mp_cost, fire.cast_ms, fire.recast_ms),
            (24, 2250, 10250)
        );
        assert_eq!(spell_of_table(RERAISE).unwrap().levels[WHITE_MAGE - 1], 33);
        assert!(ERA_SPELLS.is_sorted_by_key(|row| row.0));
        assert!(ERA_ABILITIES.is_sorted_by_key(|row| row.0));
        assert!(spell(FIRE).is_none());
    }

    #[test]
    fn the_monsters_of_dynamis_have_their_era_names() {
        const FIRST_MONSTER_OF_DYNAMIS_SAN_DORIA: u32 = 17_534_977;
        assert_eq!(
            name_of_table(FIRST_MONSTER_OF_DYNAMIS_SAN_DORIA),
            Some("Serjeant Tombstone")
        );
        assert!(ERA_NAMES.is_sorted_by_key(|row| row.0));
        assert!(ERA_EQUIPMENT_JOBS.is_sorted_by_key(|row| row.0));
        assert!(entity_name(FIRST_MONSTER_OF_DYNAMIS_SAN_DORIA).is_none());
    }
}
