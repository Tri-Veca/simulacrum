//! Character personality, modeled as the four Myers-Briggs axes.
//!
//! This is intentionally simple for v0.2: four axis enums plus a type code.

use rand::Rng;

/// Where a character draws their energy from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnergyAxis {
    Introvert,
    Extravert,
}

/// How a character takes in information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InformationAxis {
    Sensing,
    Intuition,
}

/// How a character makes decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionAxis {
    Thinking,
    Feeling,
}

/// How a character approaches structure and planning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifestyleAxis {
    Judging,
    Perceiving,
}

/// A character's Myers-Briggs personality type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
}
