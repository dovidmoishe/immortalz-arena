//! Sound effects and the announcer, cued by the simulation's events and the bout's stages.
//! The files were generated for this game with ElevenLabs (see README, "Credits").
use crate::flow::{COUNT, Match, Stage};
use crate::sim::{Event, Outcome};
use bevy::{
    audio::{PlaybackMode, Volume},
    prelude::*,
};
use std::collections::HashMap;

pub const SOUNDS: [&str; 22] = [
    "swing-light",
    "swing-heavy",
    "hit-light",
    "hit-heavy",
    "hit-launch",
    "block",
    "dodge",
    "land",
    "ringout",
    "ko",
    "respawn",
    "tick",
    "vo-three",
    "vo-two",
    "vo-one",
    "vo-fight",
    "vo-ko",
    "vo-ringout",
    "vo-game",
    "vo-time",
    "vo-sudden-death",
    "ambience",
];

#[derive(Resource)]
struct Sounds(HashMap<&'static str, Handle<AudioSource>>);

#[derive(Component)]
struct Ambience;

pub struct SfxPlugin;
impl Plugin for SfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load).add_systems(Update, (cues, ambience).after(crate::flow::FlowSystems));
    }
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    let map = SOUNDS.iter().map(|name| (*name, assets.load(format!("audio/{name}.wav")))).collect();
    commands.insert_resource(Sounds(map));
}

fn play(commands: &mut Commands, sounds: &Sounds, name: &str, volume: f32, speed: f32) {
    if let Some(h) = sounds.0.get(name) {
        commands.spawn((
            AudioPlayer::new(h.clone()),
            PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed, ..default() },
        ));
    }
}

fn cues(
    mut commands: Commands,
    game: Res<Match>,
    sounds: Res<Sounds>,
    mut last_stage: Local<Option<Stage>>,
    mut last_count: Local<i32>,
    mut seed: Local<u32>,
) {
    if *seed == 0 {
        *seed = 77;
    }
    let mut vary = || {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        0.92 + (*seed >> 24) as f32 / 255. * 0.16
    };
    if *last_stage != Some(game.stage) {
        if game.stage == Stage::Fight {
            play(&mut commands, &sounds, "vo-fight", 1.0, 1.);
        }
        *last_stage = Some(game.stage);
        *last_count = -1;
    }
    if game.stage == Stage::Countdown {
        let n = 3 - (game.stage_t / (COUNT / 3.)) as i32;
        if n != *last_count && n > 0 {
            *last_count = n;
            let vo = match n {
                3 => "vo-three",
                2 => "vo-two",
                _ => "vo-one",
            };
            play(&mut commands, &sounds, vo, 0.95, 1.);
            play(&mut commands, &sounds, "tick", 0.35, 1.);
        }
    }
    let slow = if game.slow > 0. { 0.8 } else { 1. };
    for event in &game.feed {
        match event {
            Event::Swing { heavy, .. } => {
                play(&mut commands, &sounds, if *heavy { "swing-heavy" } else { "swing-light" }, if *heavy { 0.55 } else { 0.4 }, vary() * slow)
            }
            Event::Hit { heavy, blocked, launched, .. } => {
                if *blocked {
                    play(&mut commands, &sounds, "block", 0.6, vary());
                } else if *launched {
                    play(&mut commands, &sounds, "hit-launch", 0.95, vary() * slow);
                } else {
                    play(&mut commands, &sounds, if *heavy { "hit-heavy" } else { "hit-light" }, if *heavy { 0.85 } else { 0.6 }, vary() * slow);
                }
            }
            Event::Dodge { .. } => play(&mut commands, &sounds, "dodge", 0.45, vary()),
            Event::Land { .. } => play(&mut commands, &sounds, "land", 0.5, vary()),
            Event::RingOut { last, .. } => {
                play(&mut commands, &sounds, "ringout", 0.9, slow);
                if !last {
                    play(&mut commands, &sounds, "vo-ringout", 1.0, 1.);
                }
            }
            Event::Ko { last, .. } => {
                play(&mut commands, &sounds, "ko", 0.95, slow);
                if !last {
                    play(&mut commands, &sounds, "vo-ko", 1.0, 1.);
                }
            }
            Event::Respawn { .. } => play(&mut commands, &sounds, "respawn", 0.5, 1.),
            Event::TimeUp => play(&mut commands, &sounds, "vo-time", 1.0, 1.),
            Event::SuddenDeath => play(&mut commands, &sounds, "vo-sudden-death", 1.0, 1.),
            Event::Finished(outcome) => {
                let _ = outcome == &Outcome::Draw;
                play(&mut commands, &sounds, "vo-game", 1.0, 1.);
            }
        }
    }
}

fn ambience(mut commands: Commands, game: Res<Match>, sounds: Res<Sounds>, playing: Query<(), With<Ambience>>) {
    if game.stage != Stage::Loading && playing.is_empty() {
        if let Some(h) = sounds.0.get("ambience") {
            commands.spawn((Ambience, AudioPlayer::new(h.clone()), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::Linear(0.32), ..default() }));
        }
    }
}
