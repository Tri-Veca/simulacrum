//! User interface: the menu screens, the character creator, the HUD, dialogue,
//! and character panels.

pub mod character;
pub mod create_world;
pub mod creator;
pub mod design;
pub mod dialogue;
pub mod game_hud;
pub mod hud;
pub mod menu;
pub mod worlds;

use bevy::prelude::*;

use crate::presentation::preview;
use crate::simulation::state::GamePhase;

/// Registers UI systems and every menu screen.
pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<dialogue::DevDialogueSettings>()
            .init_resource::<dialogue::BarkDisplay>()
            .init_resource::<dialogue::PlayerInput>()
            .init_resource::<menu::MenuSelection>()
            .init_resource::<worlds::WorldList>()
            .init_resource::<creator::CreationDraft>()
            .add_event::<menu::MenuActionRequested>()
            .add_plugins(game_hud::GameHudPlugin)
            .add_systems(
                Startup,
                (
                    design::load_ui_art,
                    hud::setup_debug_overlay,
                    character::setup_character_panel,
                    character::setup_selection_ring,
                    dialogue::setup_dialogue_bar,
                    dialogue::setup_chat_ui,
                ),
            )
            // --- Menu screens: spawn on enter, despawn on exit ---
            .add_systems(OnEnter(GamePhase::MainMenu), menu::setup_main_menu)
            .add_systems(OnExit(GamePhase::MainMenu), menu::despawn_main_menu)
            .add_systems(
                OnExit(GamePhase::Playing),
                character::despawn_nameplates,
            )
            .add_systems(
                OnEnter(GamePhase::Worlds),
                (worlds::refresh_world_list, worlds::setup_worlds).chain(),
            )
            .add_systems(OnExit(GamePhase::Worlds), worlds::despawn_worlds)
            .add_systems(OnEnter(GamePhase::CreateWorld), create_world::setup_create_world)
            .add_systems(OnExit(GamePhase::CreateWorld), create_world::despawn_create_world)
            .add_systems(OnEnter(GamePhase::ModeSelect), create_world::setup_mode_select)
            .add_systems(OnExit(GamePhase::ModeSelect), create_world::despawn_mode_select)
            .add_systems(
                OnEnter(GamePhase::CharacterCreation),
                (preview::setup_preview, creator::setup_creator).chain(),
            )
            .add_systems(
                OnExit(GamePhase::CharacterCreation),
                (creator::despawn_creator, preview::despawn_preview).chain(),
            )
            .add_systems(
                Update,
                (
                    // Global: keeps every screen scaled to the window.
                    design::update_ui_scale,
                    (
                        menu::menu_mouse_interaction,
                        menu::menu_navigation,
                        menu::update_menu_visuals,
                        menu::handle_menu_requests,
                    )
                        .chain()
                        .run_if(in_state(GamePhase::MainMenu)),
                    worlds::worlds_interaction.run_if(in_state(GamePhase::Worlds)),
                    create_world::region_interaction.run_if(in_state(GamePhase::CreateWorld)),
                    create_world::mode_interaction.run_if(in_state(GamePhase::ModeSelect)),
                    (
                        preview::attach_preview_model,
                        preview::attach_preview_animation,
                        preview::tag_preview_render_layers,
                        preview::update_preview_viewport,
                        preview::frame_preview_camera,
                        creator::creator_interaction,
                        creator::creator_name_input,
                        creator::render_creator,
                        preview::sync_preview_model,
                    )
                        .chain()
                        .run_if(in_state(GamePhase::CharacterCreation)),
                    hud::update_debug_overlay,
                    (
                        character::spawn_nameplates,
                        character::update_hovered_character,
                        character::select_character_on_click,
                        character::update_nameplates,
                        character::update_selection_ring,
                        character::render_character_panel,
                    )
                        .chain()
                        .run_if(in_state(GamePhase::Playing)),
                    (
                        dialogue::enqueue_barks,
                        dialogue::advance_bark,
                        dialogue::render_dialogue_bar,
                    )
                        .chain(),
                    (
                        dialogue::talk_button_interaction,
                        dialogue::talk_key,
                        dialogue::send_button_interaction,
                        dialogue::chat_keyboard_input,
                        dialogue::dispatch_player_input,
                        dialogue::render_chat_input,
                        dialogue::position_talk_prompt,
                        dialogue::dismiss_bark_on_click,
                    )
                        .chain(),
                ),
            );
    }
}
