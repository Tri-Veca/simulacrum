use bevy::prelude::*;
use simulacrum::app::SimulacrumPlugin;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(SimulacrumPlugin)
        .run();
}
