//! User interface: HUD, dialogue subtitles, and character screens.

pub mod character;
pub mod dialogue;
pub mod hud;

use bevy::prelude::*;

/// Registers UI systems: HUD, character nameplates/selection, and bark subtitles.
pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<dialogue::DevDialogueSettings>()
            .init_resource::<dialogue::BarkDisplay>()
            .init_resource::<dialogue::PlayerInput>()
            .add_systems(
                Startup,
                (
                    hud::setup_debug_overlay,
                    character::setup_character_panel,
                    dialogue::setup_dialogue_bar,
                    dialogue::setup_chat_ui,
                ),
            )
            .add_systems(PostStartup, character::spawn_nameplates)
            .add_systems(
                Update,
                (
                    hud::update_debug_overlay,
                    (
                        character::select_character_on_click,
                        character::update_nameplates,
                        character::render_character_panel,
                    )
                        .chain(),
                    (
                        dialogue::enqueue_barks,
                        dialogue::advance_bark,
                        dialogue::render_dialogue_bar,
                    )
                        .chain(),
                    (
                        dialogue::talk_button_interaction,
                        dialogue::send_button_interaction,
                        dialogue::chat_keyboard_input,
                        dialogue::dispatch_player_input,
                        dialogue::render_chat_input,
                        dialogue::dismiss_bark_on_click,
                    )
                        .chain(),
                ),
            );
    }
}
