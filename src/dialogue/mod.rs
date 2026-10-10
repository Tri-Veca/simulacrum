//! Converts authoritative simulation state into bounded conversational
//! interactions.

pub mod context;
pub mod conversation;
pub mod dialogue;
pub mod location;

use bevy::prelude::*;

use crate::dialogue::conversation::Conversations;
use crate::dialogue::dialogue::{create_bark_service, DialogueDevOverrides, DialogueSettings};
use crate::dialogue::location::PendingLocationProposals;
use crate::infrastructure::llm::ModelConfig;

/// Registers the dialogue layer: bark requests in, emitted voice out.
pub struct DialoguePlugin;

impl Plugin for DialoguePlugin {
    fn build(&self, app: &mut App) {
        crate::infrastructure::logging::start_session();
        let config = ModelConfig::from_env();
        let service = create_bark_service(&config);
        info!("voice provider: {}", service.provider_name());
        let log_path = crate::infrastructure::logging::session_log_path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(unavailable)".to_string());
        crate::infrastructure::logging::log_to_session(&format!(
            "--- session start ---\nlog file: {log_path}\nvoice provider: {}",
            service.provider_name()
        ));

        app.init_resource::<DialogueSettings>()
            .init_resource::<Conversations>()
            .init_resource::<DialogueDevOverrides>()
            .init_resource::<PendingLocationProposals>()
            .insert_resource(config)
            .insert_resource(service)
            .add_event::<dialogue::BarkRequested>()
            .add_event::<dialogue::PlayerMessage>()
            .add_event::<dialogue::BarkEmitted>()
            .add_systems(PostStartup, location::log_spawn_placements)
            .add_systems(
                Update,
                (
                    dialogue::emit_barks_on_request,
                    dialogue::emit_player_barks,
                    dialogue::collect_emitted_barks,
                    dialogue::signal_unspawned_mentions,
                    location::log_location_arrivals,
                    location::capture_location_proposals,
                    location::resolve_location_paths,
                )
                    .chain(),
            );
    }
}
