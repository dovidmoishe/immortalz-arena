//! The two rigged Meshy fighters, posed from the simulation every frame.
//!
//! Each fighter's clips were bought on its own Meshy rig (see README, "Art pipeline"), so
//! no clip is ever played on a body it wasn't made for. Clips never run on their own
//! clock: every frame each body is seeked to the time its fighter's state calls for, so
//! a punch lands on the frame the simulation says it does, hit-stop freezes the pose,
//! and the final slow motion slows everything together.
use crate::flow::{Match, Stage};
use crate::sim::{Act, Fighter, HEAVY, LIGHTS, RADIUS};
use bevy::{app::AnimationSystems, prelude::*, transform::TransformSystems};
use std::time::Duration;

pub struct Look {
    pub file: &'static str,
    pub name: &'static str,
    /// The side's colour on the HUD and in effects.
    pub color: Color,
    pub glow: LinearRgba,
}

pub const LOOKS: [Look; 2] = [
    Look {
        file: "lena",
        name: "LENA",
        color: Color::srgb(1.0, 0.32, 0.26),
        glow: LinearRgba::rgb(6.0, 1.1, 0.5),
    },
    Look {
        file: "infantry",
        name: "VANGUARD",
        color: Color::srgb(0.25, 0.86, 1.0),
        glow: LinearRgba::rgb(0.5, 3.4, 6.0),
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Clip {
    Idle,
    Practice,
    Jab,
    Cross,
    Hook,
    Kick,
    Block,
    Dodge,
    HitFace,
    HitBody,
    KnockDown,
    StandUp,
    FlyUp,
    Victory,
    WalkFwd,
    WalkBack,
}

const CLIPS: [Clip; 16] = [
    Clip::Idle,
    Clip::Practice,
    Clip::Jab,
    Clip::Cross,
    Clip::Hook,
    Clip::Kick,
    Clip::Block,
    Clip::Dodge,
    Clip::HitFace,
    Clip::HitBody,
    Clip::KnockDown,
    Clip::StandUp,
    Clip::FlyUp,
    Clip::Victory,
    Clip::WalkFwd,
    Clip::WalkBack,
];

impl Clip {
    /// File suffix, animation index and length in seconds (both rigs share the library
    /// motions, so the lengths match).
    fn source(self) -> (&'static str, usize, f32) {
        match self {
            Clip::Idle => ("idle", 0, 1.10),
            Clip::Jab => ("a", 1, 1.73),
            Clip::Cross => ("a", 2, 2.00),
            Clip::Hook => ("a", 3, 1.00),
            Clip::Kick => ("a", 4, 2.67),
            Clip::Block => ("a", 5, 3.47),
            Clip::Dodge => ("a", 6, 1.40),
            Clip::HitFace => ("a", 7, 2.83),
            Clip::HitBody => ("a", 8, 1.63),
            Clip::KnockDown => ("a", 9, 2.50),
            Clip::StandUp => ("b", 0, 2.33),
            Clip::FlyUp => ("b", 1, 1.50),
            Clip::Victory => ("b", 2, 8.53),
            Clip::WalkFwd => ("b", 3, 1.70),
            Clip::WalkBack => ("b", 4, 1.70),
            Clip::Practice => ("b", 5, 6.83),
        }
    }
    fn index(self) -> usize {
        CLIPS.iter().position(|c| *c == self).unwrap_or(0)
    }
    fn len(self) -> f32 {
        self.source().2
    }
}

#[derive(Resource)]
struct Art {
    scenes: [Handle<WorldAsset>; 2],
    graphs: [Handle<AnimationGraph>; 2],
    nodes: [Vec<AnimationNodeIndex>; 2],
    pending: Vec<UntypedHandle>,
}

/// The root of a fighter's model, placed from the simulation.
#[derive(Component)]
pub struct FighterRoot(pub usize);

#[derive(Component)]
struct Animator {
    side: usize,
    current: Option<Clip>,
    walk_phase: f32,
    loop_t: f32,
}

#[derive(Component)]
struct HipsBone {
    rest: Vec3,
}

pub struct FighterPlugin;
impl Plugin for FighterPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load)
            .add_systems(Update, (ready, bind, find_hips, place, animate).chain().after(crate::flow::FlowSystems))
            .add_systems(PostUpdate, pin_hips.after(AnimationSystems).before(TransformSystems::Propagate));
    }
}

fn load(mut commands: Commands, assets: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>) {
    let mut pending: Vec<UntypedHandle> = Vec::new();
    let mut scenes = Vec::new();
    let mut graph_handles = Vec::new();
    let mut node_lists = Vec::new();
    for (side, look) in LOOKS.iter().enumerate() {
        let scene: Handle<WorldAsset> = assets.load(GltfAssetLabel::Scene(0).from_asset(format!("characters/{}.glb", look.file)));
        pending.push(scene.clone().untyped());
        let clips: Vec<Handle<AnimationClip>> = CLIPS
            .iter()
            .map(|c| {
                let (suffix, index, _) = c.source();
                let h: Handle<AnimationClip> =
                    assets.load(GltfAssetLabel::Animation(index).from_asset(format!("animations/{}-{suffix}.glb", look.file)));
                pending.push(h.clone().untyped());
                h
            })
            .collect();
        let (graph, nodes) = AnimationGraph::from_clips(clips);
        graph_handles.push(graphs.add(graph));
        node_lists.push(nodes);
        scenes.push(scene.clone());
        let start = if side == 0 { Vec3::new(-2.6, 0., 0.) } else { Vec3::new(2.6, 0., 0.) };
        commands
            .spawn((
                FighterRoot(side),
                Name::new(look.name),
                Transform::from_translation(start),
                Visibility::Hidden,
            ))
            .with_children(|root| {
                root.spawn((WorldAssetRoot(scene), Transform::default()));
                // A soft light in the side's colour, so each fighter carries its team.
                root.spawn((
                    PointLight {
                        color: look.color,
                        intensity: 90_000.,
                        range: 3.2,
                        radius: 0.3,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_xyz(0., 2.3, -0.7),
                ));
            });
    }
    let [n0, n1]: [Vec<AnimationNodeIndex>; 2] = node_lists.try_into().expect("two fighters");
    commands.insert_resource(Art {
        scenes: scenes.try_into().expect("two fighters"),
        graphs: graph_handles.try_into().expect("two fighters"),
        nodes: [n0, n1],
        pending,
    });
}

fn ready(time: Res<Time<Real>>, assets: Res<AssetServer>, art: Res<Art>, mut game: ResMut<Match>) {
    if game.art_ready {
        return;
    }
    let done = art.pending.iter().all(|h| {
        assets.is_loaded_with_dependencies(h.id()) || matches!(assets.get_load_state(h.id()), Some(bevy::asset::LoadState::Failed(_)))
    });
    // Never hang on a missing file: play with whatever arrived.
    if done || time.elapsed_secs() > 40. {
        game.art_ready = true;
        info!("fighter art ready (all loaded: {done})");
        let _ = &art.scenes;
    }
}

fn bind(
    mut commands: Commands,
    art: Res<Art>,
    added: Query<Entity, Added<AnimationPlayer>>,
    parents: Query<&ChildOf>,
    roots: Query<&FighterRoot>,
) {
    for entity in &added {
        let Some(side) = parents.iter_ancestors(entity).find_map(|a| roots.get(a).ok().map(|r| r.0)) else {
            continue;
        };
        commands.entity(entity).insert((
            AnimationGraphHandle(art.graphs[side].clone()),
            AnimationTransitions::new(),
            Animator { side, current: None, walk_phase: 0., loop_t: 0. },
        ));
    }
}

fn find_hips(mut commands: Commands, bones: Query<(Entity, &Name, &Transform), (Without<HipsBone>, Added<Name>)>) {
    for (entity, name, transform) in &bones {
        if name.as_str() == "Hips" {
            info!("hips found at {:?}", transform.translation);
            commands.entity(entity).insert(HipsBone { rest: transform.translation });
        }
    }
}

fn pin_hips(mut hips: Query<(&HipsBone, &mut Transform)>) {
    for (bone, mut t) in &mut hips {
        t.translation.x = bone.rest.x;
        t.translation.z = bone.rest.z;
    }
}

/// Where each fighter stands, between the last two ticks.
fn place(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    game: Res<Match>,
    mut roots: Query<(&FighterRoot, &mut Transform, &mut Visibility)>,
) {
    let alpha = if game.running() { fixed.overstep_fraction().clamp(0., 1.) } else { 1. };
    let dt = time.delta_secs();
    for (root, mut transform, mut visibility) in &mut roots {
        let f = &game.bout.fighters[root.0];
        let (prev, prev_y) = game.prev[root.0];
        let pos = if (f.pos - prev).length() > 2. { f.pos } else { prev.lerp(f.pos, alpha) };
        let y = prev_y + (f.y - prev_y) * alpha;
        let lift = match f.act {
            Act::Spawn => (1. - f.t as f32 / 20.).max(0.) * 5.,
            _ => 0.,
        };
        transform.translation = Vec3::new(pos.x, y.max(-40.) + lift, pos.y);
        let face = Vec3::new(f.facing.x, 0., f.facing.y).normalize_or(Vec3::X);
        let target = Quat::from_rotation_arc(Vec3::Z, face);
        let snap = matches!(game.stage, Stage::Loading | Stage::Title | Stage::Waiting | Stage::Intro);
        transform.rotation = if snap { target } else { transform.rotation.slerp(target, (dt * 18.).min(1.)) };
        let shown = game.stage != Stage::Loading && game.art_ready && f.act != Act::Out;
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn secs(f: &Fighter) -> f32 {
    f.t as f32 / crate::sim::HZ
}

/// The clip, the time in it, and the cross-fade for a fighter's state.
fn pose(f: &Fighter, game: &Match, anim: &mut Animator, dt: f32) -> (Clip, f32, u64) {
    let s = secs(f);
    match game.stage {
        Stage::Loading | Stage::Title | Stage::Waiting | Stage::Intro => {
            anim.loop_t += dt;
            let offset = if anim.side == 0 { 0. } else { 2.4 };
            return (Clip::Practice, (anim.loop_t + offset) % (Clip::Practice.len() - 0.05), 250);
        }
        Stage::Countdown => {
            anim.loop_t += dt;
            return (Clip::Idle, anim.loop_t % Clip::Idle.len(), 300);
        }
        _ => {}
    }
    let clamp = |c: Clip, t: f32| (c, t.clamp(0., c.len() - 0.02));
    let (clip, t, fade) = match f.act {
        Act::Idle | Act::Spawn => {
            anim.loop_t += dt;
            (Clip::Idle, anim.loop_t % Clip::Idle.len(), 140)
        }
        Act::Walk => {
            let along = f.vel.dot(f.facing);
            let speed = f.vel.length();
            let clip = if along < -0.3 { Clip::WalkBack } else { Clip::WalkFwd };
            anim.walk_phase = (anim.walk_phase + dt * (0.55 + speed * 0.42)) % 1.;
            (clip, anim.walk_phase * clip.len(), 140)
        }
        Act::Light(step) => {
            let (clip, peak, rate) = match step {
                0 => (Clip::Jab, 0.50, 2.0),
                1 => (Clip::Cross, 0.62, 2.0),
                _ => (Clip::Hook, 0.33, 1.4),
            };
            let m = &LIGHTS[step as usize];
            let strike = (m.startup as f32 + m.active as f32 * 0.5) / crate::sim::HZ;
            let (c, t) = clamp(clip, peak + (s - strike) * rate);
            (c, t, 60)
        }
        Act::Heavy => {
            let strike = (HEAVY.startup as f32 + HEAVY.active as f32 * 0.5) / crate::sim::HZ;
            let (c, t) = clamp(Clip::Kick, 1.38 + (s - strike) * 1.75);
            (c, t, 70)
        }
        Act::Block | Act::BlockStun(_) => {
            anim.loop_t += dt;
            (Clip::Block, 0.4 + (anim.loop_t % 2.6), 90)
        }
        Act::Dodge => {
            let (c, t) = clamp(Clip::Dodge, 0.12 + s * 2.4);
            (c, t, 50)
        }
        Act::Stun(n) => {
            let clip = if n >= 26 { Clip::HitBody } else { Clip::HitFace };
            let (c, t) = clamp(clip, s * 1.6);
            (c, t, 50)
        }
        Act::Launched => {
            let (c, t) = clamp(Clip::FlyUp, 0.05 + s * 1.25);
            (c, t, 50)
        }
        Act::Down => (Clip::FlyUp, Clip::FlyUp.len() - 0.02, 120),
        Act::Ko => {
            let (c, t) = clamp(Clip::FlyUp, 0.75 + s * 0.9);
            (c, t, 120)
        }
        Act::GetUp => {
            let (c, t) = clamp(Clip::StandUp, 0.85 + s * 2.3);
            (c, t, 150)
        }
        Act::Falling | Act::Out => {
            let (c, t) = clamp(Clip::FlyUp, 0.25 + s * 0.5);
            (c, t.min(0.85), 80)
        }
        Act::Victory => {
            let mut t = 0.6 + s;
            if t > 8.3 {
                t = 2.0 + (t - 2.0) % 6.2;
            }
            (Clip::Victory, t, 300)
        }
    };
    (clip, t, fade)
}

fn animate(
    time: Res<Time>,
    game: Res<Match>,
    art: Res<Art>,
    mut animators: Query<(&mut Animator, &mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    // Frozen by hit-stop: the simulation isn't moving, so neither are the loops.
    let frozen = game.bout.hitstop > 0 && game.running();
    let dt = if frozen { 0. } else { time.delta_secs() };
    for (mut anim, mut player, mut transitions) in &mut animators {
        let f = &game.bout.fighters[anim.side];
        let (clip, t, fade) = pose(f, &game, &mut anim, dt);
        let node = art.nodes[anim.side][clip.index()];
        if anim.current != Some(clip) || player.animation(node).is_none() {
            transitions.play(&mut player, node, Duration::from_millis(fade)).set_speed(0.);
            anim.current = Some(clip);
        }
        if let Some(active) = player.animation_mut(node) {
            active.set_speed(0.).seek_to(t);
        }
    }
}

/// How close to the rim a fighter stands, 0 in the middle to 1 at the edge.
pub fn edge_danger(f: &Fighter) -> f32 {
    ((f.pos.length() - (RADIUS - 2.2)) / 2.2).clamp(0., 1.)
}
