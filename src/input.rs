//! Keyboard and gamepads into each side's `sim::Controls`.
//!
//! P1: WASD, F light, G heavy, H block.  P2: arrows, K light, L heavy, ; block.
//! Dodge: tap a direction while blocking (or East / B on a pad).
//! When only one side is human, both key sets drive it.
//! Pads: stick or d-pad, South/West light, North heavy, any shoulder block, East dodge.
//! The first connected pad plays the first human side, the second pad the other.
use crate::{config::Config, sim::Controls};
use bevy::{input::InputSystems, prelude::*};

#[derive(Resource, Default)]
pub struct Pads {
    held: [Controls; 2],
    /// Presses since the simulation last stepped, so none is lost between ticks.
    latched: [Controls; 2],
}

impl Pads {
    /// The controls for one tick: what is held now, plus any press since the last tick.
    pub fn take(&mut self) -> [Controls; 2] {
        let mut out = self.held;
        for i in 0..2 {
            out[i].light |= self.latched[i].light;
            out[i].heavy |= self.latched[i].heavy;
            out[i].dodge |= self.latched[i].dodge;
            out[i].block |= self.latched[i].block;
            if self.latched[i].dodge && out[i].stick == Vec2::ZERO {
                out[i].stick = self.latched[i].stick;
            }
        }
        self.latched = [Controls::default(); 2];
        out
    }
}

pub struct InputPlugin;
impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pads>().add_systems(PreUpdate, sample.after(InputSystems));
    }
}

struct Keys {
    up: KeyCode,
    down: KeyCode,
    left: KeyCode,
    right: KeyCode,
    light: KeyCode,
    heavy: KeyCode,
    block: KeyCode,
}
const P1: Keys = Keys {
    up: KeyCode::KeyW,
    down: KeyCode::KeyS,
    left: KeyCode::KeyA,
    right: KeyCode::KeyD,
    light: KeyCode::KeyF,
    heavy: KeyCode::KeyG,
    block: KeyCode::KeyH,
};
const P2: Keys = Keys {
    up: KeyCode::ArrowUp,
    down: KeyCode::ArrowDown,
    left: KeyCode::ArrowLeft,
    right: KeyCode::ArrowRight,
    light: KeyCode::KeyK,
    heavy: KeyCode::KeyL,
    block: KeyCode::Semicolon,
};

fn read_keys(keys: &ButtonInput<KeyCode>, k: &Keys, c: &mut Controls, latch: &mut Controls) {
    let axis = |neg: KeyCode, pos: KeyCode| (keys.pressed(pos) as i32 - keys.pressed(neg) as i32) as f32;
    let stick = Vec2::new(axis(k.left, k.right), axis(k.down, k.up));
    if stick != Vec2::ZERO {
        c.stick = (c.stick + stick).clamp_length_max(1.);
    }
    c.block |= keys.pressed(k.block);
    latch.light |= keys.just_pressed(k.light);
    latch.heavy |= keys.just_pressed(k.heavy);
    if keys.pressed(k.block) && keys.any_just_pressed([k.up, k.down, k.left, k.right]) {
        latch.dodge = true;
        latch.stick = stick;
    }
}

fn read_pad(pad: &Gamepad, c: &mut Controls, latch: &mut Controls) {
    let mut stick = pad.left_stick();
    if stick.length() < 0.25 {
        stick = Vec2::ZERO;
    }
    let dpad = Vec2::new(
        pad.pressed(GamepadButton::DPadRight) as i32 as f32 - pad.pressed(GamepadButton::DPadLeft) as i32 as f32,
        pad.pressed(GamepadButton::DPadUp) as i32 as f32 - pad.pressed(GamepadButton::DPadDown) as i32 as f32,
    );
    let stick = if dpad != Vec2::ZERO { dpad } else { stick };
    if stick != Vec2::ZERO {
        c.stick = (c.stick + stick).clamp_length_max(1.);
    }
    use GamepadButton::*;
    let block = [LeftTrigger, RightTrigger, LeftTrigger2, RightTrigger2].iter().any(|b| pad.pressed(*b));
    c.block |= block;
    latch.light |= pad.just_pressed(South) || pad.just_pressed(West);
    latch.heavy |= pad.just_pressed(North);
    if pad.just_pressed(East) {
        latch.dodge = true;
        latch.stick = stick;
    }
}

fn sample(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<(Entity, &Gamepad)>,
    config: Res<Config>,
    mut state: ResMut<Pads>,
) {
    let humans: Vec<usize> = (0..2).filter(|&i| !config.cpu[i]).collect();
    let mut held = [Controls::default(); 2];
    let mut latch = [Controls::default(); 2];
    match humans.as_slice() {
        [only] => {
            read_keys(&keys, &P1, &mut held[*only], &mut latch[*only]);
            read_keys(&keys, &P2, &mut held[*only], &mut latch[*only]);
        }
        [a, b] => {
            read_keys(&keys, &P1, &mut held[*a], &mut latch[*a]);
            read_keys(&keys, &P2, &mut held[*b], &mut latch[*b]);
        }
        _ => {}
    }
    let mut list: Vec<(Entity, &Gamepad)> = pads.iter().collect();
    list.sort_by_key(|(e, _)| *e);
    for (slot, (_, pad)) in list.iter().enumerate() {
        if let Some(&side) = humans.get(slot) {
            read_pad(pad, &mut held[side], &mut latch[side]);
        }
    }
    state.held = held;
    for i in 0..2 {
        let l = &mut state.latched[i];
        l.light |= latch[i].light;
        l.heavy |= latch[i].heavy;
        if latch[i].dodge {
            l.dodge = true;
            l.stick = latch[i].stick;
        }
    }
}
