//! The character creator screen.
//!
//! Two tabs over a live 3D preview:
//! - **Appearance** — body type, skin, hair, eyes, features, clothes, each
//!   cycled with small +/− buttons (30% menu buttons).
//! - **Stats** — 18 points across the six core stats with +/− buttons, a name
//!   field, and a Myers-Briggs dropdown.
//!
//! Presentation only. It owns the work-in-progress [`CreatorState`]; on **Begin
//! Life** it records the world and emits [`PlayerConfirmed`], and the simulation
//! validates and starts the world (ADR 0001).

use bevy::input::keyboard::KeyboardInput;
use bevy::input::ButtonState;
use bevy::prelude::*;

use crate::characters::appearance::{AppearanceCatalog, CATEGORY_IDS};
use crate::characters::character::CORE_STAT_MAX;
use crate::characters::creation::{roll_stats, CharacterConfig, GameMode, CREATION_POINTS};
use crate::characters::personality::MyersBriggs;
use crate::presentation::preview::{PREVIEW_H, PREVIEW_W, PREVIEW_X, PREVIEW_Y};
use crate::presentation::ui::design::{self, ButtonSize, UiArt, INK, INK_MUTED};
use crate::presentation::ui::dialogue::key_to_char;
use crate::presentation::ui::worlds::{WorldEntry, WorldList};
use crate::simulation::region::RegionRegistry;
use crate::simulation::state::{GamePhase, PlayerConfirmed};

// ---- Layout (1920×1080 baseline) -------------------------------------------

const TAB_X: f32 = 640.0;
const TAB_Y: f32 = 150.0;
const TAB_GAP: f32 = 20.0;

const PANEL_X: f32 = 640.0;
const PANEL_Y: f32 = 268.0;
const PANEL_W: f32 = 1160.0;
const PANEL_H: f32 = 540.0;
const ROW_STEP: f32 = 54.0;
const LABEL_W: f32 = 300.0;
const VALUE_W: f32 = 300.0;

const MBTI_PANEL_X: f32 = 1180.0;
const MBTI_PANEL_Y: f32 = 600.0;

/// Maximum length of the player-entered name.
const NAME_MAX_CHARS: usize = 24;

// ---- State -----------------------------------------------------------------

/// Which creator tab is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreatorTab {
    Appearance,
    Stats,
}

/// Region + mode chosen before the creator opens (see the create-world screen).
#[derive(Resource, Debug, Clone)]
pub struct CreationDraft {
    pub region_id: String,
    pub starting_condition_id: String,
    pub mode: GameMode,
}

impl Default for CreationDraft {
    fn default() -> Self {
        Self {
            region_id: String::new(),
            starting_condition_id: String::new(),
            mode: GameMode::Normal,
        }
    }
}

/// The in-progress creation choices. Presentation-owned until confirmed.
#[derive(Resource, Debug, Clone)]
pub struct CreatorState {
    pub config: CharacterConfig,
    pub tab: CreatorTab,
    pub mbti_open: bool,
}

/// Every clickable creator control.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatorAction {
    Tab(CreatorTab),
    /// Cycle an appearance category (index into [`CATEGORY_IDS`]) by ±1.
    AppearanceStep(usize, i32),
    StatDown(usize),
    StatUp(usize),
    MbtiToggle,
    MbtiType(usize),
    Back,
    Begin,
}

/// (Creator buttons store their [`CreatorAction`] directly as a component.)

/// The three togglable content panels.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum CreatorPanel {
    Appearance,
    Stats,
    Mbti,
}

/// A creator text node whose contents are recomputed from [`CreatorState`].
#[derive(Component, Clone, Copy)]
pub enum CreatorText {
    /// The current option label of an appearance category.
    Appearance(usize),
    /// A core stat's value.
    Stat(usize),
    /// The points-remaining readout.
    Points,
    /// The name field.
    Name,
    /// The selected Myers-Briggs type.
    Mbti,
}

/// Marker for the whole creator hierarchy.
#[derive(Component)]
pub struct CreatorRoot;

// ---- Stat field access -----------------------------------------------------

fn stat(config: &CharacterConfig, index: usize) -> u8 {
    match index {
        0 => config.stats.intelligence,
        1 => config.stats.maturity,
        2 => config.stats.agency,
        3 => config.stats.likability,
        4 => config.stats.cool,
        _ => config.stats.quirky,
    }
}

fn set_stat(config: &mut CharacterConfig, index: usize, value: u8) {
    let value = value.min(CORE_STAT_MAX);
    match index {
        0 => config.stats.intelligence = value,
        1 => config.stats.maturity = value,
        2 => config.stats.agency = value,
        3 => config.stats.likability = value,
        4 => config.stats.cool = value,
        _ => config.stats.quirky = value,
    }
}

const STAT_LABELS: [&str; 6] = [
    "Intelligence",
    "Maturity",
    "Agency",
    "Likability",
    "Cool",
    "Quirky",
];

/// Cycles an appearance option label, wrapping. Pure so it can be tested.
fn cycle_option(catalog: &AppearanceCatalog, category: &str, current: &str, delta: i32) -> String {
    let count = catalog.option_count(category) as i32;
    if count <= 0 {
        return current.to_string();
    }
    let index = catalog.index_of(category, current) as i32;
    let next = (index + delta).rem_euclid(count) as usize;
    catalog
        .option_at(category, next)
        .map(str::to_string)
        .unwrap_or_else(|| current.to_string())
}

// ---- UI construction -------------------------------------------------------

fn label(parent: &mut ChildBuilder, text: &str, width: f32, size: f32, color: Color) {
    parent.spawn(
        TextBundle::from_section(
            text,
            TextStyle {
                font_size: size,
                color,
                ..default()
            },
        )
        .with_style(Style {
            width: Val::Px(width),
            ..default()
        }),
    );
}

fn dynamic_text(parent: &mut ChildBuilder, marker: CreatorText, width: f32, size: f32) {
    parent.spawn((
        TextBundle::from_section(
            "",
            TextStyle {
                font_size: size,
                color: INK,
                ..default()
            },
        )
        .with_style(Style {
            width: Val::Px(width),
            ..default()
        }),
        marker,
    ));
}

fn flex_row(parent: &mut ChildBuilder, top: f32, build: impl FnOnce(&mut ChildBuilder)) {
    parent
        .spawn(NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(top),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(16.0),
                ..default()
            },
            ..default()
        })
        .with_children(build);
}

fn small_button(parent: &mut ChildBuilder, art: &UiArt, label: &str, action: CreatorAction) {
    design::button(parent, art, label, ButtonSize::Small, Style::default(), action);
}

/// Builds the whole creator screen and inserts its working state.
pub fn setup_creator(
    mut commands: Commands,
    art: Res<UiArt>,
    regions: Res<RegionRegistry>,
    catalog: Res<AppearanceCatalog>,
    draft: Res<CreationDraft>,
) {
    let mut config = CharacterConfig::balanced();

    // Region and mode come from the create-world → mode steps.
    if let Some(region) = regions
        .region(&draft.region_id)
        .or_else(|| regions.default_region())
    {
        config.region_id = region.id.clone();
        config.starting_condition_id = region
            .starting_conditions
            .first()
            .map(|condition| condition.id.clone())
            .unwrap_or_default();
    }
    config.mode = draft.mode;
    for id in CATEGORY_IDS {
        if let Some(first) = catalog.first_option(id) {
            config.appearance.set_value(id, first);
        }
    }
    if draft.mode == GameMode::Hard {
        config.stats = roll_stats(&mut rand::thread_rng());
    }

    commands.insert_resource(CreatorState {
        config,
        tab: CreatorTab::Appearance,
        mbti_open: false,
    });

    let stage = design::spawn_chrome(&mut commands, &art, Some("CHARACTER CREATOR"), CreatorRoot);
    commands.entity(stage).with_children(|stage| {
        // Back (small, top-left).
        design::button(
            stage,
            &art,
            "Back",
            ButtonSize::Small,
            Style {
                position_type: PositionType::Absolute,
                left: Val::Px(60.0),
                top: Val::Px(40.0),
                ..default()
            },
            CreatorAction::Back,
        );

        // Live model preview frame. The preview camera draws the studio over
        // this region (so it appears above the UI here).
        stage.spawn(NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                left: Val::Px(PREVIEW_X - 8.0),
                top: Val::Px(PREVIEW_Y - 8.0),
                width: Val::Px(PREVIEW_W + 16.0),
                height: Val::Px(PREVIEW_H + 16.0),
                border: UiRect::all(Val::Px(3.0)),
                ..default()
            },
            background_color: BackgroundColor(Color::NONE),
            border_color: BorderColor(design::RESTING_BORDER),
            ..default()
        });

        // Tabs.
        let tab_width = ButtonSize::Large.dims().x;
        for (index, (tab, text)) in [
            (CreatorTab::Appearance, "Appearance"),
            (CreatorTab::Stats, "Stats"),
        ]
        .into_iter()
        .enumerate()
        {
            design::button(
                stage,
                &art,
                text,
                ButtonSize::Large,
                Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(TAB_X + index as f32 * (tab_width + TAB_GAP)),
                    top: Val::Px(TAB_Y),
                    ..default()
                },
                CreatorAction::Tab(tab),
            );
        }

        spawn_appearance_panel(stage, &catalog, &art);
        spawn_stats_panel(stage, &art);
        spawn_mbti_panel(stage, &art);

        // Begin (large, bottom).
        design::button(
            stage,
            &art,
            "Begin Life",
            ButtonSize::Large,
            Style {
                position_type: PositionType::Absolute,
                left: Val::Px(PANEL_X + 340.0),
                top: Val::Px(884.0),
                ..default()
            },
            CreatorAction::Begin,
        );
    });
}

fn panel_style() -> Style {
    Style {
        position_type: PositionType::Absolute,
        left: Val::Px(PANEL_X),
        top: Val::Px(PANEL_Y),
        width: Val::Px(PANEL_W),
        height: Val::Px(PANEL_H),
        flex_direction: FlexDirection::Column,
        ..default()
    }
}

fn spawn_appearance_panel(stage: &mut ChildBuilder, catalog: &AppearanceCatalog, art: &UiArt) {
    stage
        .spawn((
            NodeBundle {
                style: panel_style(),
                ..default()
            },
            CreatorPanel::Appearance,
        ))
        .with_children(|panel| {
            for (index, id) in CATEGORY_IDS.iter().enumerate() {
                let top = index as f32 * ROW_STEP;
                let label_text = catalog
                    .category(id)
                    .map(|category| category.label.clone())
                    .unwrap_or_else(|| id.to_string());
                flex_row(panel, top, |row| {
                    label(row, &label_text, LABEL_W, 30.0, INK);
                    dynamic_text(row, CreatorText::Appearance(index), VALUE_W, 30.0);
                    small_button(row, art, "-", CreatorAction::AppearanceStep(index, -1));
                    small_button(row, art, "+", CreatorAction::AppearanceStep(index, 1));
                });
            }
        });
}

fn spawn_stats_panel(stage: &mut ChildBuilder, art: &UiArt) {
    stage
        .spawn((
            NodeBundle {
                style: panel_style(),
                ..default()
            },
            CreatorPanel::Stats,
        ))
        .with_children(|panel| {
            // Name row.
            flex_row(panel, 0.0, |row| {
                label(row, "Name", LABEL_W, 30.0, INK);
                dynamic_text(row, CreatorText::Name, VALUE_W * 2.0 + 102.0, 30.0);
            });

            // Stat rows.
            for index in 0..6 {
                let top = (index as f32 + 1.0) * ROW_STEP;
                flex_row(panel, top, |row| {
                    label(row, STAT_LABELS[index], LABEL_W, 30.0, INK);
                    small_button(row, art, "-", CreatorAction::StatDown(index));
                    dynamic_text(row, CreatorText::Stat(index), 90.0, 30.0);
                    small_button(row, art, "+", CreatorAction::StatUp(index));
                });
            }

            // Points readout.
            panel.spawn((
                TextBundle::from_section(
                    "",
                    TextStyle {
                        font_size: 24.0,
                        color: INK_MUTED,
                        ..default()
                    },
                )
                .with_style(Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(7.0 * ROW_STEP),
                    ..default()
                }),
                CreatorText::Points,
            ));

            // Myers-Briggs row.
            flex_row(panel, 8.0 * ROW_STEP, |row| {
                label(row, "Personality", LABEL_W, 30.0, INK);
                dynamic_text(row, CreatorText::Mbti, VALUE_W + 140.0, 30.0);
                small_button(row, art, "v", CreatorAction::MbtiToggle);
            });
        });
}

fn spawn_mbti_panel(stage: &mut ChildBuilder, art: &UiArt) {
    stage
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(MBTI_PANEL_X),
                    top: Val::Px(MBTI_PANEL_Y),
                    width: Val::Px(500.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(10.0)),
                    ..default()
                },
                background_color: BackgroundColor(Color::rgba(0.93, 0.94, 0.96, 0.98)),
                z_index: ZIndex::Global(120),
                ..default()
            },
            CreatorPanel::Mbti,
        ))
        .with_children(|panel| {
            for row in 0..8 {
                panel
                    .spawn(NodeBundle {
                        style: Style {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(10.0),
                            ..default()
                        },
                        ..default()
                    })
                    .with_children(|row_node| {
                        for col in 0..2 {
                            let index = row * 2 + col;
                            let code = MyersBriggs::ALL[index].code();
                            small_button(row_node, art, &code, CreatorAction::MbtiType(index));
                        }
                    });
            }
        });
}

/// Despawns the creator screen and drops its working state.
pub fn despawn_creator(mut commands: Commands, roots: Query<Entity, With<CreatorRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn_recursive();
    }
    commands.remove_resource::<CreatorState>();
}

/// Applies a creator button press to the working state.
pub fn creator_interaction(
    mut interactions: Query<(&Interaction, &CreatorAction), Changed<Interaction>>,
    catalog: Res<AppearanceCatalog>,
    regions: Res<RegionRegistry>,
    mut state: ResMut<CreatorState>,
    mut confirmations: EventWriter<PlayerConfirmed>,
    mut worlds: ResMut<WorldList>,
    mut next_phase: ResMut<NextState<GamePhase>>,
) {
    for (interaction, action) in &mut interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *action {
            CreatorAction::Tab(tab) => state.tab = tab,
            CreatorAction::AppearanceStep(category, delta) => {
                let id = CATEGORY_IDS[category];
                let current = state.config.appearance.value(id).to_string();
                let next = cycle_option(&catalog, id, &current, delta);
                state.config.appearance.set_value(id, next);
            }
            CreatorAction::StatDown(index) => {
                if state.config.mode == GameMode::Hard {
                    continue;
                }
                let value = stat(&state.config, index);
                set_stat(&mut state.config, index, value.saturating_sub(1));
            }
            CreatorAction::StatUp(index) => {
                if state.config.mode == GameMode::Hard {
                    continue;
                }
                if state.config.points_remaining() > 0 {
                    let value = stat(&state.config, index);
                    set_stat(&mut state.config, index, value.saturating_add(1));
                }
            }
            CreatorAction::MbtiToggle => state.mbti_open = !state.mbti_open,
            CreatorAction::MbtiType(index) => {
                if let Some(personality) = MyersBriggs::ALL.get(index) {
                    state.config.personality = *personality;
                }
                state.mbti_open = false;
            }
            CreatorAction::Back => next_phase.set(GamePhase::ModeSelect),
            CreatorAction::Begin => {
                if state.config.points_are_valid() {
                    record_world(&mut worlds, &regions, &state.config);
                    confirmations.send(PlayerConfirmed(state.config.clone()));
                }
            }
        }
    }
}

fn record_world(worlds: &mut WorldList, regions: &RegionRegistry, config: &CharacterConfig) {
    let region = regions
        .region(&config.region_id)
        .map(|region| region.name.clone())
        .unwrap_or_else(|| config.region_id.clone());
    let name = if config.name.trim().is_empty() {
        "Unnamed".to_string()
    } else {
        config.name.trim().to_string()
    };
    worlds.worlds.push(WorldEntry {
        id: String::new(),
        name,
        region,
        mode: config.mode.label().to_string(),
    });
}

/// Captures typed characters for the player's name.
pub fn creator_name_input(
    mut keyboard: EventReader<KeyboardInput>,
    keys: Res<Input<KeyCode>>,
    mut state: ResMut<CreatorState>,
) {
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    for event in keyboard.read() {
        if event.state != ButtonState::Pressed {
            continue;
        }
        match event.key_code {
            Some(KeyCode::Back) => {
                state.config.name.pop();
            }
            Some(KeyCode::Delete) => {
                state.config.name.clear();
            }
            Some(KeyCode::Return)
            | Some(KeyCode::NumpadEnter)
            | Some(KeyCode::Escape)
            | Some(KeyCode::Tab) => {}
            Some(key) => {
                if state.config.name.chars().count() < NAME_MAX_CHARS {
                    if let Some(ch) = key_to_char(key, shift) {
                        state.config.name.push(ch);
                    }
                }
            }
            None => {}
        }
    }
}

/// Rebuilds labels and applies tab/selection styling.
pub fn render_creator(
    state: Res<CreatorState>,
    mut buttons: Query<(&Interaction, &CreatorAction, &mut BackgroundColor, &mut BorderColor)>,
    mut texts: Query<(&CreatorText, &mut Text)>,
    mut panels: Query<(&CreatorPanel, &mut Style)>,
) {
    for (interaction, action, mut background, mut border) in &mut buttons {
        let selected = is_selected(*action, &state);
        border.0 = if selected {
            design::SELECTED_BORDER
        } else {
            Color::NONE
        };
        *background = design::button_background(*interaction);
    }

    for (kind, mut text) in &mut texts {
        let rendered = match kind {
            CreatorText::Appearance(index) => {
                state.config.appearance.value(CATEGORY_IDS[*index]).to_string()
            }
            CreatorText::Stat(index) => stat(&state.config, *index).to_string(),
            CreatorText::Points => format!(
                "Points remaining: {}  (spend {} across six stats, max {})",
                state.config.points_remaining(),
                CREATION_POINTS,
                CORE_STAT_MAX
            ),
            CreatorText::Name => {
                if state.config.name.is_empty() {
                    "> type a name (optional)_".to_string()
                } else {
                    format!("> {}_", state.config.name)
                }
            }
            CreatorText::Mbti => state.config.personality.label(),
        };
        if text.sections[0].value != rendered {
            text.sections[0].value = rendered;
        }
    }

    for (panel, mut style) in &mut panels {
        style.display = match panel {
            CreatorPanel::Appearance => display_for(state.tab == CreatorTab::Appearance),
            CreatorPanel::Stats => display_for(state.tab == CreatorTab::Stats),
            CreatorPanel::Mbti => display_for(state.mbti_open),
        };
    }
}

fn display_for(visible: bool) -> Display {
    if visible {
        Display::Flex
    } else {
        Display::None
    }
}

fn is_selected(action: CreatorAction, state: &CreatorState) -> bool {
    match action {
        CreatorAction::Tab(tab) => tab == state.tab,
        CreatorAction::MbtiType(index) => {
            MyersBriggs::ALL.get(index) == Some(&state.config.personality)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::appearance::test_catalog;

    #[test]
    fn cycle_option_wraps_both_ways() {
        let catalog = test_catalog();
        let count = catalog.option_count("hair");
        let first = catalog.option_at("hair", 0).unwrap().to_string();
        let last = catalog.option_at("hair", count - 1).unwrap().to_string();

        assert_eq!(cycle_option(&catalog, "hair", &first, -1), last);
        assert_eq!(cycle_option(&catalog, "hair", &last, 1), first);
    }

    #[test]
    fn stat_helpers_are_bounded() {
        let mut config = CharacterConfig::balanced();
        set_stat(&mut config, 0, 99);
        assert_eq!(stat(&config, 0), CORE_STAT_MAX);
        set_stat(&mut config, 0, 3);
        assert_eq!(stat(&config, 0), 3);
    }

    #[test]
    fn creator_buttons_apply_their_action() {
        use crate::characters::appearance::test_catalog;
        use crate::presentation::ui::worlds::WorldList;
        use crate::simulation::region::test_registry;
        use crate::simulation::state::{GamePhase, PlayerConfirmed};

        let mut app = App::new();
        app.add_state::<GamePhase>();
        app.add_event::<PlayerConfirmed>();
        app.insert_resource(test_catalog());
        app.insert_resource(test_registry());
        app.init_resource::<WorldList>();
        app.insert_resource(CreatorState {
            config: CharacterConfig::balanced(),
            tab: CreatorTab::Appearance,
            mbti_open: false,
        });
        app.add_systems(Update, creator_interaction);

        // A pressed button must actually drive the creator state. This guards the
        // regression where buttons carried `CreatorAction` but the systems queried
        // an unused wrapper component, leaving every button inert.
        app.world
            .spawn((Interaction::Pressed, CreatorAction::Tab(CreatorTab::Stats)));
        app.update();
        assert_eq!(app.world.resource::<CreatorState>().tab, CreatorTab::Stats);

        app.world
            .spawn((Interaction::Pressed, CreatorAction::MbtiToggle));
        app.update();
        assert!(app.world.resource::<CreatorState>().mbti_open);
    }
}
