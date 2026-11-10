//! Bark subtitle UI: queue, bubble-by-bubble reveal, and dev placement.
//!
//! Presentation only: reads emitted barks and settings, never sim state.
//! Responses arrive as breath-sized bubbles and reveal one bubble at a time
//! with natural pauses between them, so speech reads like real conversation.

use bevy::input::keyboard::KeyboardInput;
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::ui::UiScale;
use std::collections::VecDeque;

use crate::characters::character::Character;
use crate::dialogue::dialogue::{BarkEmitted, DialogueSettings, PlayerMessage};
use crate::presentation::world::spawning::Bean;
use crate::presentation::SelectedCharacter;

/// Seconds of pause after sentence punctuation.
const SENTENCE_PAUSE: f32 = 0.4;
/// Seconds of pause after a comma/semicolon/colon.
const CLAUSE_PAUSE: f32 = 0.25;
/// Seconds of pause after a thought shift (`…`, `—`).
const SHIFT_PAUSE: f32 = 0.7;
/// Seconds of quiet between bubbles.
const BETWEEN_BUBBLES: f32 = 0.6;
/// Seconds to hold the final bubble before auto-clearing (or until a click).
const HOLD_SECONDS: f32 = 10.0;

/// Maximum barks waiting behind the active one.
const MAX_QUEUE: usize = 4;

/// World-space height of a bean capsule (mirrors `spawning::BEAN_HEIGHT`).
const BEAN_HEIGHT: f32 = 1.6;
/// How far above a bean's centre the speech bubble is anchored (world units),
/// matching the nameplate's head anchor.
const SPEECH_ANCHOR_Y: f32 = BEAN_HEIGHT / 2.0 + 0.15;

/// Where bark subtitles are drawn. Switchable in dev builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarkPlacement {
    BottomBar,
    SpeechBubble,
    LeftPanel,
}

impl BarkPlacement {
    pub fn label(self) -> &'static str {
        match self {
            BarkPlacement::BottomBar => "BottomBar",
            BarkPlacement::SpeechBubble => "SpeechBubble",
            BarkPlacement::LeftPanel => "LeftPanel",
        }
    }

    /// The next placement in the dev cycle.
    pub fn next(self) -> Self {
        match self {
            BarkPlacement::BottomBar => BarkPlacement::SpeechBubble,
            BarkPlacement::SpeechBubble => BarkPlacement::LeftPanel,
            BarkPlacement::LeftPanel => BarkPlacement::BottomBar,
        }
    }
}

/// Presentation-owned dev settings for placement.
#[derive(Resource, Debug, Clone)]
pub struct DevDialogueSettings {
    pub placement: BarkPlacement,
}

impl Default for DevDialogueSettings {
    fn default() -> Self {
        Self {
            placement: BarkPlacement::BottomBar,
        }
    }
}

/// Marker for the bark subtitle text node.
#[derive(Component)]
pub struct DialogueBarText;

/// A response mid-reveal.
#[derive(Debug)]
pub struct ActiveBark {
    pub speaker_id: u32,
    pub speaker_name: String,
    bubbles: Vec<String>,
    bubble_index: usize,
    chars: Vec<char>,
    revealed: usize,
    char_timer: f32,
    pause_timer: f32,
    hold_timer: f32,
    complete: bool,
}

impl ActiveBark {
    fn new(emitted: BarkEmitted) -> Self {
        let bubbles: Vec<String> = emitted
            .bubbles
            .into_iter()
            .filter(|b| !b.is_empty())
            .collect();
        let mut bark = Self {
            speaker_id: emitted.speaker_id,
            speaker_name: emitted.speaker_name,
            bubbles,
            bubble_index: 0,
            chars: Vec::new(),
            revealed: 0,
            char_timer: 0.0,
            pause_timer: 0.0,
            hold_timer: 0.0,
            complete: false,
        };
        bark.load_current();
        bark
    }

    fn load_current(&mut self) {
        if self.bubble_index < self.bubbles.len() {
            self.chars = self.bubbles[self.bubble_index].chars().collect();
        } else {
            self.chars.clear();
        }
        self.revealed = 0;
    }

    fn revealed_text(&self) -> String {
        self.chars[..self.revealed].iter().collect()
    }
}

/// Presentation-owned bark queue and current bark.
#[derive(Resource, Default)]
pub struct BarkDisplay {
    pub active: Option<ActiveBark>,
    queue: VecDeque<BarkEmitted>,
}

/// Creates the bark subtitle node (hidden until something is spoken).
pub fn setup_dialogue_bar(mut commands: Commands) {
    let mut bundle = TextBundle::from_section(
        "",
        TextStyle {
            font_size: 18.0,
            color: Color::WHITE,
            ..default()
        },
    )
    .with_text_alignment(TextAlignment::Center);

    bundle.style = Style {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        right: Val::Px(0.0),
        bottom: Val::Px(56.0),
        padding: UiRect::all(Val::Px(8.0)),
        display: Display::None,
        ..default()
    };
    bundle.background_color = BackgroundColor(Color::rgba(0.0, 0.0, 0.0, 0.65));

    commands.spawn((bundle, DialogueBarText));
}

/// Queues emitted barks for display.
pub fn enqueue_barks(
    mut events: EventReader<BarkEmitted>,
    settings: Res<DialogueSettings>,
    mut display: ResMut<BarkDisplay>,
) {
    if !settings.subtitles_enabled {
        events.clear();
        return;
    }

    for event in events.read() {
        if display.queue.len() >= MAX_QUEUE {
            display.queue.pop_front();
        }
        display.queue.push_back(event.clone());
    }
}

/// Starts the next bark and advances the active one's reveal.
pub fn advance_bark(
    time: Res<Time>,
    settings: Res<DialogueSettings>,
    mut display: ResMut<BarkDisplay>,
) {
    let dt = time.delta_seconds();

    if display.active.is_none() {
        match display.queue.pop_front() {
            Some(next) => display.active = Some(ActiveBark::new(next)),
            None => return,
        }
    }

    let active = display.active.as_mut().unwrap();
    advance_reveal(active, dt, settings.speaking_rate_chars_per_sec);

    if active.complete {
        active.hold_timer += dt;
        if active.hold_timer >= HOLD_SECONDS {
            display.active = None;
        }
    }
}

/// Pure reveal step: pauses, then reveals the current bubble char by char,
/// advancing to the next bubble with a beat of quiet between them.
pub fn advance_reveal(active: &mut ActiveBark, dt: f32, rate: f32) {
    if active.complete {
        return;
    }

    if let Some(next) = pause_step(active, dt) {
        if next {
            return;
        }
    }

    let per_char = 1.0 / rate.max(1.0);
    active.char_timer += dt;

    while active.revealed < active.chars.len() && active.char_timer >= per_char {
        active.char_timer -= per_char;
        let ch = active.chars[active.revealed];
        active.revealed += 1;
        if let Some(pause) = pause_for_char(ch) {
            active.pause_timer = pause;
            active.char_timer = 0.0;
            break;
        }
    }

    if active.revealed >= active.chars.len() && !active.complete {
        if active.bubble_index + 1 < active.bubbles.len() {
            active.bubble_index += 1;
            active.load_current();
            active.pause_timer = BETWEEN_BUBBLES;
        } else {
            active.complete = true;
        }
    }
}

/// Consumes an active pause. Returns `Some(true)` if still paused.
fn pause_step(active: &mut ActiveBark, dt: f32) -> Option<bool> {
    if active.pause_timer <= 0.0 {
        return None;
    }
    active.pause_timer -= dt;
    if active.pause_timer > 0.0 {
        Some(true)
    } else {
        Some(false)
    }
}

fn pause_for_char(ch: char) -> Option<f32> {
    match ch {
        '.' | '!' | '?' | ';' | ':' => Some(SENTENCE_PAUSE),
        ',' => Some(CLAUSE_PAUSE),
        '…' | '—' => Some(SHIFT_PAUSE),
        _ => None,
    }
}

/// Draws the active bark using the current placement.
pub fn render_dialogue_bar(
    cameras: Query<(&Camera, &GlobalTransform)>,
    beans: Query<(&Character, &GlobalTransform), With<Bean>>,
    dev: Res<DevDialogueSettings>,
    display: Res<BarkDisplay>,
    ui_scale: Res<UiScale>,
    mut bar: Query<(&Node, &mut Style, &mut Text, &mut BackgroundColor), With<DialogueBarText>>,
) {
    let Ok((node, mut style, mut text, mut background)) = bar.get_single_mut() else {
        return;
    };

    let Some(active) = display.active.as_ref() else {
        style.display = Display::None;
        return;
    };

    style.display = Display::Flex;
    text.sections[0].value = format!("{}: {}", active.speaker_name, active.revealed_text());

    match dev.placement {
        BarkPlacement::BottomBar => {
            style.position_type = PositionType::Absolute;
            style.left = Val::Px(0.0);
            style.right = Val::Px(0.0);
            style.top = Val::Auto;
            style.bottom = Val::Px(56.0);
            style.width = Val::Percent(100.0);
            style.max_width = Val::Auto;
            text.alignment = TextAlignment::Center;
            *background = BackgroundColor(Color::rgba(0.0, 0.0, 0.0, 0.65));
        }
        BarkPlacement::LeftPanel => {
            style.position_type = PositionType::Absolute;
            style.left = Val::Px(10.0);
            style.right = Val::Auto;
            style.top = Val::Px(430.0);
            style.bottom = Val::Auto;
            style.width = Val::Px(360.0);
            style.max_width = Val::Px(360.0);
            text.alignment = TextAlignment::Left;
            *background = BackgroundColor(Color::rgba(0.0, 0.0, 0.0, 0.55));
        }
        BarkPlacement::SpeechBubble => {
            // Anchor above the speaker's head (not its centre) and keep the
            // bubble world-locked like the nameplates: `world_to_viewport`
            // returns logical window pixels while UI `Val::Px` is
            // `UiScale`-scaled, so divide and centre.
            let scale = (ui_scale.0 as f32).max(1e-6);
            let mut screen = None;
            if let Ok((camera, camera_transform)) = cameras.get_single() {
                if let Some((_, transform)) = beans
                    .iter()
                    .find(|(character, _)| character.id == active.speaker_id)
                {
                    let head =
                        transform.translation() + Vec3::new(0.0, SPEECH_ANCHOR_Y, 0.0);
                    screen = camera.world_to_viewport(camera_transform, head);
                }
            }

            match screen {
                Some(point) => {
                    style.position_type = PositionType::Absolute;
                    style.left = Val::Px(point.x / scale - node.size().x * 0.5);
                    style.top = Val::Px((point.y / scale - node.size().y - 30.0).max(0.0));
                    style.right = Val::Auto;
                    style.bottom = Val::Auto;
                    style.width = Val::Auto;
                    style.max_width = Val::Px(320.0);
                    style.display = Display::Flex;
                    text.alignment = TextAlignment::Left;
                }
                None => {
                    style.display = Display::None;
                }
            }
            *background = BackgroundColor(Color::rgba(0.0, 0.0, 0.0, 0.7));
        }
    }
}

/// Player text-input state for talking to a selected character.
#[derive(Resource, Default)]
pub struct PlayerInput {
    pub active: bool,
    pub target: Option<u32>,
    pub text: String,
    pub send_pending: bool,
    /// True on the frame the chat opens, so the keypress that opened it (`E`)
    /// is not typed into the box.
    pub just_opened: bool,
}

/// Marker for the contextual "Talk" prompt shown next to the selected NPC.
#[derive(Component)]
pub struct TalkPrompt;

/// Marker for the "Send" button.
#[derive(Component)]
pub struct SendButton;

/// Marker for the chat input text.
#[derive(Component)]
pub struct ChatInputText;

/// Marker for chat UI nodes that hide when input is inactive.
#[derive(Component)]
pub struct ChatUiPart;

/// Creates the contextual talk prompt and the chat input row.
pub fn setup_chat_ui(mut commands: Commands, asset_server: Res<AssetServer>) {
    // The talk prompt is world-anchored next to the selected NPC and hidden
    // until a character is clicked.
    commands
        .spawn((
            ButtonBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(112.0),
                    height: Val::Px(38.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    border: UiRect::all(Val::Px(1.0)),
                    display: Display::None,
                    ..default()
                },
                background_color: BackgroundColor(Color::rgba(0.10, 0.12, 0.16, 0.85)),
                border_color: BorderColor(Color::rgba(1.0, 1.0, 1.0, 0.55)),
                z_index: ZIndex::Global(40),
                ..default()
            },
            TalkPrompt,
        ))
        .with_children(|parent| {
            parent.spawn(ImageBundle {
                image: UiImage::new(asset_server.load(
                    "icons/kenney/keyboard_e.png",
                )),
                style: Style {
                    width: Val::Px(26.0),
                    height: Val::Px(26.0),
                    ..default()
                },
                background_color: BackgroundColor(Color::WHITE),
                ..default()
            });
            parent.spawn(TextBundle::from_section(
                "Talk",
                TextStyle {
                    font_size: 18.0,
                    color: Color::WHITE,
                    ..default()
                },
            ));
        });

    let mut input_bundle = TextBundle::from_section(
        "",
        TextStyle {
            font_size: 16.0,
            color: Color::WHITE,
            ..default()
        },
    )
    .with_style(Style {
        position_type: PositionType::Absolute,
        left: Val::Px(10.0),
        right: Val::Px(110.0),
        bottom: Val::Px(130.0),
        padding: UiRect::all(Val::Px(8.0)),
        display: Display::None,
        ..default()
    });
    input_bundle.background_color = BackgroundColor(Color::rgba(0.0, 0.0, 0.0, 0.75));
    commands.spawn((input_bundle, ChatInputText, ChatUiPart));

    commands
        .spawn((
            ButtonBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    right: Val::Px(10.0),
                    bottom: Val::Px(130.0),
                    width: Val::Px(90.0),
                    height: Val::Px(36.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    display: Display::None,
                    ..default()
                },
                background_color: BackgroundColor(Color::rgb(0.2, 0.45, 0.3)),
                ..default()
            },
            SendButton,
            ChatUiPart,
        ))
        .with_children(|parent| {
            parent.spawn(TextBundle::from_section(
                "Send",
                TextStyle {
                    font_size: 16.0,
                    color: Color::WHITE,
                    ..default()
                },
            ));
        });
}

/// Opens the chat input when the contextual Talk prompt is pressed.
pub fn talk_button_interaction(
    mut interactions: Query<&Interaction, (Changed<Interaction>, With<TalkPrompt>)>,
    selection: Res<SelectedCharacter>,
    mut input: ResMut<PlayerInput>,
) {
    for interaction in &mut interactions {
        if *interaction == Interaction::Pressed {
            if let Some(id) = selection.id {
                input.active = true;
                input.target = Some(id);
                input.text.clear();
            }
        }
    }
}

/// Positions the talk prompt just below the selected NPC's nameplate.
pub fn position_talk_prompt(
    cameras: Query<(&Camera, &GlobalTransform)>,
    beans: Query<(&Character, &GlobalTransform), With<Bean>>,
    selection: Res<SelectedCharacter>,
    ui_scale: Res<UiScale>,
    mut prompts: Query<&mut Style, With<TalkPrompt>>,
) {
    let scale = (ui_scale.0 as f32).max(1e-6);
    let Ok((camera, camera_transform)) = cameras.get_single() else {
        return;
    };
    let screen = selection.id.and_then(|id| {
        beans
            .iter()
            .find(|(character, _)| character.id == id)
            .and_then(|(_, transform)| {
                let head = transform.translation() + Vec3::new(0.0, 1.6 / 2.0 + 0.15, 0.0);
                camera.world_to_viewport(camera_transform, head)
            })
    });

    for mut style in &mut prompts {
        match screen {
            Some(screen) => {
                style.display = Display::Flex;
                style.left = Val::Px(screen.x / scale - 56.0);
                style.top = Val::Px(screen.y / scale + 10.0);
            }
            None => {
                style.display = Display::None;
            }
        }
    }
}

/// `E` opens the chat with the selected NPC (when not already typing).
pub fn talk_key(
    keys: Res<Input<KeyCode>>,
    selection: Res<SelectedCharacter>,
    mut input: ResMut<PlayerInput>,
) {
    if input.active {
        return;
    }
    if keys.just_pressed(KeyCode::E) {
        if let Some(id) = selection.id {
            input.active = true;
            input.target = Some(id);
            input.text.clear();
            input.just_opened = true;
        }
    }
}

/// Queues the current message for sending.
pub fn send_button_interaction(
    mut interactions: Query<&Interaction, (Changed<Interaction>, With<SendButton>)>,
    mut input: ResMut<PlayerInput>,
) {
    for interaction in &mut interactions {
        if *interaction == Interaction::Pressed && input.active {
            input.send_pending = true;
        }
    }
}

/// Captures typed characters, backspace, enter, and escape while chatting.
pub fn chat_keyboard_input(
    mut keyboard: EventReader<KeyboardInput>,
    keys: Res<Input<KeyCode>>,
    mut input: ResMut<PlayerInput>,
) {
    if !input.active {
        keyboard.clear();
        return;
    }

    // Swallow the frame the chat opened on so the `E` that opened it is not
    // typed into the box.
    if input.just_opened {
        input.just_opened = false;
        keyboard.clear();
        return;
    }

    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);

    for event in keyboard.read() {
        if event.state != ButtonState::Pressed {
            continue;
        }
        match event.key_code {
            Some(KeyCode::Back) => {
                input.text.pop();
            }
            Some(KeyCode::Return) | Some(KeyCode::NumpadEnter) => {
                input.send_pending = true;
            }
            Some(KeyCode::Escape) => {
                input.active = false;
                input.text.clear();
                input.just_opened = false;
            }
            Some(key) => {
                if input.text.chars().count() < 200 {
                    if let Some(ch) = key_to_char(key, shift) {
                        input.text.push(ch);
                    }
                }
            }
            None => {}
        }
    }
}

/// Sends a queued player message to the targeted character.
pub fn dispatch_player_input(
    mut input: ResMut<PlayerInput>,
    mut messages: EventWriter<PlayerMessage>,
) {
    if !input.send_pending {
        return;
    }
    input.send_pending = false;

    let text = input.text.trim().to_string();
    if text.is_empty() {
        return;
    }
    if let Some(target) = input.target {
        messages.send(PlayerMessage {
            character_id: target,
            text,
        });
    }
    input.text.clear();
}

/// Renders the chat input and hides chat UI when input is inactive.
pub fn render_chat_input(
    input: Res<PlayerInput>,
    mut text: Query<&mut Text, With<ChatInputText>>,
    mut parts: Query<&mut Style, With<ChatUiPart>>,
) {
    let display = if input.active {
        Display::Flex
    } else {
        Display::None
    };
    for mut style in &mut parts {
        if style.display != display {
            style.display = display;
        }
    }
    for mut text in &mut text {
        let value = if input.active {
            format!("> {}_", input.text)
        } else {
            String::new()
        };
        if text.sections[0].value != value {
            text.sections[0].value = value;
        }
    }
}

/// Left-clicking dismisses the current bark ("stays until I click").
pub fn dismiss_bark_on_click(
    mouse_buttons: Res<Input<MouseButton>>,
    mut display: ResMut<BarkDisplay>,
) {
    if mouse_buttons.just_pressed(MouseButton::Left) && display.active.is_some() {
        display.active = None;
        display.queue.clear();
    }
}

pub(crate) fn key_to_char(key: KeyCode, shift: bool) -> Option<char> {
    // Bevy 0.12 names single letters as `A`..`Z`; parse from the Debug repr.
    let name = format!("{key:?}");

    if name.len() == 1 {
        let c = name.chars().next()?;
        if c.is_ascii_alphabetic() {
            return Some(if shift {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            });
        }
        if c.is_ascii_digit() {
            return Some(shift_digit(c, shift));
        }
    }

    // Digits are `Key0`..`Key9`.
    if let Some(digit) = name.strip_prefix("Key") {
        if digit.len() == 1 {
            let c = digit.chars().next()?;
            if c.is_ascii_digit() {
                return Some(shift_digit(c, shift));
            }
        }
    }

    match key {
        KeyCode::Space => Some(' '),
        KeyCode::Period => Some(if shift { '>' } else { '.' }),
        KeyCode::Comma => Some(if shift { '<' } else { ',' }),
        KeyCode::Apostrophe => Some(if shift { '"' } else { '\'' }),
        KeyCode::Semicolon => Some(if shift { ':' } else { ';' }),
        KeyCode::Slash => Some(if shift { '?' } else { '/' }),
        KeyCode::Minus => Some(if shift { '_' } else { '-' }),
        KeyCode::BracketLeft => Some(if shift { '{' } else { '[' }),
        KeyCode::BracketRight => Some(if shift { '}' } else { ']' }),
        KeyCode::Backslash => Some(if shift { '|' } else { '\\' }),
        KeyCode::Grave => Some(if shift { '~' } else { '`' }),
        _ => None,
    }
}

fn shift_digit(c: char, shift: bool) -> char {
    if !shift {
        return c;
    }
    match c {
        '1' => '!',
        '2' => '@',
        '3' => '#',
        '4' => '$',
        '5' => '%',
        '6' => '^',
        '7' => '&',
        '8' => '*',
        '9' => '(',
        '0' => ')',
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::event::Events;
    use bevy::ui::Interaction;

    #[test]
    fn key_mapping_covers_letters_digits_and_shift() {
        assert_eq!(key_to_char(KeyCode::A, false), Some('a'));
        assert_eq!(key_to_char(KeyCode::Z, false), Some('z'));
        assert_eq!(key_to_char(KeyCode::A, true), Some('A'));
        assert_eq!(key_to_char(KeyCode::Key1, false), Some('1'));
        assert_eq!(key_to_char(KeyCode::Key1, true), Some('!'));
        assert_eq!(key_to_char(KeyCode::Space, false), Some(' '));
    }

    #[test]
    fn pressing_talk_opens_input_for_the_selected_character() {
        let mut app = App::new();
        app.init_resource::<PlayerInput>()
            .insert_resource(SelectedCharacter { id: Some(7) })
            .add_systems(Update, talk_button_interaction);
        app.world.spawn((Interaction::Pressed, TalkPrompt));

        app.update();

        let input = app.world.resource::<PlayerInput>();
        assert!(input.active);
        assert_eq!(input.target, Some(7));
    }

    #[test]
    fn talk_key_opens_chat_for_the_selected_character() {
        let mut app = App::new();
        app.init_resource::<PlayerInput>()
            .insert_resource(SelectedCharacter { id: Some(9) })
            .init_resource::<Input<KeyCode>>()
            .add_systems(Update, talk_key);
        app.world
            .resource_mut::<Input<KeyCode>>()
            .press(KeyCode::E);
        app.update();

        let input = app.world.resource::<PlayerInput>();
        assert!(input.active);
        assert_eq!(input.target, Some(9));
    }

    #[test]
    fn opening_the_chat_does_not_type_the_e_key() {
        let mut app = App::new();
        app.init_resource::<PlayerInput>()
            .insert_resource(SelectedCharacter { id: Some(9) })
            .init_resource::<Input<KeyCode>>()
            .add_event::<KeyboardInput>()
            .add_systems(Update, (talk_key, chat_keyboard_input));
        app.world
            .resource_mut::<Input<KeyCode>>()
            .press(KeyCode::E);
        app.world.send_event(KeyboardInput {
            scan_code: 0,
            key_code: Some(KeyCode::E),
            state: ButtonState::Pressed,
            window: Entity::PLACEHOLDER,
        });
        app.update();

        let input = app.world.resource::<PlayerInput>();
        assert!(input.active);
        assert!(
            input.text.is_empty(),
            "the opening E was typed into the box: {:?}",
            input.text
        );
    }

    #[test]
    fn dispatching_sends_a_player_message() {
        let mut app = App::new();
        app.init_resource::<PlayerInput>()
            .add_event::<PlayerMessage>()
            .add_systems(Update, dispatch_player_input);

        {
            let mut input = app.world.resource_mut::<PlayerInput>();
            input.active = true;
            input.target = Some(3);
            input.text = "hey there".to_string();
            input.send_pending = true;
        }

        app.update();

        let events = app.world.resource::<Events<PlayerMessage>>();
        let mut reader = events.get_reader();
        let messages: Vec<_> = reader.read(events).collect();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].character_id, 3);
        assert_eq!(messages[0].text, "hey there");
    }

    fn bark(bubbles: Vec<&str>) -> ActiveBark {
        ActiveBark::new(BarkEmitted {
            speaker_id: 1,
            speaker_name: "Test".to_string(),
            bubbles: bubbles.into_iter().map(str::to_string).collect(),
        })
    }

    #[test]
    fn reveals_at_the_configured_rate() {
        let mut active = bark(vec!["abcdefghij"]);
        advance_reveal(&mut active, 0.5, 10.0);
        assert_eq!(active.revealed, 5);
        assert!(!active.complete);
        advance_reveal(&mut active, 0.5, 10.0);
        assert_eq!(active.revealed, 10);
        assert!(active.complete);
    }

    #[test]
    fn punctuation_introduces_a_pause() {
        let mut active = bark(vec!["ab.cd"]);
        advance_reveal(&mut active, 1.0, 100.0);
        assert_eq!(active.revealed, 3);
        assert!(active.pause_timer > 0.0);
        assert!(!active.complete);

        advance_reveal(&mut active, 0.5, 100.0);
        assert_eq!(active.revealed, 5);
        assert!(active.complete);
    }

    #[test]
    fn bubbles_advance_in_sequence_with_quiet_between() {
        let mut active = bark(vec!["hi", "there"]);
        // First bubble fully revealed; the second is queued behind a beat.
        advance_reveal(&mut active, 1.0, 100.0);
        assert!(!active.complete);
        assert_eq!(active.bubble_index, 1);
        assert_eq!(active.revealed, 0);

        // Second bubble reveals after the between-bubble beat.
        advance_reveal(&mut active, 1.0, 100.0);
        assert!(active.complete);
    }

    #[test]
    fn placement_cycles_and_wraps() {
        assert_eq!(BarkPlacement::BottomBar.next(), BarkPlacement::SpeechBubble);
        assert_eq!(BarkPlacement::SpeechBubble.next(), BarkPlacement::LeftPanel);
        assert_eq!(BarkPlacement::LeftPanel.next(), BarkPlacement::BottomBar);
    }
}
