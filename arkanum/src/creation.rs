//! The choices for a new character. Tier: client-only.
//!
//! The login screen shows these choices when the player makes a new character. The lobby takes
//! the name, the race, the job, the nation, the build and the face. The face byte holds the face
//! and the hair: `face * 2 + hair`.

use kuluu_session::lobby_client::CharCreateSpec;

const NAME_MIN: usize = 3;
const NAME_MAX: usize = 15;
const HAIRS_PER_FACE: u8 = 2;

/// A row of choices on the creation form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pick {
    Race,
    Job,
    Nation,
    Build,
    Face,
    Hair,
}

const RACES: &[(u8, &str)] = &[
    (1, "Hume M"),
    (2, "Hume F"),
    (3, "Elvaan M"),
    (4, "Elvaan F"),
    (5, "Taru M"),
    (6, "Taru F"),
    (7, "Mithra"),
    (8, "Galka"),
];

/// The server lets a new character start only with these jobs.
const JOBS: &[(u8, &str)] = &[
    (1, "WAR"),
    (2, "MNK"),
    (3, "WHM"),
    (4, "BLM"),
    (5, "RDM"),
    (6, "THF"),
];

const NATIONS: &[(u8, &str)] = &[(0, "San d'Oria"), (1, "Bastok"), (2, "Windurst")];

const BUILDS: &[(u8, &str)] = &[(0, "Small"), (1, "Medium"), (2, "Large")];

const FACES: &[(u8, &str)] = &[
    (0, "1"),
    (1, "2"),
    (2, "3"),
    (3, "4"),
    (4, "5"),
    (5, "6"),
    (6, "7"),
    (7, "8"),
];

const HAIRS: &[(u8, &str)] = &[(0, "A"), (1, "B")];

impl Pick {
    pub const EACH: [Pick; 6] = [
        Pick::Race,
        Pick::Job,
        Pick::Nation,
        Pick::Build,
        Pick::Face,
        Pick::Hair,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Pick::Race => "Race",
            Pick::Job => "Job",
            Pick::Nation => "Nation",
            Pick::Build => "Build",
            Pick::Face => "Face",
            Pick::Hair => "Hair",
        }
    }

    /// The value and the words of each choice in the row.
    pub fn options(self) -> &'static [(u8, &'static str)] {
        match self {
            Pick::Race => RACES,
            Pick::Job => JOBS,
            Pick::Nation => NATIONS,
            Pick::Build => BUILDS,
            Pick::Face => FACES,
            Pick::Hair => HAIRS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Creation {
    pub name: String,
    race: u8,
    job: u8,
    nation: u8,
    build: u8,
    face: u8,
    hair: u8,
}

impl Default for Creation {
    fn default() -> Self {
        Self {
            name: String::new(),
            race: 1,
            job: 1,
            nation: 0,
            build: 1,
            face: 0,
            hair: 0,
        }
    }
}

impl Creation {
    pub fn value(&self, pick: Pick) -> u8 {
        match pick {
            Pick::Race => self.race,
            Pick::Job => self.job,
            Pick::Nation => self.nation,
            Pick::Build => self.build,
            Pick::Face => self.face,
            Pick::Hair => self.hair,
        }
    }

    pub fn set(&mut self, pick: Pick, value: u8) {
        if !pick.options().iter().any(|(one, _)| *one == value) {
            return;
        }
        match pick {
            Pick::Race => self.race = value,
            Pick::Job => self.job = value,
            Pick::Nation => self.nation = value,
            Pick::Build => self.build = value,
            Pick::Face => self.face = value,
            Pick::Hair => self.hair = value,
        }
    }

    /// The race and the face byte of the lobby, for a preview of the character.
    pub fn look(&self) -> (u8, u8) {
        (self.race, self.face * HAIRS_PER_FACE + self.hair)
    }

    /// A name has only letters. The first letter is a capital and the other letters are not.
    pub fn type_letter(&mut self, letter: char) {
        if !letter.is_ascii_alphabetic() || self.name.len() >= NAME_MAX {
            return;
        }
        let letter = if self.name.is_empty() {
            letter.to_ascii_uppercase()
        } else {
            letter.to_ascii_lowercase()
        };
        self.name.push(letter);
    }

    /// The reason that the server cannot take the name, or None.
    pub fn problem(&self) -> Option<String> {
        if self.name.len() < NAME_MIN {
            return Some(format!(
                "A name has {NAME_MIN} to {NAME_MAX} letters, with no numbers or spaces."
            ));
        }
        None
    }

    pub fn spec(&self) -> CharCreateSpec {
        let (race, face) = self.look();
        CharCreateSpec {
            name: self.name.clone(),
            race,
            job: self.job,
            nation: self.nation,
            size: self.build,
            face,
            // Our server does not skip the opening cutscene.
            skip_intro_cs: 0,
        }
    }
}

/// The line for the player when the server refuses the new character.
pub fn creation_failure(reason: &str) -> String {
    if reason.contains("CHARACTER_NAME_UNAVAILABLE") {
        return "A character has this name already. Pick a different name.".to_string();
    }
    if reason.contains("CHARACTERS_PARAMETERS_ARE_INCORRECT") {
        return "The server did not accept these choices.".to_string();
    }
    format!("The server did not make the character: {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_a_capital_first_letter_and_only_letters() {
        let mut creation = Creation::default();
        for letter in "aRK1 one".chars() {
            creation.type_letter(letter);
        }
        assert_eq!(creation.name, "Arkone");
        for letter in "abcdefghijklmnop".chars() {
            creation.type_letter(letter);
        }
        assert_eq!(creation.name.len(), NAME_MAX);
    }

    #[test]
    fn a_short_name_is_a_problem() {
        let mut creation = Creation {
            name: "Ab".into(),
            ..Creation::default()
        };
        assert!(creation.problem().is_some());
        creation.name = "Abc".into();
        assert!(creation.problem().is_none());
    }

    #[test]
    fn the_face_byte_holds_the_face_and_the_hair() {
        let mut creation = Creation::default();
        creation.set(Pick::Race, 7);
        creation.set(Pick::Face, 3);
        creation.set(Pick::Hair, 1);
        creation.set(Pick::Job, 9);
        let spec = creation.spec();
        assert_eq!((spec.race, spec.face, spec.job), (7, 7, 1));
    }

    #[test]
    fn a_taken_name_has_its_own_line() {
        let reason = "name check: server rejected with loginErrors code 313 \
                      (CHARACTER_NAME_UNAVAILABLE)";
        assert!(creation_failure(reason).contains("Pick a different name"));
    }
}
