//! Character personality, modeled as the four Myers-Briggs axes.
//!
//! This is intentionally simple for v0.2: four axis enums plus a type code.

use rand::Rng;
use serde::{Deserialize, Serialize};

/// Where a character draws their energy from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnergyAxis {
    Introvert,
    Extravert,
}

/// How a character takes in information.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InformationAxis {
    Sensing,
    Intuition,
}

/// How a character makes decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecisionAxis {
    Thinking,
    Feeling,
}

/// How a character approaches structure and planning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifestyleAxis {
    Judging,
    Perceiving,
}

/// A character's Myers-Briggs personality type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MyersBriggs {
    pub energy: EnergyAxis,
    pub information: InformationAxis,
    pub decision: DecisionAxis,
    pub lifestyle: LifestyleAxis,
}

impl MyersBriggs {
    /// Generates a uniformly random personality from the four axes.
    pub fn random(rng: &mut impl Rng) -> Self {
        Self {
            energy: if rng.gen::<bool>() {
                EnergyAxis::Extravert
            } else {
                EnergyAxis::Introvert
            },
            information: if rng.gen::<bool>() {
                InformationAxis::Intuition
            } else {
                InformationAxis::Sensing
            },
            decision: if rng.gen::<bool>() {
                DecisionAxis::Feeling
            } else {
                DecisionAxis::Thinking
            },
            lifestyle: if rng.gen::<bool>() {
                LifestyleAxis::Perceiving
            } else {
                LifestyleAxis::Judging
            },
        }
    }

    /// Returns the four-letter type code, e.g. `"INFP"`.
    pub fn code(&self) -> String {
        let mut code = String::with_capacity(4);
        code.push(match self.energy {
            EnergyAxis::Introvert => 'I',
            EnergyAxis::Extravert => 'E',
        });
        code.push(match self.information {
            InformationAxis::Sensing => 'S',
            InformationAxis::Intuition => 'N',
        });
        code.push(match self.decision {
            DecisionAxis::Thinking => 'T',
            DecisionAxis::Feeling => 'F',
        });
        code.push(match self.lifestyle {
            LifestyleAxis::Judging => 'J',
            LifestyleAxis::Perceiving => 'P',
        });
        code
    }

    /// The common nickname for this type, e.g. `"The Mediator"`.
    ///
    /// These are the stable labels from `docs/design/myers-briggs-map.md`.
    pub fn name(&self) -> &'static str {
        match (
            self.energy,
            self.information,
            self.decision,
            self.lifestyle,
        ) {
            (EnergyAxis::Introvert, InformationAxis::Intuition, DecisionAxis::Thinking, LifestyleAxis::Judging) => "The Architect",
            (EnergyAxis::Introvert, InformationAxis::Intuition, DecisionAxis::Thinking, LifestyleAxis::Perceiving) => "The Logician",
            (EnergyAxis::Extravert, InformationAxis::Intuition, DecisionAxis::Thinking, LifestyleAxis::Judging) => "The Commander",
            (EnergyAxis::Extravert, InformationAxis::Intuition, DecisionAxis::Thinking, LifestyleAxis::Perceiving) => "The Debater",
            (EnergyAxis::Introvert, InformationAxis::Intuition, DecisionAxis::Feeling, LifestyleAxis::Judging) => "The Advocate",
            (EnergyAxis::Introvert, InformationAxis::Intuition, DecisionAxis::Feeling, LifestyleAxis::Perceiving) => "The Mediator",
            (EnergyAxis::Extravert, InformationAxis::Intuition, DecisionAxis::Feeling, LifestyleAxis::Judging) => "The Protagonist",
            (EnergyAxis::Extravert, InformationAxis::Intuition, DecisionAxis::Feeling, LifestyleAxis::Perceiving) => "The Campaigner",
            (EnergyAxis::Introvert, InformationAxis::Sensing, DecisionAxis::Thinking, LifestyleAxis::Judging) => "The Logistician",
            (EnergyAxis::Introvert, InformationAxis::Sensing, DecisionAxis::Feeling, LifestyleAxis::Judging) => "The Defender",
            (EnergyAxis::Extravert, InformationAxis::Sensing, DecisionAxis::Thinking, LifestyleAxis::Judging) => "The Executive",
            (EnergyAxis::Extravert, InformationAxis::Sensing, DecisionAxis::Feeling, LifestyleAxis::Judging) => "The Consul",
            (EnergyAxis::Introvert, InformationAxis::Sensing, DecisionAxis::Thinking, LifestyleAxis::Perceiving) => "The Virtuoso",
            (EnergyAxis::Introvert, InformationAxis::Sensing, DecisionAxis::Feeling, LifestyleAxis::Perceiving) => "The Adventurer",
            (EnergyAxis::Extravert, InformationAxis::Sensing, DecisionAxis::Thinking, LifestyleAxis::Perceiving) => "The Entrepreneur",
            (EnergyAxis::Extravert, InformationAxis::Sensing, DecisionAxis::Feeling, LifestyleAxis::Perceiving) => "The Entertainer",
        }
    }

    /// The readable label, e.g. `"INFP — The Mediator"`.
    pub fn label(&self) -> String {
        format!("{} — {}", self.code(), self.name())
    }

    /// All sixteen types, in the order used by `docs/design/myers-briggs-map.md`.
    pub const ALL: [MyersBriggs; 16] = [
        mbti(EnergyAxis::Introvert, InformationAxis::Intuition, DecisionAxis::Thinking, LifestyleAxis::Judging),
        mbti(EnergyAxis::Introvert, InformationAxis::Intuition, DecisionAxis::Thinking, LifestyleAxis::Perceiving),
        mbti(EnergyAxis::Extravert, InformationAxis::Intuition, DecisionAxis::Thinking, LifestyleAxis::Judging),
        mbti(EnergyAxis::Extravert, InformationAxis::Intuition, DecisionAxis::Thinking, LifestyleAxis::Perceiving),
        mbti(EnergyAxis::Introvert, InformationAxis::Intuition, DecisionAxis::Feeling, LifestyleAxis::Judging),
        mbti(EnergyAxis::Introvert, InformationAxis::Intuition, DecisionAxis::Feeling, LifestyleAxis::Perceiving),
        mbti(EnergyAxis::Extravert, InformationAxis::Intuition, DecisionAxis::Feeling, LifestyleAxis::Judging),
        mbti(EnergyAxis::Extravert, InformationAxis::Intuition, DecisionAxis::Feeling, LifestyleAxis::Perceiving),
        mbti(EnergyAxis::Introvert, InformationAxis::Sensing, DecisionAxis::Thinking, LifestyleAxis::Judging),
        mbti(EnergyAxis::Introvert, InformationAxis::Sensing, DecisionAxis::Feeling, LifestyleAxis::Judging),
        mbti(EnergyAxis::Extravert, InformationAxis::Sensing, DecisionAxis::Thinking, LifestyleAxis::Judging),
        mbti(EnergyAxis::Extravert, InformationAxis::Sensing, DecisionAxis::Feeling, LifestyleAxis::Judging),
        mbti(EnergyAxis::Introvert, InformationAxis::Sensing, DecisionAxis::Thinking, LifestyleAxis::Perceiving),
        mbti(EnergyAxis::Introvert, InformationAxis::Sensing, DecisionAxis::Feeling, LifestyleAxis::Perceiving),
        mbti(EnergyAxis::Extravert, InformationAxis::Sensing, DecisionAxis::Thinking, LifestyleAxis::Perceiving),
        mbti(EnergyAxis::Extravert, InformationAxis::Sensing, DecisionAxis::Feeling, LifestyleAxis::Perceiving),
    ];
}

/// Const constructor for [`MyersBriggs`], used by [`MyersBriggs::ALL`].
const fn mbti(
    energy: EnergyAxis,
    information: InformationAxis,
    decision: DecisionAxis,
    lifestyle: LifestyleAxis,
) -> MyersBriggs {
    MyersBriggs {
        energy,
        information,
        decision,
        lifestyle,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_and_name_match_the_documented_map() {
        let infp = MyersBriggs {
            energy: EnergyAxis::Introvert,
            information: InformationAxis::Intuition,
            decision: DecisionAxis::Feeling,
            lifestyle: LifestyleAxis::Perceiving,
        };
        assert_eq!(infp.code(), "INFP");
        assert_eq!(infp.name(), "The Mediator");

        let estj = MyersBriggs {
            energy: EnergyAxis::Extravert,
            information: InformationAxis::Sensing,
            decision: DecisionAxis::Thinking,
            lifestyle: LifestyleAxis::Judging,
        };
        assert_eq!(estj.code(), "ESTJ");
        assert_eq!(estj.name(), "The Executive");
        assert_eq!(estj.label(), "ESTJ — The Executive");
    }

    #[test]
    fn all_sixteen_types_are_unique() {
        let mut codes: Vec<String> = MyersBriggs::ALL.iter().map(|t| t.code()).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), 16);
    }
}
