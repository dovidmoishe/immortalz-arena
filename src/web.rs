//! The bridge to a hosting page (Hiosis): `window.arena.start()` / `state()`, and the
//! `arena:finish` event, sent once per bout. `web/index.html` defines `window.arena`
//! before the game loads; this module feeds it. Natively the finish is printed instead.
use crate::flow::Match;
use bevy::prelude::*;

pub struct WebPlugin;
impl Plugin for WebPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (take_start, publish, finish).chain().after(crate::flow::FlowSystems));
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function arenaTakeStart() {
    const asked = !!window.__arenaStartRequested;
    window.__arenaStartRequested = false;
    return asked;
}
export function arenaPublish(json) {
    try { window.__arenaState = JSON.parse(json); } catch (e) {}
}
export function arenaFinish(outcome, a, b) {
    const detail = { outcome, stocks: [a, b] };
    window.dispatchEvent(new CustomEvent("arena:finish", { detail }));
    if (window.parent && window.parent !== window) {
        try { window.parent.postMessage({ type: "arena:finish", outcome, stocks: [a, b] }, "*"); } catch (e) {}
    }
}
"#)]
extern "C" {
    fn arenaTakeStart() -> bool;
    fn arenaPublish(json: &str);
    fn arenaFinish(outcome: &str, a: u8, b: u8);
}

fn take_start(mut game: ResMut<Match>) {
    #[cfg(target_arch = "wasm32")]
    if arenaTakeStart() {
        game.start_requested = true;
    }
    let _ = &mut game;
}

/// `state()` as JSON: phase, stocks, health and winner.
pub fn state_json(game: &Match) -> String {
    let b = &game.bout;
    let winner = match (game.phase_name(), b.outcome) {
        ("finished", Some(o)) => format!("\"{}\"", o.as_str()),
        _ => "null".into(),
    };
    format!(
        "{{\"phase\":\"{}\",\"stocks\":[{},{}],\"health\":[{},{}],\"winner\":{}}}",
        game.phase_name(),
        b.fighters[0].stocks,
        b.fighters[1].stocks,
        b.health(0),
        b.health(1),
        winner
    )
}

fn publish(game: Res<Match>, mut last: Local<String>) {
    let json = state_json(&game);
    if *last != json {
        #[cfg(target_arch = "wasm32")]
        arenaPublish(&json);
        *last = json;
    }
}

fn finish(mut game: ResMut<Match>) {
    if game.bout.phase != crate::sim::Phase::Over || game.reported == game.id || game.id == 0 {
        return;
    }
    let Some(outcome) = game.bout.outcome else { return };
    game.reported = game.id;
    let (a, b) = (game.bout.fighters[0].stocks, game.bout.fighters[1].stocks);
    #[cfg(target_arch = "wasm32")]
    arenaFinish(outcome.as_str(), a, b);
    info!("arena:finish {{ outcome: {}, stocks: [{a}, {b}] }}", outcome.as_str());
}
