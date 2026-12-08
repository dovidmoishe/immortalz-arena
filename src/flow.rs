//! The bout's life: loading, title or waiting for the host, intro, countdown, fight, result.
//!
//! The simulation (`sim::Bout`) steps in `FixedUpdate`; everything here only decides when
//! it runs and hands its events (`Match::feed`) to the presentation.
use crate::{
    config::Config,
    input::Pads,
    sim::{self, Bout, Event, Phase},
};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Loading,
    Title,
    Waiting,
    Intro,
    Countdown,
    Fight,
    Finished,
}

pub const INTRO: f32 = 2.6;
pub const COUNT: f32 = 2.1;
/// Real seconds between the final blow and the result screen.
const RESULT_DELAY: f32 = 3.2;

#[derive(Resource)]
pub struct Match {
    pub bout: Bout,
    /// Increments with every bout; the finish is reported once per id.
    pub id: u32,
    pub stage: Stage,
    /// Real seconds in this stage.
    pub stage_t: f32,
    pub reported: u32,
    /// Interpolation: each fighter's ground position and height before the last tick.
    pub prev: [(Vec2, f32); 2],
    /// Events since the presentation last looked.
    pub feed: Vec<Event>,
    /// The host asked for a start (`window.arena.start()`).
    pub start_requested: bool,
    /// Real seconds of slow motion left.
    pub slow: f32,
    pub over_t: f32,
    /// Title menu: 0 = against the CPU, 1 = two players.
    pub menu: usize,
    pub art_ready: bool,
}

impl Match {
    pub fn phase_name(&self) -> &'static str {
        if self.bout.phase == Phase::Over && matches!(self.stage, Stage::Fight | Stage::Finished) {
            return "finished";
        }
        match self.stage {
            Stage::Loading | Stage::Title | Stage::Waiting => "waiting",
            Stage::Intro | Stage::Countdown => "countdown",
            Stage::Fight => "fight",
            Stage::Finished => "finished",
        }
    }
    pub fn running(&self) -> bool {
        matches!(self.stage, Stage::Fight | Stage::Finished)
    }
    fn set(&mut self, stage: Stage) {
        self.stage = stage;
        self.stage_t = 0.;
    }
    fn new_bout(&mut self, config: &Config) {
        self.id += 1;
        // Rematches vary the CPU unless the host fixed the seed or this is the demo.
        let seed = if config.demo { config.seed } else { config.seed.wrapping_add(self.id as u64 - 1) };
        self.bout = Bout::new(seed, config.cpu);
        self.prev = [(self.bout.fighters[0].pos, 0.), (self.bout.fighters[1].pos, 0.)];
        self.feed.clear();
        self.slow = 0.;
        self.over_t = 0.;
        self.set(Stage::Intro);
    }
}

/// The stage machine; presentation systems run after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FlowSystems;

pub struct FlowPlugin;
impl Plugin for FlowPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(FixedUpdate, step)
            .add_systems(Update, (advance, slow_motion).chain().in_set(FlowSystems))
            .add_systems(PostUpdate, |mut game: ResMut<Match>| game.feed.clear());
    }
}

fn setup(mut commands: Commands, config: Res<Config>) {
    let bout = Bout::new(config.seed, config.cpu);
    let prev = [(bout.fighters[0].pos, 0.), (bout.fighters[1].pos, 0.)];
    commands.insert_resource(Match {
        bout,
        id: 0,
        stage: Stage::Loading,
        stage_t: 0.,
        reported: 0,
        prev,
        feed: Vec::new(),
        start_requested: false,
        slow: 0.,
        over_t: 0.,
        menu: if config.cpu == [false, false] { 1 } else { 0 },
        art_ready: false,
    });
}

fn step(mut game: ResMut<Match>, mut pads: ResMut<Pads>) {
    if !game.running() {
        return;
    }
    let controls = pads.take();
    let game = &mut *game;
    for i in 0..2 {
        let f = &game.bout.fighters[i];
        game.prev[i] = (f.pos, f.y);
    }
    game.bout.step(controls);
    game.feed.append(&mut game.bout.events);
}

#[expect(clippy::too_many_arguments, reason = "menus read the keyboard, pads and the host")]
fn advance(
    time: Res<Time<Real>>,
    mut game: ResMut<Match>,
    mut config: ResMut<Config>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
) {
    let dt = time.delta_secs().min(0.1);
    game.stage_t += dt;
    let confirm = keys.any_just_pressed([KeyCode::Enter, KeyCode::Space, KeyCode::NumpadEnter])
        || pads.iter().any(|p| p.just_pressed(GamepadButton::South) || p.just_pressed(GamepadButton::Start));
    match game.stage {
        Stage::Loading => {
            if game.art_ready {
                let next = if config.hosted {
                    Stage::Waiting
                } else if config.demo {
                    Stage::Intro
                } else {
                    Stage::Title
                };
                if next == Stage::Intro {
                    game.new_bout(&config);
                } else {
                    game.set(next);
                }
            }
        }
        Stage::Title => {
            let up = keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW])
                || pads.iter().any(|p| p.just_pressed(GamepadButton::DPadUp));
            let down = keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS])
                || pads.iter().any(|p| p.just_pressed(GamepadButton::DPadDown));
            if !config.sides_given && (up || down) {
                game.menu = 1 - game.menu;
            }
            let mut go = confirm;
            if !config.sides_given {
                if keys.just_pressed(KeyCode::Digit1) {
                    game.menu = 0;
                    go = true;
                }
                if keys.just_pressed(KeyCode::Digit2) {
                    game.menu = 1;
                    go = true;
                }
            }
            if go && game.stage_t > 0.3 {
                if !config.sides_given {
                    config.cpu = if game.menu == 0 { [false, true] } else { [false, false] };
                    let names = crate::config::from_pairs(&[]).names;
                    if config.names[1] == "CPU" || config.names[1] == "PLAYER 2" {
                        config.names[1] = if config.cpu[1] { "CPU".into() } else { names[1].clone() };
                    }
                }
                game.new_bout(&config);
            }
        }
        Stage::Waiting => {
            // Natively there is no host page: Enter stands in for `arena.start()`.
            #[cfg(not(target_arch = "wasm32"))]
            if confirm {
                game.start_requested = true;
            }
            if game.start_requested {
                game.start_requested = false;
                game.new_bout(&config);
            }
        }
        Stage::Intro => {
            if game.stage_t >= INTRO || (confirm && !config.demo && !config.hosted && game.stage_t > 0.5) {
                game.set(Stage::Countdown);
            }
        }
        Stage::Countdown => {
            if game.stage_t >= COUNT {
                game.set(Stage::Fight);
            }
        }
        Stage::Fight => {
            if game.bout.phase == Phase::Over {
                game.over_t += dt;
                if game.over_t >= RESULT_DELAY {
                    game.set(Stage::Finished);
                }
            }
        }
        Stage::Finished => {
            let again = game.start_requested || (!config.hosted && confirm && game.stage_t > 1.2);
            if again {
                game.start_requested = false;
                game.new_bout(&config);
            } else if !config.hosted && keys.just_pressed(KeyCode::Escape) {
                game.set(Stage::Title);
            }
        }
    }
    if !matches!(game.stage, Stage::Waiting | Stage::Finished) && game.stage != Stage::Loading {
        // A start that arrives mid-bout is not queued for the next one.
        game.start_requested = false;
    }
}

/// The final blow plays in slow motion; the fixed-step simulation simply runs slower.
fn slow_motion(time: Res<Time<Real>>, mut game: ResMut<Match>, mut virt: ResMut<Time<Virtual>>) {
    let dt = time.delta_secs().min(0.1);
    let finished = game.feed.iter().any(|e| matches!(e, Event::Finished(_)));
    if finished {
        game.slow = 1.9;
    }
    let target = if game.slow > 0. {
        game.slow -= dt;
        0.22
    } else {
        1.
    };
    let speed = virt.relative_speed();
    let next = if target < speed { target } else { (speed + dt * 1.6).min(target) };
    if (next - speed).abs() > 1e-4 {
        virt.set_relative_speed(next);
    }
}

/// Health as the HUD shows it.
pub fn health(game: &Match, i: usize) -> f32 {
    game.bout.health(i) as f32 / sim::MAX_HP as f32
}
