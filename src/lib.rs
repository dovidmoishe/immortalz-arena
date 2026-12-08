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
                resolution: film::resolution(),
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
    #[cfg(not(target_arch = "wasm32"))]
    film::install(&mut app);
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

/// Trailer capture (native): `ARENA_FILM=out.mp4 ARENA_FILM_SECS=60 cargo run --release -- --demo`
/// renders at 1920x1080 on a fixed 1/60 s clock and pipes every frame to ffmpeg, so the
/// footage is a true 60 fps however slowly the machine renders it. Needs `ffmpeg` on PATH.
pub mod film {
    use bevy::prelude::*;
    use bevy::window::WindowResolution;

    pub fn resolution() -> WindowResolution {
        if cfg!(not(target_arch = "wasm32")) && std::env::var_os("ARENA_FILM").is_some() {
            WindowResolution::new(1920, 1080).with_scale_factor_override(1.0)
        } else {
            (1280, 720).into()
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn install(app: &mut App) {
        use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
        use bevy::time::TimeUpdateStrategy;
        use std::io::Write;
        use std::process::{Child, Command, Stdio};
        use std::sync::{Arc, Mutex};
        use std::time::Duration;

        let Some(out) = std::env::var_os("ARENA_FILM") else { return };
        let frames = std::env::var("ARENA_FILM_SECS").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(60.) * 60.;
        let ffmpeg: Child = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", "1920x1080", "-r", "60", "-i", "-"])
            .args(["-c:v", "libx264", "-preset", "slow", "-crf", "14", "-pix_fmt", "yuv420p"])
            .arg(&out)
            .stdin(Stdio::piped())
            .spawn()
            .expect("ARENA_FILM needs ffmpeg on PATH");
        let sink = Arc::new(Mutex::new((Some(ffmpeg), 0u32)));

        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1. / 60.)));
        app.add_systems(Last, move |mut commands: Commands, mut asked: Local<u32>, mut exit: MessageWriter<AppExit>| {
            let written = sink.lock().unwrap().1;
            if (*asked as f32) < frames {
                // Hold the clock until the renderer has caught up, so frames are never dropped.
                if *asked > written + 3 {
                    std::thread::sleep(Duration::from_millis(2));
                }
                *asked += 1;
                let sink = sink.clone();
                commands.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
                    let mut guard = sink.lock().unwrap();
                    let (child, n) = &mut *guard;
                    let Some(child) = child.as_mut() else { return };
                    if let Ok(img) = shot.image.clone().try_into_dynamic() {
                        let rgba = img.to_rgba8();
                        if rgba.width() == 1920 && rgba.height() == 1080 {
                            let _ = child.stdin.as_mut().unwrap().write_all(&rgba);
                            *n += 1;
                        }
                    }
                });
            } else if written as f32 >= frames || *asked as f32 >= frames + 600. {
                if let Some(mut child) = sink.lock().unwrap().0.take() {
                    drop(child.stdin.take());
                    let _ = child.wait();
                }
                exit.write(AppExit::Success);
            }
        });
    }
}
