//! The HUD and the screens around the fight. Laid out for 1920x1080 and scaled to the
//! window (`UiScale`), so it reads the same at 720p in a screen share.
use crate::config::Config;
use crate::fighters::LOOKS;
use crate::flow::{COUNT, Match, Stage, health};
use crate::sim::{Event, Outcome, STOCKS};
use crate::vfx::Flash;
use bevy::prelude::*;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Ui {
    TopBar,
    Name(usize),
    Fill(usize),
    Lag(usize),
    Pip(usize, u8),
    Timer,
    Announce,
    AnnounceSub,
    Flash,
    Title,
    Menu(usize),
    MenuHint,
    Waiting,
    WaitingNames,
    Result,
    ResultTitle,
    ResultSub,
    ResultHint,
    Controls,
    Loading,
    Vignette,
}

#[derive(Resource, Default)]
struct Callout {
    text: String,
    sub: String,
    t: f32,
    dur: f32,
    color: Color,
    big: bool,
}
impl Callout {
    fn say(&mut self, text: &str, sub: &str, dur: f32, color: Color, big: bool) {
        self.text = text.into();
        self.sub = sub.into();
        self.t = 0.;
        self.dur = dur;
        self.color = color;
        self.big = big;
    }
}

#[derive(Resource, Default)]
struct Lag([f32; 2]);

pub struct HudPlugin;
impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Callout>()
            .init_resource::<Lag>()
            .add_systems(Startup, build)
            .add_systems(Update, (scale, callouts, bars, screens, flash).chain().after(crate::flow::FlowSystems));
    }
}

const INK: Color = Color::srgb(0.97, 0.95, 0.92);
const DIM: Color = Color::srgba(0.97, 0.95, 0.92, 0.62);
const PANEL: Color = Color::srgba(0.05, 0.03, 0.08, 0.72);
const GOLD: Color = Color::srgb(1.0, 0.72, 0.36);

fn font(size: f32, weight: u16) -> TextFont {
    TextFont { font_size: FontSize::Px(size), weight: FontWeight(weight), ..default() }
}
fn shadow() -> TextShadow {
    TextShadow { offset: Vec2::new(0., 3.), color: Color::srgba(0., 0., 0., 0.65) }
}

fn build(mut commands: Commands, config: Res<Config>) {
    // Screen flash and a soft vignette.
    commands.spawn((
        Ui::Flash,
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BackgroundColor(Color::NONE),
        GlobalZIndex(50),
    ));
    commands.spawn((
        Ui::Vignette,
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        BoxShadow::new(Color::srgba(0.02, 0., 0.04, 0.55), px(0), px(0), px(-40), px(220)),
        BackgroundColor(Color::NONE),
        GlobalZIndex(1),
    ));

    // Top bar: both sides and the clock.
    commands
        .spawn((
            Ui::TopBar,
            Node {
                position_type: PositionType::Absolute,
                top: px(34),
                left: px(56),
                right: px(56),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexStart,
                ..default()
            },
            GlobalZIndex(10),
            Visibility::Hidden,
        ))
        .with_children(|bar| {
            for side in 0..2 {
                side_panel(bar, side, &config);
                if side == 0 {
                    bar.spawn((
                        Node {
                            width: px(132),
                            height: px(92),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(2)),
                            border_radius: BorderRadius::all(px(14)),
                            ..default()
                        },
                        BorderColor::all(Color::srgba(1., 0.72, 0.36, 0.55)),
                        BackgroundColor(PANEL),
                    ))
                    .with_child((Ui::Timer, Text::new("99"), font(62., 700), TextColor(INK), shadow()));
                }
            }
        });

    // Centre callouts: countdown, FIGHT!, K.O., RING OUT, the winner.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                top: percent(30),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(20),
        ))
        .with_children(|c| {
            c.spawn((Ui::Announce, Text::new(""), font(190., 800), TextColor(INK), TextShadow { offset: Vec2::new(0., 8.), color: Color::srgba(0., 0., 0., 0.6) }, UiTransform::IDENTITY));
            c.spawn((Ui::AnnounceSub, Text::new(""), font(44., 600), TextColor(INK), shadow()));
        });

    // Title.
    commands
        .spawn((
            Ui::Title,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.01, 0.06, 0.25)),
            GlobalZIndex(30),
            Visibility::Hidden,
        ))
        .with_children(|t| {
            t.spawn((Text::new("IMMORTALZ GAMING PRESENTS"), font(26., 600), TextColor(GOLD), shadow()));
            t.spawn((Text::new("EMBER RIFT"), font(184., 800), TextColor(INK), TextShadow { offset: Vec2::new(0., 10.), color: Color::srgba(0.35, 0.05, 0.02, 0.8) }));
            t.spawn((Text::new("ONE ISLAND · TWO FIGHTERS · NO WAY DOWN"), font(30., 500), TextColor(DIM), shadow(), Node { margin: UiRect::bottom(px(56)), ..default() }));
            for (i, label) in ["1  PLAYER  VS  CPU", "2  PLAYERS"].iter().enumerate() {
                t.spawn((
                    Ui::Menu(i),
                    Node {
                        width: px(520),
                        height: px(74),
                        margin: UiRect::vertical(px(7)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(37)),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(1., 1., 1., 0.25)),
                    BackgroundColor(PANEL),
                ))
                .with_child((Text::new(*label), font(34., 700), TextColor(INK)));
            }
            t.spawn((Ui::MenuHint, Text::new("ENTER / START TO FIGHT"), font(24., 600), TextColor(DIM), Node { margin: UiRect::top(px(28)), ..default() }));
        });

    // Hosted: calm until the host starts the match.
    commands
        .spawn((
            Ui::Waiting,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.01, 0.06, 0.3)),
            GlobalZIndex(30),
            Visibility::Hidden,
        ))
        .with_children(|w| {
            w.spawn((Text::new("EMBER RIFT"), font(110., 800), TextColor(INK), shadow()));
            w.spawn((Ui::WaitingNames, Text::new(""), font(48., 700), TextColor(GOLD), shadow(), Node { margin: UiRect::vertical(px(22)), ..default() }));
            w.spawn((Text::new("Waiting for the match to start"), font(34., 500), TextColor(DIM), shadow()));
        });

    // Result.
    commands
        .spawn((
            Ui::Result,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                bottom: px(110),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::vertical(px(26)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.01, 0.06, 0.62)),
            GlobalZIndex(25),
            Visibility::Hidden,
        ))
        .with_children(|r| {
            r.spawn((Ui::ResultTitle, Text::new(""), font(110., 800), TextColor(INK), shadow()));
            r.spawn((Ui::ResultSub, Text::new(""), font(36., 600), TextColor(DIM), shadow()));
            r.spawn((Ui::ResultHint, Text::new(""), font(26., 600), TextColor(GOLD), Node { margin: UiRect::top(px(14)), ..default() }));
        });

    // Controls, shown on the title and in play for local players.
    commands.spawn((
        Ui::Controls,
        Text::new("P1  WASD move · F light · G heavy · H block · block+direction dodge        P2  arrows · K · L · ;        Pads  A/X light · Y heavy · shoulders block · B dodge"),
        font(19., 500),
        TextColor(DIM),
        Node { position_type: PositionType::Absolute, bottom: px(26), left: px(0), right: px(0), justify_content: JustifyContent::Center, ..default() },
        TextLayout::justify(Justify::Center),
        GlobalZIndex(12),
        Visibility::Hidden,
    ));
    commands.spawn((
        Text::new("IMMORTALZ GAMING"),
        font(18., 700),
        TextColor(Color::srgba(1., 0.85, 0.7, 0.55)),
        Node { position_type: PositionType::Absolute, top: px(10), right: px(18), ..default() },
        GlobalZIndex(12),
    ));
    commands.spawn((
        Ui::Loading,
        Text::new("LOADING THE ARENA…"),
        font(34., 600),
        TextColor(DIM),
        Node { position_type: PositionType::Absolute, bottom: px(80), left: px(0), right: px(0), justify_content: JustifyContent::Center, ..default() },
        TextLayout::justify(Justify::Center),
        GlobalZIndex(40),
    ));
}

fn side_panel(bar: &mut ChildSpawnerCommands, side: usize, config: &Config) {
    let look = &LOOKS[side];
    let right = side == 1;
    let align = if right { AlignItems::FlexEnd } else { AlignItems::FlexStart };
    bar.spawn(Node { width: px(700), flex_direction: FlexDirection::Column, align_items: align, ..default() }).with_children(|p| {
        // Name row: name, fighter tag, stock pips.
        p.spawn(Node {
            flex_direction: if right { FlexDirection::RowReverse } else { FlexDirection::Row },
            align_items: AlignItems::Center,
            column_gap: px(16),
            margin: UiRect::bottom(px(10)),
            ..default()
        })
        .with_children(|row| {
            row.spawn((Ui::Name(side), Text::new(config.names[side].to_uppercase()), font(44., 800), TextColor(INK), shadow()));
            row.spawn((
                Node { padding: UiRect::axes(px(12), px(3)), border_radius: BorderRadius::all(px(6)), ..default() },
                BackgroundColor(look.color.with_alpha(0.85)),
            ))
            .with_child((Text::new(look.name), font(20., 700), TextColor(Color::srgb(0.06, 0.03, 0.05))));
            row.spawn(Node { column_gap: px(8), flex_direction: if right { FlexDirection::RowReverse } else { FlexDirection::Row }, ..default() })
                .with_children(|pips| {
                    for k in 0..STOCKS {
                        pips.spawn((
                            Ui::Pip(side, k),
                            Node { width: px(22), height: px(22), border: UiRect::all(px(3)), ..default() },
                            UiTransform::from_rotation(Rot2::degrees(45.)),
                            BorderColor::all(look.color),
                            BackgroundColor(look.color),
                        ));
                    }
                });
        });
        // Health bar.
        p.spawn((
            Node {
                width: px(700),
                height: px(30),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(7)),
                padding: UiRect::all(px(3)),
                justify_content: if right { JustifyContent::FlexEnd } else { JustifyContent::FlexStart },
                ..default()
            },
            BorderColor::all(Color::srgba(1., 1., 1., 0.35)),
            BackgroundColor(PANEL),
        ))
        .with_children(|b| {
            b.spawn(Node { width: percent(100), height: percent(100), ..default() }).with_children(|inner| {
                let anchor = |w: Val| Node {
                    position_type: PositionType::Absolute,
                    top: px(0),
                    bottom: px(0),
                    left: if right { Val::Auto } else { px(0) },
                    right: if right { px(0) } else { Val::Auto },
                    width: w,
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                };
                inner.spawn((Ui::Lag(side), anchor(percent(100)), BackgroundColor(Color::srgba(1., 0.95, 0.85, 0.85))));
                inner.spawn((Ui::Fill(side), anchor(percent(100)), BackgroundColor(look.color)));
            });
        });
    });
}

fn scale(window: Single<&Window>, mut ui: ResMut<UiScale>) {
    let s = (window.height() / 1080.).clamp(0.3, 3.);
    if (ui.0 - s).abs() > 0.001 {
        ui.0 = s;
    }
}

fn callouts(real: Res<Time<Real>>, game: Res<Match>, config: Res<Config>, mut call: ResMut<Callout>, mut last_stage: Local<Option<Stage>>, mut last_count: Local<i32>) {
    let dt = real.delta_secs().min(0.1);
    call.t += dt;
    if *last_stage != Some(game.stage) {
        if game.stage == Stage::Fight {
            call.say("FIGHT!", "", 0.95, Color::srgb(1., 0.78, 0.4), true);
        }
        if game.stage == Stage::Intro {
            let sub = format!("{}  ·  {} STOCKS EACH", "FIRST TO RING THEM OUT", STOCKS);
            let vs = format!("{}  VS  {}", config.names[0].to_uppercase(), config.names[1].to_uppercase());
            call.say(&vs, &sub, crate::flow::INTRO, INK, false);
        }
        *last_stage = Some(game.stage);
        *last_count = -1;
    }
    if game.stage == Stage::Countdown {
        let n = 3 - (game.stage_t / (COUNT / 3.)) as i32;
        if n != *last_count && n > 0 {
            *last_count = n;
            call.say(&n.to_string(), "", COUNT / 3., INK, true);
        }
    }
    for event in &game.feed {
        match event {
            Event::RingOut { who, last, .. } if !last => call.say("RING OUT!", &format!("{} LOSES A STOCK", config.names[*who].to_uppercase()), 1.4, LOOKS[1 - who].color, true),
            Event::Ko { who, last, .. } if !last => call.say("K.O.!", &format!("{} LOSES A STOCK", config.names[*who].to_uppercase()), 1.4, LOOKS[1 - who].color, true),
            Event::TimeUp => call.say("TIME!", "", 1.2, GOLD, true),
            Event::SuddenDeath => call.say("SUDDEN DEATH", "NEXT CLEAN HIT WINS", 2.0, GOLD, false),
            Event::Finished(outcome) => {
                let color = match outcome {
                    Outcome::First => LOOKS[0].color,
                    Outcome::Second => LOOKS[1].color,
                    Outcome::Draw => GOLD,
                };
                call.say(if *outcome == Outcome::Draw { "DOUBLE K.O." } else { "GAME!" }, "", 2.6, color, true);
            }
            _ => {}
        }
    }
}

#[expect(clippy::type_complexity, reason = "one pass over the HUD widgets")]
fn bars(
    real: Res<Time<Real>>,
    game: Res<Match>,
    call: Res<Callout>,
    mut lag: ResMut<Lag>,
    mut nodes: Query<(&Ui, &mut Node, Option<&mut BackgroundColor>, Option<&mut UiTransform>, Option<&mut BorderColor>)>,
    mut texts: Query<(&Ui, &mut Text, &mut TextColor, &mut TextFont)>,
) {
    let dt = real.delta_secs().min(0.1);
    for i in 0..2 {
        let h = health(&game, i);
        // The white trail catches up after a beat.
        if lag.0[i] < h {
            lag.0[i] = h;
        } else {
            lag.0[i] = (lag.0[i] - dt * 0.45).max(h);
        }
    }
    let k = (call.t / call.dur.max(0.01)).clamp(0., 1.);
    let alive = call.t < call.dur;
    let pop = if call.big { 1. + (1. - (call.t * 7.).min(1.)).powi(2) * 0.6 } else { 1. };
    let fade = if k > 0.8 { 1. - (k - 0.8) / 0.2 } else { 1. };
    for (ui, mut node, bg, tf, border) in &mut nodes {
        match *ui {
            Ui::Fill(i) => {
                node.width = percent(health(&game, i) * 100.);
                let low = health(&game, i) < 0.3;
                if let Some(mut bg) = bg {
                    let base = LOOKS[i].color;
                    let pulse = (real.elapsed_secs() * 8.).sin() * 0.5 + 0.5;
                    bg.0 = if low { base.mix(&Color::WHITE, pulse * 0.35) } else { base };
                }
            }
            Ui::Lag(i) => {
                node.width = percent(lag.0[i] * 100.);
            }
            Ui::Pip(i, s) => {
                let have = game.bout.fighters[i].stocks > s;
                if let Some(mut bg) = bg {
                    bg.0 = if have { LOOKS[i].color } else { Color::NONE };
                }
                if let Some(mut b) = border {
                    *b = BorderColor::all(if have { LOOKS[i].color } else { Color::srgba(1., 1., 1., 0.3) });
                }
            }
            Ui::Announce => {
                if let Some(mut tf) = tf {
                    tf.scale = Vec2::splat(pop);
                }
            }
            _ => {}
        }
    }
    for (ui, mut text, mut color, mut f) in &mut texts {
        match *ui {
            Ui::Timer => {
                let s = game.bout.seconds_left();
                let shown = if game.bout.sudden_death { "SD".to_string() } else { s.to_string() };
                if text.0 != shown {
                    text.0 = shown;
                }
                color.0 = if s <= 10 && game.stage == Stage::Fight { Color::srgb(1., 0.45, 0.35) } else { INK };
            }
            Ui::Announce => {
                let t = if alive { call.text.as_str() } else { "" };
                if text.0 != t {
                    text.0 = t.to_string();
                }
                f.font_size = FontSize::Px(if call.big { 190. } else { 96. });
                color.0 = call.color.with_alpha(fade);
            }
            Ui::AnnounceSub => {
                let t = if alive { call.sub.as_str() } else { "" };
                if text.0 != t {
                    text.0 = t.to_string();
                }
                color.0 = INK.with_alpha(fade * 0.9);
            }
            _ => {}
        }
    }
}

#[expect(clippy::type_complexity, reason = "one pass over the screens")]
fn screens(
    real: Res<Time<Real>>,
    game: Res<Match>,
    config: Res<Config>,
    mut vis: Query<(&Ui, &mut Visibility, Option<&mut BackgroundColor>, Option<&mut BorderColor>)>,
    mut texts: Query<(&Ui, &mut Text, &mut TextColor)>,
) {
    let stage = game.stage;
    let local = !config.hosted && !config.demo;
    for (ui, mut v, bg, border) in &mut vis {
        let show = match ui {
            Ui::TopBar => matches!(stage, Stage::Countdown | Stage::Fight | Stage::Finished) || (stage == Stage::Intro && game.stage_t > 1.2),
            Ui::Title => stage == Stage::Title,
            Ui::Waiting => stage == Stage::Waiting,
            Ui::Result => stage == Stage::Finished,
            Ui::Controls => local && matches!(stage, Stage::Title | Stage::Countdown) || (local && stage == Stage::Fight && game.stage_t < 6.),
            Ui::Loading => stage == Stage::Loading,
            Ui::Menu(i) => {
                let on = game.menu == *i || config.sides_given;
                let visible = !config.sides_given || *i == game.menu;
                if let Some(mut bg) = bg {
                    bg.0 = if on { Color::srgba(0.85, 0.32, 0.16, 0.85) } else { PANEL };
                }
                if let Some(mut b) = border {
                    *b = BorderColor::all(if on { Color::srgba(1., 0.8, 0.5, 0.9) } else { Color::srgba(1., 1., 1., 0.2) });
                }
                visible
            }
            _ => continue,
        };
        v.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
    }
    let pulse = 0.65 + 0.35 * (real.elapsed_secs() * 2.2).sin();
    for (ui, mut text, mut color) in &mut texts {
        match ui {
            Ui::WaitingNames => {
                let t = format!("{}   VS   {}", config.names[0].to_uppercase(), config.names[1].to_uppercase());
                if text.0 != t {
                    text.0 = t;
                }
            }
            Ui::ResultTitle => {
                let (t, c) = match game.bout.outcome {
                    Some(Outcome::First) => (format!("{} WINS", config.names[0].to_uppercase()), LOOKS[0].color),
                    Some(Outcome::Second) => (format!("{} WINS", config.names[1].to_uppercase()), LOOKS[1].color),
                    Some(Outcome::Draw) => ("DRAW".to_string(), GOLD),
                    None => (String::new(), INK),
                };
                if text.0 != t {
                    text.0 = t;
                }
                color.0 = c;
            }
            Ui::ResultSub => {
                let s = [game.bout.fighters[0].stocks, game.bout.fighters[1].stocks];
                let t = format!("STOCKS LEFT  {} – {}", s[0], s[1]);
                if text.0 != t {
                    text.0 = t;
                }
            }
            Ui::ResultHint => {
                let t = if config.hosted || config.demo { "" } else { "ENTER / START FOR A REMATCH  ·  ESC FOR THE TITLE" };
                if text.0 != t {
                    text.0 = t.into();
                }
                color.0 = GOLD.with_alpha(pulse);
            }
            Ui::MenuHint => {
                color.0 = DIM.with_alpha(pulse);
            }
            Ui::Loading => {
                color.0 = DIM.with_alpha(pulse);
            }
            _ => {}
        }
    }
}

fn flash(real: Res<Time<Real>>, mut flash: ResMut<Flash>, mut q: Query<(&Ui, &mut BackgroundColor)>) {
    let dt = real.delta_secs().min(0.1);
    for (ui, mut bg) in &mut q {
        if *ui == Ui::Flash {
            bg.0 = flash.color.with_alpha(flash.amount.clamp(0., 0.7));
        }
    }
    flash.amount = (flash.amount - dt * 2.6).max(0.);
}
