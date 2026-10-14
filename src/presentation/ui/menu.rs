//! The home (main menu) screen.
//!
//! Light, clinical "Animus-like" title screen built from [`design`] chrome: a
//! near-white background with a soft radial vignette, the SIMULACRUM logo, and
//! four slanted buttons (New World, Worlds, Options, Quit).
//!
//! Presentation only. It reads and changes only the [`GamePhase`] it is gated
//! behind, and never touches simulation state.

use bevy::app::AppExit;
use bevy::input::gamepad::{GamepadButtonInput, GamepadButtonType};
use bevy::input::ButtonState;
use bevy::log::info;
use bevy::prelude::*;
use bevy::ui::UiImage;

use crate::presentation::ui::design::{self, ButtonSize, UiArt};
use crate::simulation::state::GamePhase;

/// Logo placement: native 780×87 art, vertically centered at 12% down.
const LOGO_WIDTH: f32 = 780.0;
const LOGO_HEIGHT: f32 = 87.0;
const LOGO_CENTER_Y: f32 = 128.0;

/// Buttons: first top edge at y = 265, vertical pitch 110.
const BUTTON_FIRST_TOP: f32 = 265.0;
const BUTTON_PITCH: f32 = 110.0;

/// The four home-screen actions, in menu order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    CreateWorld,
    Worlds,
    Options,
    Quit,
}

impl MenuAction {
    /// All actions top-to-bottom.
    pub const ALL: [MenuAction; 4] = [
        MenuAction::CreateWorld,
        MenuAction::Worlds,
        MenuAction::Options,
        MenuAction::Quit,
    ];

    /// The button's visible label.
    pub fn label(self) -> &'static str {
        match self {
            MenuAction::CreateWorld => "Create World",
            MenuAction::Worlds => "Worlds",
            MenuAction::Options => "Options",
            MenuAction::Quit => "Quit",
        }
    }
}

/// The currently selected menu row. Presentation-owned UI state.
#[derive(Resource, Debug, Default)]
pub struct MenuSelection {
    pub index: usize,
}

/// Marker for the whole home-screen hierarchy.
#[derive(Component)]
pub struct MainMenuRoot;

/// A selectable home-screen button.
#[derive(Component)]
pub struct MenuButton {
    pub index: usize,
}

/// A request to run a home-screen action.
#[derive(Event, Debug, Clone, Copy)]
pub struct MenuActionRequested(pub MenuAction);

/// Spawns the home screen when the menu phase is entered.
pub fn setup_main_menu(mut commands: Commands, art: Res<UiArt>) {
    let stage = design::spawn_chrome(&mut commands, &art, None, MainMenuRoot);
    commands.entity(stage).with_children(|stage| {
        stage.spawn(ImageBundle {
            style: Style {
                position_type: PositionType::Absolute,
                width: Val::Px(LOGO_WIDTH),
                height: Val::Px(LOGO_HEIGHT),
                left: Val::Percent(50.0),
                top: Val::Px(LOGO_CENTER_Y - LOGO_HEIGHT / 2.0),
                margin: UiRect {
                    left: Val::Px(-LOGO_WIDTH / 2.0),
                    ..default()
                },
                ..default()
            },
            image: UiImage::new(art.logo.clone()),
            background_color: BackgroundColor(Color::WHITE),
            ..default()
        });

        for (index, action) in MenuAction::ALL.iter().enumerate() {
            let top = BUTTON_FIRST_TOP + index as f32 * BUTTON_PITCH;
            design::button(
                stage,
                &art,
                action.label(),
                ButtonSize::Large,
                design::absolute_center(ButtonSize::Large, top),
                MenuButton { index },
            );
        }
    });
}

/// Despawns the home screen when the menu phase is exited.
pub fn despawn_main_menu(mut commands: Commands, roots: Query<Entity, With<MainMenuRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn_recursive();
    }
}

/// Moves the selection to a hovered button and activates a pressed one.
pub fn menu_mouse_interaction(
    mut interactions: Query<(&Interaction, &MenuButton), Changed<Interaction>>,
    mut selection: ResMut<MenuSelection>,
    mut requests: EventWriter<MenuActionRequested>,
) {
    for (interaction, button) in &mut interactions {
        match *interaction {
            Interaction::Hovered => selection.index = button.index,
            Interaction::Pressed => {
                selection.index = button.index;
                requests.send(MenuActionRequested(MenuAction::ALL[button.index]));
            }
            Interaction::None => {}
        }
    }
}

/// Keyboard and gamepad navigation: up/down changes selection, confirm activates.
pub fn menu_navigation(
    keys: Res<Input<KeyCode>>,
    mut gamepad: EventReader<GamepadButtonInput>,
    mut selection: ResMut<MenuSelection>,
    mut requests: EventWriter<MenuActionRequested>,
) {
    let count = MenuAction::ALL.len();

    if keys.just_pressed(KeyCode::Down) || keys.just_pressed(KeyCode::S) {
        selection.index = (selection.index + 1) % count;
    }
    if keys.just_pressed(KeyCode::Up) || keys.just_pressed(KeyCode::W) {
        selection.index = (selection.index + count - 1) % count;
    }
    if keys.just_pressed(KeyCode::Return)
        || keys.just_pressed(KeyCode::NumpadEnter)
        || keys.just_pressed(KeyCode::Space)
    {
        requests.send(MenuActionRequested(MenuAction::ALL[selection.index]));
    }

    for event in gamepad.read() {
        if event.state != ButtonState::Pressed {
            continue;
        }
        match event.button.button_type {
            GamepadButtonType::DPadDown => selection.index = (selection.index + 1) % count,
            GamepadButtonType::DPadUp => selection.index = (selection.index + count - 1) % count,
            GamepadButtonType::South => {
                requests.send(MenuActionRequested(MenuAction::ALL[selection.index]))
            }
            _ => {}
        }
    }
}

/// Highlights the selected button and tints a pressed one.
pub fn update_menu_visuals(
    selection: Res<MenuSelection>,
    mut buttons: Query<(&Interaction, &MenuButton, &mut Style, &mut BackgroundColor)>,
) {
    let dims = ButtonSize::Large.dims();
    for (interaction, button, mut style, mut background) in &mut buttons {
        let selected = button.index == selection.index;
        let nudge = if selected { 4.0 } else { 0.0 };
        style.margin.left = Val::Px(-dims.x / 2.0 + nudge);
        *background = design::button_background(*interaction);
    }
}

/// Runs the action a home-screen button requested.
pub fn handle_menu_requests(
    mut requests: EventReader<MenuActionRequested>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut exit: EventWriter<AppExit>,
) {
    for MenuActionRequested(action) in requests.read() {
        match action {
            MenuAction::CreateWorld => next_phase.set(GamePhase::CreateWorld),
            MenuAction::Worlds => next_phase.set(GamePhase::Worlds),
            MenuAction::Quit => {
                exit.send(AppExit);
            }
            // TODO: the Options screen does not exist yet.
            MenuAction::Options => info!("TODO: the Options screen is not implemented yet"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_has_exactly_four_actions_in_order() {
        assert_eq!(MenuAction::ALL.len(), 4);
        assert_eq!(MenuAction::ALL[0].label(), "Create World");
        assert_eq!(MenuAction::ALL[3].label(), "Quit");
    }
}
