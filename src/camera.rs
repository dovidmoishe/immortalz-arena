//! A three-quarter camera that frames both fighters and pulls back as they separate,
//! with shake on impact, a showcase orbit on the title and a close-up on the finish.
use crate::flow::{INTRO, Match, Stage};
use crate::sim::{Act, Outcome, Phase};
use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    pbr::{DistanceFog, FogFalloff},
    post_process::bloom::Bloom,
    prelude::*,
};

#[derive(Resource, Default)]
pub struct Shake {
    /// 0..1; the offset grows with its square.
    pub trauma: f32,
}
impl Shake {
    pub fn add(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).min(1.);
    }
}

#[derive(Resource)]
struct Rig {
    eye: Vec3,
    look: Vec3,
    t: f32,
}

pub const FOG: Color = Color::srgb(0.42, 0.25, 0.36);

pub struct CameraPlugin;
impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shake>()
            .insert_resource(Rig { eye: Vec3::new(0., 8., 22.), look: Vec3::Y, t: 0. })
            .add_systems(Startup, spawn)
            .add_systems(Update, follow.after(crate::flow::FlowSystems));
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 34f32.to_radians(), near: 0.1, far: 1200., ..default() }),
        Tonemapping::TonyMcMapface,
        Bloom { intensity: 0.16, ..Bloom::NATURAL },
        DistanceFog {
            color: FOG,
            directional_light_color: Color::srgba(1.0, 0.62, 0.38, 0.5),
            directional_light_exponent: 18.,
            falloff: FogFalloff::Linear { start: 60., end: 340. },
        },
        Msaa::Sample4,
        Transform::from_xyz(0., 8., 22.).looking_at(Vec3::Y, Vec3::Y),
    ));
}

fn orbit(t: f32) -> (Vec3, Vec3) {
    let a = t * 0.12 + 0.4;
    (Vec3::new(a.sin() * 19., 6.5 + (t * 0.2).sin() * 0.8, a.cos() * 19.), Vec3::new(0., 0.6, 0.))
}

/// The fight framing for the fighters on the stage.
fn framing(game: &Match) -> (Vec3, Vec3) {
    let present: Vec<Vec3> = game
        .bout
        .fighters
        .iter()
        .filter(|f| !matches!(f.act, Act::Out | Act::Falling))
        .map(|f| Vec3::new(f.pos.x, f.y.max(0.), f.pos.y))
        .collect();
    let (center, spread) = match present.as_slice() {
        [a, b] => ((*a + *b) * 0.5, (*a - *b).length()),
        [a] => (a.lerp(Vec3::ZERO, 0.3), 4.),
        _ => (Vec3::ZERO, 5.),
    };
    let dist = (6.6 + spread * 0.95).clamp(8.2, 18.);
    let center = Vec3::new(center.x * 0.95, 0., center.z * 0.85);
    let look = center + Vec3::Y * 1.05;
    let eye = center + Vec3::new(0., dist * 0.2 + 1.25, dist);
    (eye, look)
}

fn follow(
    real: Res<Time<Real>>,
    game: Res<Match>,
    mut rig: ResMut<Rig>,
    mut shake: ResMut<Shake>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
) {
    let dt = real.delta_secs().min(0.1);
    rig.t += dt;
    let (eye, look, rate) = match game.stage {
        Stage::Loading | Stage::Title | Stage::Waiting => {
            let (e, l) = orbit(rig.t);
            (e, l, 3.)
        }
        Stage::Intro => {
            // Sweep from the showcase orbit down to the fighters, then a slow push in.
            let k = (game.stage_t / INTRO).clamp(0., 1.);
            let ease = k * k * (3. - 2. * k);
            let (e0, l0) = orbit(rig.t);
            let (e1, l1) = framing(&game);
            let e1 = e1 + Vec3::new(0., 1.5, 3.) * (1. - ease);
            (e0.lerp(e1, ease), l0.lerp(l1, ease), 6.)
        }
        _ => {
            let (mut e, mut l) = framing(&game);
            if game.bout.phase == Phase::Over {
                // The finish: close on the winner, slowly turning.
                let winner = match game.bout.outcome {
                    Some(Outcome::First) => Some(0),
                    Some(Outcome::Second) => Some(1),
                    _ => None,
                };
                let after = game.over_t + if game.stage == Stage::Finished { 3.2 + game.stage_t } else { 0. };
                if let Some(w) = winner
                    && after > 1.4
                {
                    let f = &game.bout.fighters[w];
                    let p = Vec3::new(f.pos.x, 0., f.pos.y);
                    let a = (after - 1.4) * 0.18;
                    let k = ((after - 1.4) / 1.5).clamp(0., 1.);
                    let close_eye = p + Vec3::new(a.sin() * 5.2, 2.1, a.cos() * 5.2);
                    let close_look = p + Vec3::Y * 1.15;
                    e = e.lerp(close_eye, k);
                    l = l.lerp(close_look, k);
                }
            }
            (e, l, 4.5)
        }
    };
    let k = 1. - (-rate * dt).exp();
    rig.eye = rig.eye.lerp(eye, k);
    rig.look = rig.look.lerp(look, k);
    shake.trauma = (shake.trauma - dt * 1.6).max(0.);
    let amount = shake.trauma * shake.trauma;
    let t = rig.t * 31.;
    let jitter = Vec3::new((t * 1.3).sin() + (t * 2.9).sin() * 0.5, (t * 1.7).cos() + (t * 3.1).sin() * 0.5, (t * 2.3).sin()) * 0.22 * amount;
    **camera = Transform::from_translation(rig.eye + jitter).looking_at(rig.look + jitter * 0.4, Vec3::Y);
}
