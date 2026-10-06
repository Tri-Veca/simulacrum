//! Dialogue context assembly: tier-scaled bark requests from state.
//!
//! Context grows with narrative depth. Seed barks get a name and a mood; deeper
//! request add the character's story seed and hold room for more bubbles.

use crate::characters::character::{Character, CharacterKind, Mood};
use crate::infrastructure::llm::request::{
    BarkFacts, BarkKind, BarkRequest, ConversationBeat, DepthLevel, SpeakerKind,
};
use crate::narrative::interest::InterestTier;
use crate::narrative::storylet::Storylet;

/// Maps a narrative interest tier to a harness depth level.
pub fn depth_for(tier: InterestTier) -> DepthLevel {
    match tier {
        InterestTier::Seed => DepthLevel::Seed,
        InterestTier::Teaser => DepthLevel::Teaser,
        InterestTier::Thread => DepthLevel::Thread,
        InterestTier::FullArc => DepthLevel::Arc,
    }
}

/// Maps a character kind to the harness speaker kind.
pub fn speaker_kind_for(kind: CharacterKind) -> SpeakerKind {
    match kind {
        CharacterKind::Player => SpeakerKind::Player,
        CharacterKind::Caricature => SpeakerKind::Caricature,
        CharacterKind::Nuanced => SpeakerKind::Nuanced,
    }
}

fn depth_index(depth: DepthLevel) -> u16 {
    match depth {
        DepthLevel::Seed => 0,
        DepthLevel::Teaser => 1,
        DepthLevel::Thread => 2,
        DepthLevel::Arc => 3,
    }
}

fn depth_from_index(index: u16) -> DepthLevel {
    match index {
        0 => DepthLevel::Seed,
        1 => DepthLevel::Teaser,
        2 => DepthLevel::Thread,
        _ => DepthLevel::Arc,
    }
}

/// Player-driven conversations start at least at Teaser and deepen with turns.
pub fn player_depth(base: DepthLevel, turn: u16) -> DepthLevel {
    let base = base.max(DepthLevel::Teaser);
    let bump = match turn {
        0 | 1 => 0,
        2 | 3 => 1,
        _ => 2,
    };
    depth_from_index((depth_index(base) + bump).min(depth_index(DepthLevel::Arc)))
}

/// Voice/tone descriptors derived from mood, weighted by life tier.
pub fn tone_register(character: &Character) -> String {
    let mood = match character.mood {
        Mood::Playful => "light, dry and playful",
        Mood::Brooding => "reticent, precise, watchful",
        Mood::Sad => "quiet, sometimes trailing off",
        Mood::Serious => "flat, functional, direct",
        Mood::Content => "warm, present, easy",
        Mood::Joyful => "warm and bright",
        Mood::Aggressive => "short, clipped, direct",
    };

    // C-/F-tier lives carry weight; S/A lives feel settled.
    let weight = match character.life_tier().grade {
        crate::characters::character::LifeGrade::S | crate::characters::character::LifeGrade::A => {
            "settled."
        }
        crate::characters::character::LifeGrade::C
        | crate::characters::character::LifeGrade::D
        | crate::characters::character::LifeGrade::E
        | crate::characters::character::LifeGrade::F => "carrying real weight right now.",
        crate::characters::character::LifeGrade::B => "mostly fine, some pressure.",
    };

    format!("{mood}; {weight}")
}

/// Builds a bounded, tier-scaled bark request.
#[allow(clippy::too_many_arguments)]
pub fn build_bark_request(
    character: &Character,
    storylet: Option<&Storylet>,
    kind: BarkKind,
    depth: DepthLevel,
    kind_of_character: SpeakerKind,
    tone_register: String,
    player_message: Option<String>,
    conversation: Vec<ConversationBeat>,
    turn_index: u16,
    turn_cap: u16,
    seed: u64,
) -> BarkRequest {
    BarkRequest {
        speaker_id: character.id,
        speaker_name: character.name.clone(),
        kind,
        depth,
        kind_of_character,
        tone_register,
        player_message,
        facts: BarkFacts {
            mood: format!("{:?}", character.mood),
            goal: format!("{:?}", character.goal),
            want: storylet.map(|storylet| storylet.want.clone()),
            obstacle: storylet.map(|storylet| storylet.obstacle.clone()),
            secret: storylet.map(|storylet| storylet.secret.clone()),
            links: storylet
                .map(|storylet| {
                    storylet
                        .latent_links
                        .iter()
                        .map(|(_, name)| name.clone())
                        .collect()
                })
                .unwrap_or_default(),
        },
        bubbles_cap: depth.max_lines(),
        max_chars: depth.total_budget(),
        turn_index,
        turn_cap,
        conversation,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::generation::{generate_player, test_rules};
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn character() -> Character {
        let mut rng = StdRng::seed_from_u64(2);
        generate_player(0, &mut rng, &test_rules())
    }

    #[test]
    fn depth_budgets_scale_with_tier() {
        assert_eq!(depth_for(InterestTier::Seed).total_budget(), 80);
        assert_eq!(depth_for(InterestTier::FullArc).total_budget(), 320);
        assert_eq!(depth_for(InterestTier::Thread).max_lines(), 3);
    }

    #[test]
    fn request_carries_depth_and_kind() {
        let character = character();
        let request = build_bark_request(
            &character,
            None,
            BarkKind::Greeting,
            DepthLevel::Teaser,
            speaker_kind_for(character.kind),
            tone_register(&character),
            None,
            Vec::new(),
            0,
            2,
            1,
        );
        assert_eq!(request.depth, DepthLevel::Teaser);
        assert_eq!(request.bubbles_cap, 2);
        assert!(!request.tone_register.is_empty());
    }
}
