//! The fight itself: a deterministic simulation stepped at a fixed 60 ticks a second.
//!
//! Nothing here reads the clock, the renderer or the OS. The same seed and the same
//! inputs always give the same bout, which is what makes `?demo=1` replay exactly.
//! The CPU's choices come from the bout's own seeded generator (`Rng`), so a CPU-vs-CPU
//! bout depends on nothing but its seed. Only `+ - * /` and `sqrt` are used (no
//! trigonometry), so the native and browser builds compute the same numbers.
//!
//! Ground coordinates are `Vec2(x, z)`: x to the right on screen, z toward the camera.
use bevy::math::Vec2;

pub const HZ: f32 = 60.;
const DT: f32 = 1. / HZ;
/// Radius of the platform's flat top, in metres. Beyond it is the drop.
pub const RADIUS: f32 = 7.;
/// Walking and dodging stop this far inside the rim; only a hit can carry a fighter over.
const WALK_RIM: f32 = RADIUS - 0.4;
pub const STOCKS: u8 = 2;
pub const MAX_HP: i32 = 100;
pub const ROUND_TICKS: u32 = 99 * 60;
const WALK: f32 = 3.7;
const GRAVITY: f32 = 22.;
/// Below this height a falling fighter is gone.
const FALL_DEPTH: f32 = -16.;
const BODY: f32 = 1.0;
const BUFFER: u8 = 9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// Screen-space stick: x right, y up (away from the camera).
    pub stick: Vec2,
    pub light: bool,
    pub heavy: bool,
    pub block: bool,
    pub dodge: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Idle,
    Walk,
    /// The three-hit string: left jab, right jab, left hook.
    Light(u8),
    Heavy,
    Block,
    BlockStun(u16),
    Dodge,
    Stun(u16),
    /// Thrown off the feet by a big hit.
    Launched,
    Down,
    GetUp,
    /// Over the rim.
    Falling,
    /// Out of health: thrown down, then gone.
    Ko,
    /// Waiting to drop back in.
    Out,
    Spawn,
    Victory,
}

pub struct Move {
    pub startup: u16,
    pub active: u16,
    pub total: u16,
    pub damage: i32,
    pub reach: f32,
    pub knock: f32,
    pub stun: u16,
    pub hitstop: u16,
    /// Lunge speed during startup, m/s.
    pub lunge: f32,
}

pub const LIGHTS: [Move; 3] = [
    Move { startup: 6, active: 3, total: 19, damage: 5, reach: 1.45, knock: 2.6, stun: 15, hitstop: 3, lunge: 2.2 },
    Move { startup: 6, active: 3, total: 19, damage: 5, reach: 1.45, knock: 2.6, stun: 15, hitstop: 3, lunge: 2.2 },
    Move { startup: 9, active: 4, total: 30, damage: 8, reach: 1.5, knock: 4.6, stun: 21, hitstop: 6, lunge: 2.8 },
];
pub const HEAVY: Move = Move { startup: 17, active: 5, total: 44, damage: 13, reach: 1.85, knock: 7.2, stun: 26, hitstop: 10, lunge: 3.2 };
const DODGE_TICKS: u32 = 21;
const DODGE_COOLDOWN: u16 = 22;
const DOWN_TICKS: u32 = 38;
const GETUP_TICKS: u32 = 34;
const KO_TICKS: u32 = 84;
const OUT_TICKS: u32 = 66;
const SPAWN_TICKS: u32 = 46;
const SPAWN_GUARD: u16 = 100;
/// Knockback above this throws the target off their feet.
const LAUNCH: f32 = 9.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    First,
    Second,
}
impl Side {
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    First,
    Second,
    Draw,
}
impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::First => "first",
            Outcome::Second => "second",
            Outcome::Draw => "draw",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Swing { who: usize, heavy: bool, step: u8 },
    Hit { attacker: usize, target: usize, heavy: bool, step: u8, blocked: bool, at: Vec2, power: f32, launched: bool },
    Dodge { who: usize },
    Land { who: usize, at: Vec2 },
    RingOut { who: usize, at: Vec2, last: bool },
    Ko { who: usize, at: Vec2, last: bool },
    Respawn { who: usize, at: Vec2 },
    TimeUp,
    SuddenDeath,
    Finished(Outcome),
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub pos: Vec2,
    pub vel: Vec2,
    pub y: f32,
    pub vy: f32,
    pub facing: Vec2,
    pub act: Act,
    /// Ticks spent in `act`.
    pub t: u32,
    pub hp: i32,
    pub stocks: u8,
    pub guard: u16,
    hit_done: bool,
    buf_light: u8,
    buf_heavy: u8,
    buf_dodge: u8,
    dodge_dir: Vec2,
    dodge_cool: u16,
    spawn: Vec2,
    /// Last tick's controls, to tell a fresh direction press from a held one.
    last: Controls,
}

impl Fighter {
    fn new(spawn: Vec2, facing: Vec2) -> Self {
        Self {
            pos: spawn,
            vel: Vec2::ZERO,
            y: 0.,
            vy: 0.,
            facing,
            act: Act::Idle,
            t: 0,
            hp: MAX_HP,
            stocks: STOCKS,
            guard: 0,
            hit_done: false,
            buf_light: 0,
            buf_heavy: 0,
            buf_dodge: 0,
            dodge_dir: Vec2::ZERO,
            dodge_cool: 0,
            spawn,
            last: Controls::default(),
        }
    }
    fn set(&mut self, act: Act) {
        self.act = act;
        self.t = 0;
        self.hit_done = false;
    }
    /// Free to start something new.
    pub fn actionable(&self) -> bool {
        matches!(self.act, Act::Idle | Act::Walk | Act::Block)
    }
    pub fn grounded(&self) -> bool {
        self.y <= 0. && !matches!(self.act, Act::Falling | Act::Out)
    }
    pub fn gone(&self) -> bool {
        matches!(self.act, Act::Out)
    }
    fn attack(&self) -> Option<(&'static Move, bool, u8)> {
        match self.act {
            Act::Light(step) => Some((&LIGHTS[step as usize], false, step)),
            Act::Heavy => Some((&HEAVY, true, 0)),
            _ => None,
        }
    }
    /// Can be struck right now.
    fn hittable(&self) -> bool {
        if self.guard > 0 {
            return false;
        }
        match self.act {
            Act::Dodge => !(2..15).contains(&self.t),
            Act::Launched | Act::Down | Act::GetUp | Act::Falling | Act::Ko | Act::Out | Act::Spawn | Act::Victory => false,
            _ => true,
        }
    }
    /// How far into an attack's wind-up, if winding up: used by the CPU to react.
    pub fn winding_up(&self) -> Option<(bool, u32)> {
        self.attack().filter(|(m, ..)| self.t < m.startup as u32).map(|(_, heavy, _)| (heavy, self.t))
    }
}

/// xorshift64*: tiny, fast and identical on every platform.
#[derive(Clone, Debug)]
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut s = seed ^ 0x9E37_79B9_7F4A_7C15;
        if s == 0 {
            s = 1;
        }
        let mut r = Rng(s);
        for _ in 0..4 {
            r.next();
        }
        r
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in [0, 1).
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: u32, hi: u32) -> u32 {
        lo + (self.next() % (hi - lo + 1) as u64) as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Fight,
    Over,
}

#[derive(Clone, Debug)]
pub struct Bout {
    pub tick: u32,
    pub fighters: [Fighter; 2],
    pub cpu: [Option<Brain>; 2],
    pub rng: Rng,
    pub hitstop: u16,
    pub clock: u32,
    pub sudden_death: bool,
    pub phase: Phase,
    pub outcome: Option<Outcome>,
    /// Ticks since the bout ended.
    pub after: u32,
    pub events: Vec<Event>,
}

impl Bout {
    pub fn new(seed: u64, cpu: [bool; 2]) -> Self {
        let mut rng = Rng::new(seed);
        let brain = |on: bool, rng: &mut Rng| on.then(|| Brain::new(rng));
        let cpu = [brain(cpu[0], &mut rng), brain(cpu[1], &mut rng)];
        Self {
            tick: 0,
            fighters: [
                Fighter::new(Vec2::new(-2.6, 0.), Vec2::X),
                Fighter::new(Vec2::new(2.6, 0.), Vec2::NEG_X),
            ],
            cpu,
            rng,
            hitstop: 0,
            clock: ROUND_TICKS,
            sudden_death: false,
            phase: Phase::Fight,
            outcome: None,
            after: 0,
            events: Vec::new(),
        }
    }

    pub fn seconds_left(&self) -> u32 {
        self.clock.div_ceil(60)
    }

    /// One tick. `pads` are the human controls; a CPU side ignores its entry.
    pub fn step(&mut self, pads: [Controls; 2]) {
        self.tick += 1;
        if self.hitstop > 0 {
            self.hitstop -= 1;
            return;
        }
        if self.phase == Phase::Over {
            self.after += 1;
        }
        let mut controls = pads;
        for i in 0..2 {
            if let Some(mut brain) = self.cpu[i].take() {
                controls[i] = brain.think(self, i);
                self.cpu[i] = Some(brain);
            }
            if self.phase == Phase::Over {
                controls[i] = Controls::default();
            }
        }
        if self.phase == Phase::Fight && !self.sudden_death {
            self.clock = self.clock.saturating_sub(1);
            if self.clock == 0 {
                self.time_up();
            }
        }
        for i in 0..2 {
            self.update_fighter(i, controls[i]);
        }
        self.resolve_hits();
        for i in 0..2 {
            self.physics(i);
        }
        self.separate();
        self.losses();
        if self.phase == Phase::Over {
            self.celebrate();
        }
    }

    fn time_up(&mut self) {
        self.events.push(Event::TimeUp);
        let [a, b] = [self.fighters[0].stocks, self.fighters[1].stocks];
        if a != b {
            let loser = if a < b { 0 } else { 1 };
            self.fighters[loser].stocks = 0;
            self.finish();
        } else {
            self.sudden_death = true;
            self.events.push(Event::SuddenDeath);
            for f in &mut self.fighters {
                f.stocks = 1;
                if !f.gone() {
                    f.hp = 1;
                }
            }
        }
    }

    fn update_fighter(&mut self, i: usize, c: Controls) {
        let other = self.fighters[1 - i].pos;
        let f = &mut self.fighters[i];
        f.t += 1;
        f.guard = f.guard.saturating_sub(1);
        f.dodge_cool = f.dodge_cool.saturating_sub(1);
        // Remember presses for a few ticks so a button hit a moment early still counts.
        let fresh_dir = c.stick.length_squared() > 0.25 && f.last.stick.length_squared() <= 0.25;
        f.buf_light = if c.light { BUFFER } else { f.buf_light.saturating_sub(1) };
        f.buf_heavy = if c.heavy { BUFFER } else { f.buf_heavy.saturating_sub(1) };
        let dodge_now = c.dodge || (c.block && fresh_dir);
        f.buf_dodge = if dodge_now { BUFFER } else { f.buf_dodge.saturating_sub(1) };
        if dodge_now {
            f.dodge_dir = world_dir(c.stick);
        }
        f.last = c;

        let toward = (other - f.pos).normalize_or(f.facing);
        let turn = |f: &mut Fighter, rate: f32| {
            f.facing = (f.facing + (toward - f.facing) * rate).normalize_or(toward);
        };

        // String the next punch on during the late part of a light attack.
        if let Act::Light(step) = f.act {
            let m = &LIGHTS[step as usize];
            let open = f.t >= (m.startup + m.active) as u32;
            if open && f.buf_light > 0 && step < 2 {
                f.buf_light = 0;
                f.set(Act::Light(step + 1));
                self.events.push(Event::Swing { who: i, heavy: false, step: step + 1 });
                return;
            }
            if open && f.buf_heavy > 0 && step >= 1 {
                f.buf_heavy = 0;
                f.set(Act::Heavy);
                self.events.push(Event::Swing { who: i, heavy: true, step: 0 });
                return;
            }
        }

        if f.actionable() {
            turn(f, 0.3);
            if f.buf_dodge > 0 && f.dodge_cool == 0 {
                f.buf_dodge = 0;
                let away = -toward;
                f.dodge_dir = if f.dodge_dir.length_squared() > 0.1 { f.dodge_dir } else { away };
                f.set(Act::Dodge);
                self.events.push(Event::Dodge { who: i });
                return;
            }
            if f.buf_heavy > 0 {
                f.buf_heavy = 0;
                f.set(Act::Heavy);
                self.events.push(Event::Swing { who: i, heavy: true, step: 0 });
                return;
            }
            if f.buf_light > 0 {
                f.buf_light = 0;
                f.set(Act::Light(0));
                self.events.push(Event::Swing { who: i, heavy: false, step: 0 });
                return;
            }
            if c.block {
                if f.act != Act::Block {
                    f.set(Act::Block);
                }
                f.vel *= 0.7;
                return;
            }
            let dir = world_dir(c.stick);
            if dir.length_squared() > 0.01 {
                if f.act != Act::Walk {
                    f.set(Act::Walk);
                }
                let speed = WALK * c.stick.length().min(1.);
                f.vel = f.vel * 0.6 + dir * speed * 0.4;
            } else {
                if f.act != Act::Idle {
                    f.set(Act::Idle);
                }
                f.vel *= 0.6;
            }
            return;
        }

        match f.act {
            Act::Light(_) | Act::Heavy => {
                let (m, ..) = f.attack().expect("an attack");
                if f.t < m.startup as u32 {
                    turn(f, 0.12);
                    let lunge = f.facing * m.lunge;
                    f.vel = f.vel * 0.5 + lunge * 0.5;
                } else {
                    f.vel *= 0.7;
                }
                if f.t >= m.total as u32 {
                    f.set(Act::Idle);
                }
            }
            Act::Dodge => {
                let speed = if f.t < 9 {
                    9.5
                } else if f.t < 15 {
                    3.
                } else {
                    0.
                };
                f.vel = f.dodge_dir * speed;
                if f.t >= DODGE_TICKS {
                    f.dodge_cool = DODGE_COOLDOWN;
                    f.set(Act::Idle);
                }
            }
            Act::BlockStun(n) | Act::Stun(n) => {
                turn(f, 0.08);
                if f.t >= n as u32 {
                    f.set(Act::Idle);
                }
            }
            Act::Down => {
                if f.t >= DOWN_TICKS {
                    f.set(Act::GetUp);
                }
            }
            Act::GetUp => {
                if f.t >= GETUP_TICKS {
                    f.guard = 20;
                    f.set(Act::Idle);
                }
            }
            Act::Ko => {
                if f.t >= KO_TICKS {
                    f.set(Act::Out);
                }
            }
            Act::Out => {
                if f.stocks > 0 && f.t >= OUT_TICKS {
                    // Drop back in on the side further from the opponent.
                    let a = Vec2::new(-2.8, 0.);
                    let b = Vec2::new(2.8, 0.);
                    let spot = if a.distance_squared(other) > b.distance_squared(other) { a } else { b };
                    f.pos = spot;
                    f.spawn = spot;
                    f.vel = Vec2::ZERO;
                    f.y = 0.;
                    f.vy = 0.;
                    f.hp = if self.sudden_death { 1 } else { MAX_HP };
                    f.facing = (other - spot).normalize_or(Vec2::X);
                    f.guard = SPAWN_GUARD;
                    f.set(Act::Spawn);
                    self.events.push(Event::Respawn { who: i, at: spot });
                }
            }
            Act::Spawn => {
                if f.t >= SPAWN_TICKS {
                    f.set(Act::Idle);
                }
            }
            _ => {}
        }
    }

    fn resolve_hits(&mut self) {
        let mut hits = Vec::new();
        for i in 0..2 {
            let a = &self.fighters[i];
            let b = &self.fighters[1 - i];
            let Some((m, heavy, step)) = a.attack() else { continue };
            let active = a.t >= m.startup as u32 && a.t < (m.startup + m.active) as u32;
            if !active || a.hit_done || !b.hittable() {
                continue;
            }
            let offset = b.pos - a.pos;
            let dist = offset.length();
            let dir = offset.normalize_or(a.facing);
            if dist > m.reach || a.facing.dot(dir) < 0.3 {
                continue;
            }
            hits.push((i, m, heavy, step, dir));
        }
        for (i, m, heavy, step, dir) in hits {
            self.fighters[i].hit_done = true;
            let attacker_pos = self.fighters[i].pos;
            let b = &mut self.fighters[1 - i];
            let blocking = matches!(b.act, Act::Block | Act::BlockStun(_)) && b.facing.dot(-dir) > 0.2;
            let missing = (MAX_HP - b.hp).max(0) as f32;
            let at = (attacker_pos + b.pos) * 0.5;
            if blocking {
                b.hp -= if heavy { 3 } else { 1 };
                b.vel = dir * m.knock * 0.45;
                let n = if heavy { 20 } else { 11 };
                b.set(Act::BlockStun(n));
                self.hitstop = self.hitstop.max(if heavy { 5 } else { 2 });
                self.events.push(Event::Hit { attacker: i, target: 1 - i, heavy, step, blocked: true, at, power: 0.3, launched: false });
            } else {
                b.hp -= m.damage;
                let knock = m.knock * (1. + missing / 52.);
                b.vel = dir * knock;
                let launched = knock >= LAUNCH || b.hp <= 0;
                if launched {
                    b.vy = 4.2 + knock * 0.12;
                    b.y = 0.01;
                    b.set(Act::Launched);
                } else {
                    let stun = m.stun + (missing / 12.) as u16;
                    b.set(Act::Stun(stun));
                }
                b.facing = -dir;
                let power = (knock / 14.).min(1.);
                self.hitstop = self.hitstop.max(m.hitstop + if launched { 4 } else { 0 });
                self.events.push(Event::Hit { attacker: i, target: 1 - i, heavy, step, blocked: false, at, power, launched });
            }
        }
    }

    fn physics(&mut self, i: usize) {
        let f = &mut self.fighters[i];
        if f.act == Act::Out {
            return;
        }
        let voluntary = matches!(f.act, Act::Walk | Act::Dodge | Act::Light(_) | Act::Heavy | Act::Idle | Act::Block);
        let airborne = f.y > 0. || matches!(f.act, Act::Falling);
        f.pos += f.vel * DT;
        if voluntary && f.pos.length() > WALK_RIM {
            f.pos = f.pos.normalize() * WALK_RIM;
        }
        if airborne {
            f.vy -= GRAVITY * DT;
            f.y += f.vy * DT;
            f.vel *= 0.985;
            let over = f.pos.length() > RADIUS;
            if f.y <= 0. && !over && f.act != Act::Falling {
                f.y = 0.;
                f.vy = 0.;
                self.events.push(Event::Land { who: i, at: f.pos });
                if f.hp <= 0 {
                    // Already counted as a KO; stays down until gone.
                } else if f.act == Act::Launched {
                    f.set(Act::Down);
                }
            }
        } else {
            let grip = match f.act {
                Act::Stun(_) | Act::BlockStun(_) => 0.875,
                Act::Down | Act::Ko => 0.8,
                _ => 1.,
            };
            if grip < 1. {
                f.vel *= grip;
            }
        }
        // Over the rim with nothing underneath.
        if f.pos.length() > RADIUS && f.y <= 0.05 && f.act != Act::Falling {
            let last = f.stocks <= 1;
            // A fighter whose health already ran out lost this stock to the KO.
            if f.hp > 0 {
                f.stocks = f.stocks.saturating_sub(1);
            }
            f.vy = f.vy.min(0.5);
            f.set(Act::Falling);
            self.events.push(Event::RingOut { who: i, at: f.pos, last });
        }
        if f.act == Act::Falling && f.y < FALL_DEPTH {
            f.set(Act::Out);
        }
    }

    fn separate(&mut self) {
        let [a, b] = &mut self.fighters;
        if a.gone() || b.gone() || !a.grounded() || !b.grounded() {
            return;
        }
        if matches!(a.act, Act::Down | Act::Ko) || matches!(b.act, Act::Down | Act::Ko) {
            return;
        }
        let d = b.pos - a.pos;
        let len = d.length();
        if len < BODY {
            let n = d.normalize_or(Vec2::X);
            let push = (BODY - len) * 0.5;
            a.pos -= n * push;
            b.pos += n * push;
        }
    }

    fn losses(&mut self) {
        let mut ended = false;
        for i in 0..2 {
            let f = &mut self.fighters[i];
            if f.hp <= 0 && !matches!(f.act, Act::Ko | Act::Falling | Act::Out) && f.act != Act::Launched {
                f.set(Act::Ko);
            }
            if f.hp <= 0 && f.act == Act::Launched && f.y <= 0. {
                f.set(Act::Ko);
            }
        }
        // Health gone: the stock is lost on the tick of the hit.
        for i in 0..2 {
            let f = &mut self.fighters[i];
            if f.hp <= 0 && f.hp > -1000 {
                let last = f.stocks <= 1;
                f.stocks = f.stocks.saturating_sub(1);
                f.hp = -1000; // counted
                let at = f.pos;
                self.events.push(Event::Ko { who: i, at, last });
            }
        }
        if self.phase == Phase::Fight && self.fighters.iter().any(|f| f.stocks == 0) {
            ended = true;
        }
        if ended {
            self.finish();
        }
    }

    fn finish(&mut self) {
        if self.phase == Phase::Over {
            return;
        }
        let [a, b] = [self.fighters[0].stocks, self.fighters[1].stocks];
        let outcome = match (a, b) {
            (0, 0) => Outcome::Draw,
            (_, 0) => Outcome::First,
            _ => Outcome::Second,
        };
        self.phase = Phase::Over;
        self.outcome = Some(outcome);
        self.events.push(Event::Finished(outcome));
    }

    fn celebrate(&mut self) {
        let winner = match self.outcome {
            Some(Outcome::First) => 0,
            Some(Outcome::Second) => 1,
            _ => return,
        };
        let f = &mut self.fighters[winner];
        if self.after > 50 && f.actionable() {
            f.set(Act::Victory);
            f.vel = Vec2::ZERO;
        }
    }

    /// Health shown on the HUD: 0..=100, and 0 while out.
    pub fn health(&self, i: usize) -> i32 {
        let f = &self.fighters[i];
        if matches!(f.act, Act::Falling | Act::Out) {
            return 0;
        }
        f.hp.clamp(0, MAX_HP)
    }
}

/// Screen stick to ground direction: up on screen is away from the camera (-z).
pub fn world_dir(stick: Vec2) -> Vec2 {
    let d = Vec2::new(stick.x, -stick.y);
    if d.length_squared() > 1. { d.normalize() } else { d }
}
fn screen(dir: Vec2) -> Vec2 {
    Vec2::new(dir.x, -dir.y)
}

/// The CPU: a small set of habits, chosen with the bout's seeded generator.
#[derive(Clone, Debug)]
pub struct Brain {
    plan: Plan,
    until: u32,
    /// How likely it reads an incoming attack (0..1).
    read: f32,
    aggression: f32,
    reacted_to: u32,
    strafe: f32,
    presses: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plan {
    Approach,
    String(u8),
    Heavy,
    Guard,
    Back,
    Circle,
}

impl Brain {
    fn new(rng: &mut Rng) -> Self {
        Self {
            plan: Plan::Approach,
            until: 0,
            read: 0.42 + rng.f() * 0.12,
            aggression: 0.6 + rng.f() * 0.2,
            reacted_to: 0,
            strafe: if rng.f() < 0.5 { 1. } else { -1. },
            presses: 0,
        }
    }

    fn think(&mut self, bout: &mut Bout, i: usize) -> Controls {
        let me = &bout.fighters[i];
        let foe = &bout.fighters[1 - i];
        let mut c = Controls::default();
        if bout.phase == Phase::Over || me.gone() || foe.gone() || foe.hp <= 0 {
            // Nothing to fight: drift back toward the middle.
            if !me.gone() && me.pos.length() > 2. {
                c.stick = screen(-me.pos.normalize()) * 0.6;
            }
            return c;
        }
        let offset = foe.pos - me.pos;
        let dist = offset.length();
        let toward = offset.normalize_or(Vec2::X);
        let rng = &mut bout.rng;

        // React to a wind-up in reach: guard or step away, sometimes.
        if let Some((heavy, t)) = foe.winding_up()
            && dist < 2.4
            && t >= 3
            && bout.tick.wrapping_sub(self.reacted_to) > 20
        {
            self.reacted_to = bout.tick;
            let r = rng.f();
            if r < self.read {
                self.plan = Plan::Guard;
                self.until = bout.tick + if heavy { 26 } else { 14 };
            } else if r < self.read + 0.12 && me.actionable() {
                c.dodge = true;
                let side = Vec2::new(-toward.y, toward.x) * self.strafe;
                let back = -toward;
                let edge = me.pos.length() > RADIUS - 2.;
                let dir = if edge { (side - me.pos.normalize() * 0.6).normalize_or(side) } else { (back + side * 0.6).normalize_or(back) };
                c.stick = screen(dir);
                return c;
            }
        }

        if bout.tick >= self.until && me.actionable() {
            // Pick the next habit.
            let near_edge = me.pos.length() > RADIUS - 1.8;
            let foe_edge = foe.pos.length() > RADIUS - 2.2;
            let r = rng.f();
            self.plan = if near_edge && r < 0.7 {
                Plan::Circle
            } else if dist > 1.6 {
                if r < 0.15 { Plan::Back } else { Plan::Approach }
            } else if r < self.aggression * if foe_edge { 0.55 } else { 0.68 } {
                Plan::String(1 + rng.range(0, 2) as u8)
            } else if r < self.aggression + 0.12 {
                Plan::Heavy
            } else if r < self.aggression + 0.24 {
                Plan::Guard
            } else {
                Plan::Back
            };
            self.presses = 0;
            self.until = bout.tick
                + match self.plan {
                    Plan::Approach => rng.range(14, 34),
                    Plan::String(_) => 46,
                    Plan::Heavy => 44,
                    Plan::Guard => rng.range(10, 26),
                    Plan::Back => rng.range(10, 24),
                    Plan::Circle => rng.range(16, 30),
                };
            if rng.f() < 0.2 {
                self.strafe = -self.strafe;
            }
        }

        let side = Vec2::new(-toward.y, toward.x) * self.strafe;
        match self.plan {
            Plan::Approach => {
                let d = (toward + side * 0.25).normalize_or(toward);
                c.stick = screen(d);
                if dist < 1.35 {
                    self.until = bout.tick; // close enough: choose again
                }
            }
            Plan::Circle => {
                let inward = -me.pos.normalize_or(Vec2::X);
                c.stick = screen((inward + side * 0.8).normalize_or(inward));
            }
            Plan::Back => {
                let mut d = -toward + side * 0.5;
                if me.pos.length() > RADIUS - 2.5 {
                    d += -me.pos.normalize_or(Vec2::X) * 1.2;
                }
                c.stick = screen(d.normalize_or(-toward));
            }
            Plan::Guard => {
                c.block = true;
            }
            Plan::String(n) => {
                if dist > 1.5 && me.actionable() {
                    c.stick = screen(toward);
                } else {
                    let window = match me.act {
                        Act::Light(step) => {
                            let m = &LIGHTS[step as usize];
                            me.t + 1 >= (m.startup + m.active) as u32 && self.presses == step + 1 && self.presses < n
                        }
                        _ => me.actionable() && self.presses == 0,
                    };
                    if window {
                        c.light = true;
                        self.presses += 1;
                    }
                    if n >= 3 && matches!(me.act, Act::Light(1)) && rng.f() < 0.25 {
                        c.heavy = true;
                    }
                }
                if self.presses >= n && me.actionable() {
                    self.until = bout.tick;
                }
            }
            Plan::Heavy => {
                if dist > 1.7 && me.actionable() {
                    c.stick = screen(toward);
                } else if me.actionable() && self.presses == 0 {
                    c.heavy = true;
                    self.presses = 1;
                } else if self.presses > 0 && me.actionable() {
                    self.until = bout.tick;
                }
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(seed: u64, max_seconds: u32) -> (Option<Outcome>, u32, [u8; 2]) {
        let mut bout = Bout::new(seed, [true, true]);
        for _ in 0..max_seconds * 60 {
            bout.step([Controls::default(); 2]);
            if bout.phase == Phase::Over {
                break;
            }
        }
        (bout.outcome, bout.tick, [bout.fighters[0].stocks, bout.fighters[1].stocks])
    }

    #[test]
    #[ignore]
    fn demo_report() {
        let (outcome, ticks, stocks) = run(crate::DEMO_SEED, 300);
        println!("demo seed {}: {outcome:?} {stocks:?} {:.1}s", crate::DEMO_SEED, ticks as f32 / 60.);
    }

    #[test]
    fn same_seed_same_bout() {
        assert_eq!(run(42, 200), run(42, 200));
    }

    #[test]
    fn every_finish_obeys_the_contract() {
        for seed in 0..200 {
            let (outcome, _, stocks) = run(seed, 300);
            let outcome = outcome.expect("a bout always ends: the clock forces it");
            assert!(stocks.contains(&0), "seed {seed}: {stocks:?}");
            match outcome {
                Outcome::First => assert!(stocks[0] > 0 && stocks[1] == 0),
                Outcome::Second => assert!(stocks[1] > 0 && stocks[0] == 0),
                Outcome::Draw => assert_eq!(stocks, [0, 0]),
            }
        }
    }

    #[test]
    fn demo_seed_is_decisive_and_short() {
        let (outcome, ticks, stocks) = run(crate::DEMO_SEED, 300);
        let seconds = ticks as f32 / 60.;
        assert!(matches!(outcome, Some(Outcome::First | Outcome::Second)));
        assert!(stocks == [1, 0] || stocks == [0, 1], "{stocks:?}");
        assert!((30. ..=60.).contains(&seconds), "{seconds}");
    }

    /// `cargo test survey -- --ignored --nocapture` prints how CPU bouts go, to pick a demo seed.
    #[test]
    #[ignore]
    fn survey() {
        let mut lengths = Vec::new();
        for seed in 0..300 {
            let (outcome, ticks, stocks) = run(seed, 300);
            let s = ticks as f32 / 60.;
            lengths.push(s);
            if (stocks == [1, 0] || stocks == [0, 1]) && (36. ..=50.).contains(&s) {
                println!("seed {seed}: {outcome:?} {stocks:?} {s:.1}s");
            }
        }
        lengths.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("median {:.1}s, p10 {:.1}s, p90 {:.1}s", lengths[150], lengths[30], lengths[270]);
    }
}
