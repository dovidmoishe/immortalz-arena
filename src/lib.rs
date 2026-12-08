//! Ember Rift: a 1v1 sky-arena fighter by Immortalz Gaming.
//!
//! `sim` is the whole fight, deterministic and stepped at 60 Hz in `FixedUpdate`. Every
//! other module only presents it: the rigged fighters, the floating arena, the camera,
//! effects, sound, the HUD, and the bridge to a hosting web page (`web`).
use avian3d::prelude::*;
use bevy::prelude::*;

mod arena;
mod audio;
mod camera;
pub mod config;
mod fighters;
mod flow;
mod hud;
mod input;
pub mod sim;
mod typeface;
mod vfx;
mod web;

/// The seed `?demo=1` uses: a CPU-vs-CPU bout that ends one stock to none in about 40 s.
pub const DEMO_SEED: u64 = 284;
pub const TITLE: &str = "Ember Rift";

pub fn run() {
    let config = config::read();
    let plugins = DefaultPlugins
        .set(AssetPlugin {
            // Every asset uses default loader settings: skip the `.meta` request per file.
            meta_check: bevy::asset::AssetMetaCheck::Never,
            ..default()
        })
        .set(WindowPlugin {
            primary_window: Some(Window {
                title: TITLE.into(),
                resolution: (1280, 720).into(),
                canvas: Some("#arena".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                ..default()
            }),
            ..default()
        });
    let mut app = App::new();
    app.add_plugins(plugins)
        .add_plugins(typeface::TypefacePlugin)
        .add_plugins(PhysicsPlugins::default())
        .insert_resource(Gravity(Vec3::NEG_Y * 18.))
        .insert_resource(Time::<Fixed>::from_hz(sim::HZ as f64))
        .insert_resource(config)
        .add_plugins((
            flow::FlowPlugin,
            input::InputPlugin,
            arena::ArenaPlugin,
            fighters::FighterPlugin,
            camera::CameraPlugin,
            vfx::VfxPlugin,
            hud::HudPlugin,
            audio::SfxPlugin,
            web::WebPlugin,
        ));
    #[cfg(not(target_arch = "wasm32"))]
    app.add_systems(Update, shots::system);
    app.run();
}

/// Review aid (native): `ARENA_SHOTS="4,9,15" ARENA_SHOT_DIR=review/x cargo run --release -- --demo`
/// saves a window screenshot at each listed second and exits after the last.
#[cfg(not(target_arch = "wasm32"))]
pub mod shots {
    use bevy::prelude::*;
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    pub fn system(time: Res<Time<Real>>, mut commands: Commands, mut done: Local<usize>, mut exit: MessageWriter<AppExit>) {
        let Ok(list) = std::env::var("ARENA_SHOTS") else { return };
        let dir = std::env::var("ARENA_SHOT_DIR").unwrap_or_else(|_| "review".into());
        let times: Vec<f32> = list.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        if *done < times.len() && time.elapsed_secs() >= times[*done] {
            let _ = std::fs::create_dir_all(&dir);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/shot-{:02}.png", *done)));
            *done += 1;
        } else if *done == times.len() && time.elapsed_secs() >= times[times.len() - 1] + 1.0 {
            exit.write(AppExit::Success);
        }
    }
}
