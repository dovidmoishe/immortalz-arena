//! Impact sparks, shock rings, light pillars for ring-outs and respawns, rock debris
//! (avian3d rigid bodies), and camera shake, all driven by the simulation's events.
use crate::camera::Shake;
use crate::fighters::LOOKS;
use crate::flow::Match;
use crate::sim::Event;
use avian3d::prelude::*;
use bevy::{light::NotShadowCaster, prelude::*};

#[derive(Component)]
struct Spark {
    vel: Vec3,
    life: f32,
    max: f32,
}
#[derive(Component)]
struct Ring {
    life: f32,
    max: f32,
    size: f32,
    color: LinearRgba,
    flat: bool,
}
#[derive(Component)]
struct Pillar {
    life: f32,
    max: f32,
    color: LinearRgba,
}
#[derive(Component)]
struct Debris {
    life: f32,
}

#[derive(Resource)]
struct Kit {
    spark: Handle<Mesh>,
    ring: Handle<Mesh>,
    pillar: Handle<Mesh>,
    rock: Handle<Mesh>,
    rock_mat: Handle<StandardMaterial>,
    spark_mats: [Handle<StandardMaterial>; 3],
}

/// The flash a big hit leaves on the screen, read by the HUD.
#[derive(Resource, Default)]
pub struct Flash {
    pub amount: f32,
    pub color: Color,
}

pub struct VfxPlugin;
impl Plugin for VfxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Flash>()
            .add_systems(Startup, setup)
            .add_systems(Update, (react, sparks, rings, pillars, debris).chain().after(crate::flow::FlowSystems));
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let glow = |c: LinearRgba| StandardMaterial { base_color: Color::LinearRgba(c), unlit: true, ..default() };
    commands.insert_resource(Kit {
        spark: meshes.add(Cuboid::new(0.025, 0.025, 0.32)),
        ring: meshes.add(Torus::new(0.9, 1.0).mesh().major_resolution(48).minor_resolution(4)),
        pillar: meshes.add(Cylinder::new(0.7, 30.).mesh().resolution(24)),
        rock: meshes.add(Cuboid::new(0.32, 0.22, 0.28)),
        rock_mat: materials.add(StandardMaterial { base_color: Color::srgb(0.16, 0.13, 0.14), perceptual_roughness: 0.9, ..default() }),
        spark_mats: [
            materials.add(glow(LOOKS[0].glow * 1.6)),
            materials.add(glow(LOOKS[1].glow * 1.6)),
            materials.add(glow(LinearRgba::rgb(5., 5.5, 7.))),
        ],
    });
}

#[expect(clippy::too_many_arguments, reason = "one dispatcher for every effect")]
fn react(
    mut commands: Commands,
    game: Res<Match>,
    kit: Res<Kit>,
    mut shake: ResMut<Shake>,
    mut flash: ResMut<Flash>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut seed: Local<u32>,
) {
    if *seed == 0 {
        *seed = 0x2545_F491;
    }
    let mut rnd = || {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        (*seed % 100_000) as f32 / 100_000.
    };
    let mut ring = |commands: &mut Commands, at: Vec3, color: LinearRgba, size: f32, max: f32, flat: bool| {
        let mat = materials.add(StandardMaterial { base_color: Color::LinearRgba(color), unlit: true, alpha_mode: AlphaMode::Add, ..default() });
        commands.spawn((
            Ring { life: max, max, size, color, flat },
            Mesh3d(kit.ring.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(at).with_scale(Vec3::splat(0.1)),
            NotShadowCaster,
        ));
    };
    let mut pillars = Vec::new();
    for event in &game.feed {
        match event {
            Event::Hit { attacker, heavy, blocked, at, power, launched, .. } => {
                let target = &game.bout.fighters[1 - attacker];
                let toward = Vec3::new(target.pos.x - at.x, 0., target.pos.y - at.y).normalize_or(Vec3::X);
                let p = Vec3::new(at.x, if *heavy { 1.15 } else { 1.35 }, at.y) + toward * 0.15;
                let (mat, color) = if *blocked {
                    (kit.spark_mats[2].clone(), LinearRgba::rgb(2.5, 3., 4.5))
                } else {
                    (kit.spark_mats[*attacker].clone(), LOOKS[*attacker].glow)
                };
                let n = if *blocked { 8 } else if *heavy { 26 } else { 12 };
                for _ in 0..n {
                    let dir = (toward * 1.2 + Vec3::new(rnd() - 0.5, rnd() * 1.2 - 0.3, rnd() - 0.5) * 2.).normalize_or(Vec3::Y);
                    let speed = 4. + rnd() * if *heavy { 10. } else { 6. };
                    let max = 0.18 + rnd() * 0.25;
                    commands.spawn((
                        Spark { vel: dir * speed, life: max, max },
                        Mesh3d(kit.spark.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_translation(p).looking_to(dir, Vec3::Y),
                        NotShadowCaster,
                    ));
                }
                ring(&mut commands, p, color * 0.8, if *heavy { 1.7 } else { 0.9 }, if *heavy { 0.32 } else { 0.2 }, false);
                if *heavy && !*blocked {
                    ring(&mut commands, p, color * 0.4, 2.8, 0.45, false);
                }
                shake.add(if *blocked { 0.12 } else if *heavy { 0.45 + power * 0.3 } else { 0.16 + power * 0.1 });
                if *heavy && !*blocked || *launched {
                    flash.amount = flash.amount.max(0.22 + power * 0.18);
                    flash.color = Color::srgb(1., 0.93, 0.85);
                }
            }
            Event::RingOut { who, at, last } => {
                let p = Vec3::new(at.x, -0.5, at.y);
                pillars.push((p, LOOKS[*who].glow * 0.5, 1.4));
                shake.add(if *last { 0.8 } else { 0.55 });
                flash.amount = flash.amount.max(if *last { 0.5 } else { 0.3 });
                flash.color = LOOKS[1 - *who].color;
                for _ in 0..7 {
                    let v = Vec3::new(rnd() - 0.5, rnd() * 0.5, rnd() - 0.5) * 4. + Vec3::new(at.x, 0., at.y).normalize_or(Vec3::X) * 2.;
                    commands.spawn((
                        Debris { life: 3.5 },
                        RigidBody::Dynamic,
                        Collider::cuboid(0.32, 0.22, 0.28),
                        LinearVelocity(v),
                        AngularVelocity(Vec3::new(rnd() * 8., rnd() * 8., rnd() * 8.)),
                        Mesh3d(kit.rock.clone()),
                        MeshMaterial3d(kit.rock_mat.clone()),
                        Transform::from_xyz(at.x * 0.97, 0.15, at.y * 0.97).with_scale(Vec3::splat(0.6 + rnd() * 0.8)),
                    ));
                }
            }
            Event::Ko { who, at, last } => {
                let p = Vec3::new(at.x, 0.9, at.y);
                ring(&mut commands, p, LOOKS[1 - *who].glow, 3.4, 0.6, false);
                ring(&mut commands, Vec3::new(at.x, 0.05, at.y), LOOKS[1 - *who].glow * 0.6, 4.5, 0.8, true);
                shake.add(if *last { 0.9 } else { 0.6 });
                flash.amount = flash.amount.max(0.55);
                flash.color = Color::WHITE;
            }
            Event::Land { at, .. } => {
                ring(&mut commands, Vec3::new(at.x, 0.06, at.y), LinearRgba::rgb(0.9, 0.6, 0.45), 1.3, 0.35, true);
                shake.add(0.12);
            }
            Event::Respawn { who, at } => {
                pillars.push((Vec3::new(at.x, 0., at.y), LOOKS[*who].glow * 0.45, 1.1));
                ring(&mut commands, Vec3::new(at.x, 0.06, at.y), LOOKS[*who].glow, 2.0, 0.6, true);
            }
            Event::Dodge { who } => {
                let f = &game.bout.fighters[*who];
                ring(&mut commands, Vec3::new(f.pos.x, 0.06, f.pos.y), LinearRgba::rgb(0.6, 0.6, 0.8), 0.8, 0.25, true);
            }
            _ => {}
        }
    }
    for (p, color, max) in pillars {
        let mat = materials.add(StandardMaterial { base_color: Color::LinearRgba(color), unlit: true, alpha_mode: AlphaMode::Add, ..default() });
        commands.spawn((
            Pillar { life: max, max, color },
            Mesh3d(kit.pillar.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(p + Vec3::Y * 15.),
            NotShadowCaster,
        ));
    }
}

fn sparks(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Spark, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut s, mut t) in &mut q {
        s.life -= dt;
        if s.life <= 0. {
            commands.entity(e).despawn();
            continue;
        }
        s.vel.y -= 9. * dt;
        s.vel *= 1. - 3. * dt;
        t.translation += s.vel * dt;
        if s.vel.length_squared() > 0.01 {
            t.look_to(s.vel, Vec3::Y);
        }
        let k = s.life / s.max;
        t.scale = Vec3::new(1., 1., 0.3 + k * 1.2 * (s.vel.length() / 6.).min(1.5));
    }
}

fn rings(
    mut commands: Commands,
    time: Res<Time>,
    camera: Single<&Transform, (With<Camera3d>, Without<Ring>)>,
    mut q: Query<(Entity, &mut Ring, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs();
    for (e, mut r, mut t, mat) in &mut q {
        r.life -= dt;
        if r.life <= 0. {
            commands.entity(e).despawn();
            continue;
        }
        let k = 1. - r.life / r.max;
        let grow = 1. - (1. - k) * (1. - k);
        let s = 0.15 + r.size * grow;
        if r.flat {
            t.rotation = Quat::IDENTITY;
            t.scale = Vec3::new(s, 0.4, s);
        } else {
            let to_cam = (camera.translation - t.translation).normalize_or(Vec3::Z);
            t.rotation = Quat::from_rotation_arc(Vec3::Y, to_cam);
            t.scale = Vec3::new(s, 0.5, s);
        }
        if let Some(mut m) = materials.get_mut(&mat.0) {
            m.base_color = Color::LinearRgba(r.color * (1. - k).powf(1.5));
        }
    }
}

fn pillars(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut Pillar, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs();
    for (e, mut p, mut t, mat) in &mut q {
        p.life -= dt;
        if p.life <= 0. {
            commands.entity(e).despawn();
            continue;
        }
        let k = 1. - p.life / p.max;
        let w = if k < 0.12 { k / 0.12 } else { 1. - (k - 0.12) / 0.88 };
        t.scale = Vec3::new(0.3 + w * 1.1, 1., 0.3 + w * 1.1);
        if let Some(mut m) = materials.get_mut(&mat.0) {
            m.base_color = Color::LinearRgba(p.color * w.max(0.));
        }
    }
}

fn debris(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Debris)>) {
    for (e, mut d) in &mut q {
        d.life -= time.delta_secs();
        if d.life <= 0. {
            commands.entity(e).despawn();
        }
    }
}
