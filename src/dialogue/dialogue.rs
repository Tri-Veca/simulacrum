//! Bounded conversation construction from sim state.
//!
//! The dialogue layer turns requests into breath-sized bubbles of voice. It
//! reads simulation and narrative state, produces voice, and emits it as text —
//! it never mutates authoritative state. Generation runs on a dedicated worker
//! thread so a slow model can never stall a frame.

use std::collections::HashMap;
use std::sync::mpsc;
use std::sync::Mutex;

use bevy::prelude::*;

use crate::characters::character::{Character, CharacterKind};
use crate::characters::traits::CharacterTraits;
use crate::dialogue::context;
use crate::dialogue::conversation::Conversations;
use crate::infrastructure::llm::provider::select_bark_provider;
use crate::infrastructure::llm::request::{
    BarkKind, BarkRequest, ConversationBeat, DepthLevel, SpeakerKind,
};
use crate::infrastructure::llm::ModelConfig;
use crate::narrative::interest::InterestMap;
use crate::narrative::storylet::Storylet;

/// Runtime dialogue configuration.
#[derive(Resource, Debug, Clone)]
pub struct DialogueSettings {
    pub subtitles_enabled: bool,
    /// Characters revealed per second (normal speech is roughly 12–16).
    pub speaking_rate_chars_per_sec: f32,
    /// Hard cap for a single breath-sized bubble.
    pub bubble_char_cap: usize,
    /// How many recent bubbles to keep in conversation memory.
    pub conversation_memory_beats: usize,
    /// Stub for a future text-to-speech voice option.
    pub voice_enabled: bool,
}

impl Default for DialogueSettings {
    fn default() -> Self {
        Self {
            subtitles_enabled: true,
            speaking_rate_chars_per_sec: 15.0,
            bubble_char_cap: 80,
            conversation_memory_beats: 6,
            voice_enabled: false,
        }
    }
}

/// Dev-only overrides to force depth/kind while tuning the harness.
#[derive(Resource, Debug, Clone, Default)]
pub struct DialogueDevOverrides {
    pub depth: Option<DepthLevel>,
    pub kind: Option<SpeakerKind>,
}

enum WorkMessage {
    Bark {
        request: BarkRequest,
        speaker_id: u32,
        speaker_name: String,
    },
    Shutdown,
}

/// A completed response from the worker thread.
pub struct BarkResult {
    pub speaker_id: u32,
    pub speaker_name: String,
    pub bubbles: Vec<String>,
    pub depth: DepthLevel,
}

/// Runs bark generation off the main thread and collects results.
#[derive(Resource)]
pub struct BarkService {
    sender: mpsc::Sender<WorkMessage>,
    results: Mutex<mpsc::Receiver<BarkResult>>,
    handle: Option<std::thread::JoinHandle<()>>,
    provider_name: &'static str,
}

impl BarkService {
    /// Spawns the worker thread, moving `provider` into it.
    pub fn new(provider: Box<dyn crate::infrastructure::llm::provider::BarkProvider>) -> Self {
        let provider_name = provider.provider_name();
        let (sender, work_receiver) = mpsc::channel();
        let (result_sender, result_receiver) = mpsc::channel();

        let handle = std::thread::Builder::new()
            .name("bark-worker".to_string())
            .spawn(move || {
                let mut provider = provider;
                while let Ok(message) = work_receiver.recv() {
                    match message {
                        WorkMessage::Bark {
                            request,
                            speaker_id,
                            speaker_name,
                        } => {
                            let response = provider.generate(&request);
                            if !response.bubbles.is_empty() {
                                let _ = result_sender.send(BarkResult {
                                    speaker_id,
                                    speaker_name,
                                    bubbles: response.bubbles,
                                    depth: request.depth,
                                });
                            }
                        }
                        WorkMessage::Shutdown => {
                            provider.shutdown();
                            break;
                        }
                    }
                }
            })
            .expect("failed to start bark worker thread");

        Self {
            sender,
            results: Mutex::new(result_receiver),
            handle: Some(handle),
            provider_name,
        }
    }

    /// Queues one response for the worker thread.
    pub fn submit(&self, speaker_id: u32, speaker_name: String, request: BarkRequest) {
        let _ = self.sender.send(WorkMessage::Bark {
            request,
            speaker_id,
            speaker_name,
        });
    }

    /// Collects every completed response without blocking.
    pub fn drain(&self) -> Vec<BarkResult> {
        let receiver = self.results.lock().unwrap();
        let mut out = Vec::new();
        while let Ok(result) = receiver.try_recv() {
            out.push(result);
        }
        out
    }

    /// Name of the active bark provider (for dev HUD).
    pub fn provider_name(&self) -> &'static str {
        self.provider_name
    }
}

impl Drop for BarkService {
    fn drop(&mut self) {
        let _ = self.sender.send(WorkMessage::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Creates the bark service for the given model config.
pub fn create_bark_service(config: &ModelConfig) -> BarkService {
    BarkService::new(select_bark_provider(config))
}

/// A request for one character to speak (sent by input/presentation).
#[derive(Event, Debug, Clone)]
pub struct BarkRequested {
    pub character_id: u32,
    pub kind: BarkKind,
}

/// A message typed by the player, addressed to a character.
#[derive(Event, Debug, Clone)]
pub struct PlayerMessage {
    pub character_id: u32,
    pub text: String,
}

/// A resolved response, ready for presentation to display.
#[derive(Event, Debug, Clone)]
pub struct BarkEmitted {
    pub speaker_id: u32,
    pub speaker_name: String,
    pub bubbles: Vec<String>,
}

/// Dispatches incoming bark requests to the worker thread.
pub fn emit_barks_on_request(
    mut requests: EventReader<BarkRequested>,
    settings: Res<DialogueSettings>,
    service: Res<BarkService>,
    interests: Res<InterestMap>,
    overrides: Res<DialogueDevOverrides>,
    traits: Res<CharacterTraits>,
    mut conversations: ResMut<Conversations>,
    characters: Query<(&Character, Option<&Storylet>)>,
    mut seed: Local<u64>,
) {
    for request in requests.read() {
        let Some((character, storylet)) = characters
            .iter()
            .find(|(character, _)| character.id == request.character_id)
        else {
            continue;
        };

        *seed = seed.wrapping_add(1);

        let base_depth = overrides
            .depth
            .unwrap_or_else(|| context::depth_for(interests.tier(character.id)));
        let kind_of_character = overrides
            .kind
            .unwrap_or_else(|| context::speaker_kind_for(character.kind));

        let conversation =
            conversations.get_or_init(character.id, base_depth, character.name.clone());
        if conversation.is_at_cap() {
            conversation.reset();
        }
        let depth = if conversation.has_reached_arc() {
            DepthLevel::Arc
        } else {
            base_depth
        };
        let turn_index = conversation.turn_index();
        let turn_cap = conversation.depth.max_lines() as u16;
        let memory_limit = settings.conversation_memory_beats.min(depth.max_lines());
        let memory = conversation.memory_beats(memory_limit);

        let bark_request = context::build_bark_request(
            character,
            storylet,
            spawned_link_names(&characters, storylet),
            request.kind,
            depth,
            kind_of_character,
            context::tone_register(&traits, character),
            None,
            memory,
            turn_index,
            turn_cap,
            *seed,
        );

        service.submit(character.id, character.name.clone(), bark_request);
    }
}

/// Resolves player messages into character replies.
pub fn emit_player_barks(
    mut messages: EventReader<PlayerMessage>,
    settings: Res<DialogueSettings>,
    service: Res<BarkService>,
    interests: Res<InterestMap>,
    overrides: Res<DialogueDevOverrides>,
    traits: Res<CharacterTraits>,
    mut conversations: ResMut<Conversations>,
    characters: Query<(&Character, Option<&Storylet>)>,
    mut seed: Local<u64>,
) {
    for message in messages.read() {
        let Some((character, storylet)) = characters
            .iter()
            .find(|(character, _)| character.id == message.character_id)
        else {
            continue;
        };

        let player_line = format!("player -> {}: {:?}", character.name, message.text);
        info!("{player_line}");
        crate::infrastructure::logging::log_to_session(&player_line);

        *seed = seed.wrapping_add(1);

        let base_depth = overrides
            .depth
            .unwrap_or_else(|| context::depth_for(interests.tier(character.id)));
        let kind_of_character = overrides
            .kind
            .unwrap_or_else(|| context::speaker_kind_for(character.kind));

        let conversation =
            conversations.get_or_init(character.id, base_depth, character.name.clone());
        if conversation.is_at_cap() {
            conversation.reset();
        }
        conversation.push_player(message.text.clone());

        let turn_index = conversation.turn_index();
        let depth = if conversation.has_reached_arc() {
            DepthLevel::Arc
        } else {
            context::player_depth(base_depth, turn_index)
        };
        let turn_cap = depth.max_lines() as u16;
        let memory_limit = settings.conversation_memory_beats.min(depth.max_lines());
        let memory = conversation.memory_beats(memory_limit);

        let bark_request = context::build_bark_request(
            character,
            storylet,
            spawned_link_names(&characters, storylet),
            BarkKind::PlayerMessage,
            depth,
            kind_of_character,
            context::tone_register(&traits, character),
            Some(message.text.clone()),
            memory,
            turn_index,
            turn_cap,
            *seed,
        );

        service.submit(character.id, character.name.clone(), bark_request);
    }
}

/// STUB: future feature — generate up to four contextually valid player reply
/// options from the character, their story, and the conversation so far. The
/// player creator and this generator are not implemented yet, so this returns
/// an empty list.
pub fn suggest_player_replies(
    _character: &Character,
    _storylet: Option<&Storylet>,
    _conversation: &[ConversationBeat],
) -> Vec<String> {
    Vec::new()
}

/// Drains completed responses into conversation memory and emitted events.
pub fn collect_emitted_barks(
    service: Res<BarkService>,
    mut conversations: ResMut<Conversations>,
    mut emitted: EventWriter<BarkEmitted>,
) {
    for result in service.drain() {
        let line = format!(
            "bark [{}] {}: {:?}",
            result.depth.label(),
            result.speaker_name,
            result.bubbles
        );
        info!("{line}");
        crate::infrastructure::logging::log_to_session(&line);

        if let Some(conversation) = conversations.get_mut(result.speaker_id) {
            if result.depth == DepthLevel::Arc {
                conversation.mark_arc();
            }
            conversation.push_response(&result.bubbles);
        }

        emitted.send(BarkEmitted {
            speaker_id: result.speaker_id,
            speaker_name: result.speaker_name,
            bubbles: result.bubbles,
        });
    }
}

/// How characters refer to the player until the player creator exists.
const PLAYER_REFERENCE: &str = "[Player Character]";

/// Names of a storylet's links, resolved against the live population.
///
/// Links are drawn from spawned character ids only (see `storylet.rs`), so
/// characters can only ever name people who are actually in the world. The
/// player, whose name is still a generated placeholder, is always addressed as
/// [`PLAYER_REFERENCE`] — to be replaced by the player creator's chosen name.
fn spawned_link_names(
    characters: &Query<(&Character, Option<&Storylet>)>,
    storylet: Option<&Storylet>,
) -> Vec<String> {
    let Some(storylet) = storylet else {
        return Vec::new();
    };
    if storylet.links.is_empty() {
        return Vec::new();
    }
    let names: HashMap<u32, &str> = characters
        .iter()
        .map(|(character, _)| {
            let name = if character.kind == CharacterKind::Player {
                PLAYER_REFERENCE
            } else {
                character.name.as_str()
            };
            (character.id, name)
        })
        .collect();
    storylet
        .links
        .iter()
        .filter_map(|id| names.get(id).copied().map(str::to_owned))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::generation::{generate_player, test_rules};
    use crate::characters::traits::test_traits;
    use crate::infrastructure::llm::provider::MockProvider;
    use crate::infrastructure::llm::request::BarkFacts;
    use crate::narrative::storylet::Storylet;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::time::Duration;

    #[derive(Resource, Default)]
    struct EmittedCount(usize);

    fn count_emitted(mut events: EventReader<BarkEmitted>, mut count: ResMut<EmittedCount>) {
        for event in events.read() {
            count.0 += event.bubbles.len();
        }
    }

    fn raw_request() -> BarkRequest {
        BarkRequest {
            speaker_id: 1,
            speaker_name: "Test".to_string(),
            kind: BarkKind::Greeting,
            depth: DepthLevel::Teaser,
            kind_of_character: SpeakerKind::Nuanced,
            tone_register: "warm".to_string(),
            player_message: None,
            facts: BarkFacts::default(),
            bubbles_cap: 2,
            max_chars: 140,
            turn_index: 0,
            turn_cap: 2,
            conversation: Vec::new(),
            seed: 1,
        }
    }

    fn wait_for_drain(service: &BarkService) -> Vec<BarkResult> {
        for _ in 0..200 {
            let results = service.drain();
            if !results.is_empty() {
                return results;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Vec::new()
    }

    #[test]
    fn worker_generates_bubbles() {
        let service = BarkService::new(Box::new(MockProvider));
        service.submit(1, "Test".to_string(), raw_request());
        let results = wait_for_drain(&service);
        assert_eq!(results.len(), 1);
        assert!(!results[0].bubbles.is_empty());
        assert_eq!(service.provider_name(), "Mock");
    }

    #[test]
    fn a_request_produces_emitted_bubbles() {
        let mut app = App::new();
        app.init_resource::<DialogueSettings>()
            .init_resource::<DialogueDevOverrides>()
            .init_resource::<Conversations>()
            .init_resource::<EmittedCount>()
            .insert_resource(test_traits())
            .insert_resource(BarkService::new(Box::new(
                crate::infrastructure::llm::provider::MockProvider,
            )))
            .add_event::<BarkRequested>()
            .add_event::<BarkEmitted>()
            .add_systems(
                Update,
                (emit_barks_on_request, collect_emitted_barks, count_emitted).chain(),
            );

        let mut rng = StdRng::seed_from_u64(1);
        let character = generate_player(0, &mut rng, &test_rules(), &test_traits());
        app.world
            .insert_resource(crate::narrative::interest::InterestMap::default());
        app.world.spawn((
            character,
            Storylet {
                want: "a quiet life".to_string(),
                obstacle: "a secret debt".to_string(),
                secret: "a hidden rival".to_string(),
                links: Vec::new(),
            },
        ));

        app.world.send_event(BarkRequested {
            character_id: 0,
            kind: BarkKind::Greeting,
        });
        for _ in 0..5 {
            app.update();
            std::thread::sleep(Duration::from_millis(5));
        }

        let count = app.world.resource::<EmittedCount>();
        assert_eq!(count.0, 2); // MockProvider returns two bubbles
    }

    #[test]
    fn a_player_message_produces_a_reply() {
        let mut app = App::new();
        app.init_resource::<DialogueSettings>()
            .init_resource::<DialogueDevOverrides>()
            .init_resource::<Conversations>()
            .init_resource::<EmittedCount>()
            .insert_resource(test_traits())
            .insert_resource(BarkService::new(Box::new(MockProvider)))
            .add_event::<PlayerMessage>()
            .add_event::<BarkEmitted>()
            .add_systems(
                Update,
                (emit_player_barks, collect_emitted_barks, count_emitted).chain(),
            );

        let mut rng = StdRng::seed_from_u64(1);
        let character = generate_player(0, &mut rng, &test_rules(), &test_traits());
        app.world
            .insert_resource(crate::narrative::interest::InterestMap::default());
        app.world.spawn((
            character,
            Storylet {
                want: "a quiet life".to_string(),
                obstacle: "a secret debt".to_string(),
                secret: "a hidden rival".to_string(),
                links: Vec::new(),
            },
        ));

        app.world.send_event(PlayerMessage {
            character_id: 0,
            text: "hello there".to_string(),
        });
        for _ in 0..5 {
            app.update();
            std::thread::sleep(Duration::from_millis(5));
        }

        let count = app.world.resource::<EmittedCount>();
        assert!(count.0 >= 1);

        let conversations = app.world.resource::<Conversations>();
        let conversation = conversations.get(0).expect("conversation should exist");
        let beats = conversation.memory_beats(6);
        assert!(beats.iter().any(|beat| beat.speaker == "Player"));
    }
}
