//! The floating island, the dusk sky around it, the sea of cloud below, drifting embers,
//! and the light: a low warm sun behind the arena for rim light, a cool fill from the
//! camera side, filmic tonemapping and bloom (`camera.rs`), the approach Ravaging
//! Legacy's atmosphere pass takes.
use crate::flow::Match;
use crate::sim::RADIUS;
use avian3d::prelude::*;
use bevy::{
    asset::RenderAssetUsages,
    light::{CascadeShadowConfigBuilder, NotShadowCaster},
    math::Affine2,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// The Meshy island's stage top sits at 0.294 of its unit height; this scale puts its
/// outer rim at the simulation's ring-out radius.
const ISLAND_SCALE: f32 = 15.;
const ISLAND_TOP: f32 = 0.2935;
pub const SUN_DIR: Vec3 = Vec3::new(-0.55, 0.16, -0.82);

#[derive(Component)]
struct Sky;
#[derive(Component)]
struct SunDisc;
#[derive(Component)]
struct CloudLayer(f32);
#[derive(Component)]
struct Ember {
    vel: Vec3,
    life: f32,
}
#[derive(Resource)]
struct RimGlow(Handle<StandardMaterial>);

pub struct ArenaPlugin;
impl Plugin for ArenaPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(crate::camera::FOG))
            .insert_resource(GlobalAmbientLight { color: Color::srgb(0.72, 0.6, 0.95), brightness: 200., ..default() })
            .add_systems(Startup, build)
            .add_systems(Update, (drift_clouds, embers, sky_follow, rim_pulse));
    }
}

fn build(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    // Light.
    commands.spawn((
        DirectionalLight { color: Color::srgb(1.0, 0.74, 0.52), illuminance: 9_500., shadow_maps_enabled: true, ..default() },
        Transform::from_translation(SUN_DIR * 50. + Vec3::Y * 20.).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { num_cascades: 2, minimum_distance: 0.1, maximum_distance: 38., first_cascade_far_bound: 16., overlap_proportion: 0.2 }
            .build(),
    ));
    commands.spawn((
        DirectionalLight { color: Color::srgb(0.62, 0.72, 1.0), illuminance: 2_400., shadow_maps_enabled: false, ..default() },
        Transform::from_xyz(18., 22., 30.).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // The island.
    let island: Handle<WorldAsset> = assets.load(GltfAssetLabel::Scene(0).from_asset("arena/island.glb"));
    commands.spawn((
        Name::new("Arena island"),
        WorldAssetRoot(island.clone()),
        Transform::from_xyz(0.14, -ISLAND_TOP * ISLAND_SCALE, -0.02).with_scale(Vec3::splat(ISLAND_SCALE)),
    ));
    // Ground for the physics debris.
    commands.spawn((RigidBody::Static, Collider::cylinder(RADIUS - 0.1, 0.4), Transform::from_xyz(0., -0.2, 0.)));

    // The rim: a thin ember line that marks the drop, brighter when someone is near it.
    let rim = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(5.0, 1.6, 0.35),
        unlit: false,
        ..default()
    });
    commands.insert_resource(RimGlow(rim.clone()));
    commands.spawn((
        Mesh3d(meshes.add(Torus::new(RADIUS - 0.42, RADIUS - 0.34).mesh().major_resolution(128).minor_resolution(6))),
        MeshMaterial3d(rim),
        Transform::from_xyz(0., 0.03, 0.).with_scale(Vec3::new(1., 0.25, 1.)),
        NotShadowCaster,
    ));
    let inner = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(1.4, 0.45, 0.12),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Torus::new(2.2, 2.24).mesh().major_resolution(96).minor_resolution(4))),
        MeshMaterial3d(inner),
        Transform::from_xyz(0., 0.02, 0.).with_scale(Vec3::new(1., 0.2, 1.)),
        NotShadowCaster,
    ));

    // Far islands drifting in the haze.
    let far = [
        (Vec3::new(-62., -14., -95.), 1.3, 0.4),
        (Vec3::new(58., -6., -120.), 1.8, 2.1),
        (Vec3::new(105., -22., -40.), 1.1, 1.0),
        (Vec3::new(-120., 4., -30.), 2.2, 2.9),
        (Vec3::new(20., 18., -190.), 2.6, 4.0),
        (Vec3::new(-30., -30., -55.), 0.55, 3.3),
        (Vec3::new(36., -12., -48.), 0.45, 5.1),
    ];
    for (at, scale, yaw) in far {
        commands.spawn((
            WorldAssetRoot(island.clone()),
            Transform::from_translation(at).with_scale(Vec3::splat(ISLAND_SCALE * scale * 0.45)).with_rotation(Quat::from_rotation_y(yaw)),
        ));
    }

    // Sky dome coloured per vertex: no texture to fetch.
    commands.spawn((
        Sky,
        Mesh3d(meshes.add(sky_mesh())),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: false, cull_mode: None, ..default() })),
        Transform::default(),
        NotShadowCaster,
    ));
    commands.spawn((
        SunDisc,
        Mesh3d(meshes.add(Circle::new(14.))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::linear_rgb(12., 6.5, 3.2),
            unlit: true,
            fog_enabled: false,
            ..default()
        })),
        Transform::from_translation(SUN_DIR.normalize() * 600.),
        NotShadowCaster,
    ));

    // A sea of cloud below, two layers sliding past each other.
    let clouds = images.add(cloud_texture(256, 11));
    for (i, (y, alpha, tint)) in [(-34., 0.9, Color::srgba(1.0, 0.72, 0.68, 0.9)), (-22., 0.55, Color::srgba(1.0, 0.8, 0.82, 0.55))].into_iter().enumerate() {
        let _ = alpha;
        commands.spawn((
            CloudLayer(if i == 0 { 0.004 } else { -0.007 }),
            Mesh3d(meshes.add(Plane3d::default().mesh().size(900., 900.))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: tint,
                base_color_texture: Some(clouds.clone()),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                uv_transform: Affine2::from_scale(Vec2::splat(if i == 0 { 5. } else { 3.5 })),
                ..default()
            })),
            Transform::from_xyz(0., y, 0.),
            NotShadowCaster,
        ));
    }

    // Embers rising past the stage.
    let ember_mesh = meshes.add(Sphere::new(0.035).mesh().ico(1).expect("small ico sphere"));
    let ember_mat = materials.add(StandardMaterial { base_color: Color::linear_rgb(7., 2.6, 0.7), unlit: true, ..default() });
    let mut seed = 0x51u32;
    for _ in 0..110 {
        let p = ember_spawn(&mut seed, true);
        commands.spawn((
            Ember { vel: Vec3::ZERO, life: rand(&mut seed) * 6. },
            Mesh3d(ember_mesh.clone()),
            MeshMaterial3d(ember_mat.clone()),
            Transform::from_translation(p),
            NotShadowCaster,
        ));
    }
}

fn rand(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.
}

fn ember_spawn(seed: &mut u32, anywhere: bool) -> Vec3 {
    let a = rand(seed) * std::f32::consts::TAU;
    let r = 4. + rand(seed) * 16.;
    let y = if anywhere { -10. + rand(seed) * 22. } else { -12. + rand(seed) * 4. };
    Vec3::new(a.cos() * r, y, a.sin() * r - 4.)
}

fn embers(time: Res<Time>, mut q: Query<(&mut Ember, &mut Transform)>, mut seed: Local<u32>) {
    if *seed == 0 {
        *seed = 0xBEEF;
    }
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (mut e, mut tr) in &mut q {
        e.life -= dt;
        if e.life <= 0. || tr.translation.y > 16. {
            tr.translation = ember_spawn(&mut seed, false);
            e.life = 5. + rand(&mut seed) * 5.;
            e.vel = Vec3::new(rand(&mut seed) - 0.5, 1.1 + rand(&mut seed) * 1.4, rand(&mut seed) - 0.5);
        }
        let p = tr.translation;
        let swirl = Vec3::new((t * 0.7 + p.y * 0.4).sin(), 0., (t * 0.6 + p.x * 0.3).cos()) * 0.35;
        tr.translation += (e.vel + swirl) * dt;
        let s = (e.life.min(1.) * 1.).max(0.05) * (0.6 + 0.4 * (t * 6. + p.x).sin().abs());
        tr.scale = Vec3::splat(s);
    }
}

fn drift_clouds(time: Res<Time>, layers: Query<(&CloudLayer, &MeshMaterial3d<StandardMaterial>)>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for (layer, mat) in &layers {
        if let Some(mut m) = materials.get_mut(&mat.0) {
            let scale = m.uv_transform.matrix2;
            m.uv_transform = Affine2 { matrix2: scale, translation: Vec2::new(time.elapsed_secs() * layer.0, time.elapsed_secs() * layer.0 * 0.4) };
        }
    }
}

fn sky_follow(
    camera: Single<&Transform, (With<Camera3d>, Without<Sky>, Without<SunDisc>)>,
    mut sky: Single<&mut Transform, (With<Sky>, Without<SunDisc>)>,
    mut sun: Single<&mut Transform, (With<SunDisc>, Without<Sky>)>,
) {
    sky.translation = camera.translation;
    let at = camera.translation + SUN_DIR.normalize() * 600.;
    **sun = Transform::from_translation(at).looking_at(camera.translation, Vec3::Y);
    // A circle faces +Z: turn it to the camera.
    sun.rotate_local_y(std::f32::consts::PI);
}

fn rim_pulse(time: Res<Time>, game: Res<Match>, rim: Res<RimGlow>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let danger = game.bout.fighters.iter().map(crate::fighters::edge_danger).fold(0., f32::max);
    let beat = 0.5 + 0.5 * (time.elapsed_secs() * (2. + danger * 6.)).sin();
    let k = 1. + danger * (0.8 + beat * 1.6);
    if let Some(mut m) = materials.get_mut(&rim.0) {
        m.emissive = LinearRgba::rgb(5.0 * k, 1.6 * k, 0.35 * k);
    }
}

/// A sphere whose vertex colours hold a dusk gradient and the glow around the sun.
fn sky_mesh() -> Mesh {
    let (rings, segments) = (48usize, 96usize);
    let radius = 900.;
    let sun = SUN_DIR.normalize();
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    let zenith = Vec3::new(0.10, 0.08, 0.24);
    let high = Vec3::new(0.30, 0.16, 0.42);
    let horizon = Vec3::new(1.0, 0.48, 0.34);
    let below = Vec3::new(0.42, 0.24, 0.36);
    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let polar = v * std::f32::consts::PI;
        for s in 0..=segments {
            let u = s as f32 / segments as f32;
            let az = u * std::f32::consts::TAU;
            let dir = Vec3::new(polar.sin() * az.cos(), polar.cos(), polar.sin() * az.sin());
            positions.push((dir * radius).to_array());
            let h = dir.y;
            let mut c = if h > 0.35 {
                high.lerp(zenith, ((h - 0.35) / 0.65).powf(0.8))
            } else if h > 0. {
                horizon.lerp(high, (h / 0.35).powf(0.7))
            } else {
                horizon.lerp(below, (-h / 0.25).min(1.))
            };
            let glow = dir.dot(sun).max(0.);
            c += Vec3::new(1.4, 0.6, 0.25) * glow.powf(12.) + Vec3::new(0.5, 0.2, 0.1) * glow.powf(3.);
            colors.push([c.x, c.y, c.z, 1.]);
        }
    }
    let row = segments + 1;
    for r in 0..rings {
        for s in 0..segments {
            let a = (r * row + s) as u32;
            let b = a + row as u32;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let normals: Vec<[f32; 3]> = positions.iter().map(|p| (-Vec3::from_array(*p).normalize()).to_array()).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// Tileable value-noise clouds in the alpha channel.
fn cloud_texture(size: usize, seed: u32) -> Image {
    let hash = |x: i32, y: i32, o: u32| -> f32 {
        let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_add(o).wrapping_mul(2_246_822_519);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        (h ^ (h >> 16)) as f32 / u32::MAX as f32
    };
    let noise = |x: f32, y: f32, period: i32, o: u32| -> f32 {
        let (xi, yi) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - xi as f32, y - yi as f32);
        let s = |t: f32| t * t * (3. - 2. * t);
        let w = |a: i32| a.rem_euclid(period);
        let v00 = hash(w(xi), w(yi), o);
        let v10 = hash(w(xi + 1), w(yi), o);
        let v01 = hash(w(xi), w(yi + 1), o);
        let v11 = hash(w(xi + 1), w(yi + 1), o);
        let a = v00 + (v10 - v00) * s(fx);
        let b = v01 + (v11 - v01) * s(fx);
        a + (b - a) * s(fy)
    };
    let mut data = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let mut v = 0.;
            let mut amp = 0.5;
            let mut period = 4;
            for o in 0..5 {
                let f = period as f32 / size as f32;
                v += noise(x as f32 * f, y as f32 * f, period, o) * amp;
                amp *= 0.5;
                period *= 2;
            }
            let a = ((v - 0.42) * 2.6).clamp(0., 1.);
            let shade = (200. + v * 55.) as u8;
            data.extend_from_slice(&[shade, shade, shade, (a * 255.) as u8]);
        }
    }
    let mut image = Image::new(
        Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        mag_filter: bevy::image::ImageFilterMode::Linear,
        min_filter: bevy::image::ImageFilterMode::Linear,
        ..default()
    });
    image
}
