//! Launch options: URL parameters in the browser, command-line flags natively.
//!
//! Browser: `?p1=Name&p2=Name&cpu=1|2&seed=N&hosted=1&demo=1`
//! Native:  `cargo run --release -- --p1 Name --p2 Name --cpu 2 --seed 9 --hosted --demo`
use bevy::prelude::*;

#[derive(Resource, Clone, Debug)]
pub struct Config {
    /// Display names from the host (fighter or team names).
    pub names: [String; 2],
    pub cpu: [bool; 2],
    pub seed: u64,
    /// Wait for `window.arena.start()` before the bout.
    pub hosted: bool,
    /// CPU against CPU on the fixed demo seed.
    pub demo: bool,
    /// The host chose the sides, so the title menu is skipped.
    pub sides_given: bool,
}

pub fn read() -> Config {
    from_pairs(&pairs())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = "export function arenaQuery(){return String(location.search||'')}")]
extern "C" {
    fn arenaQuery() -> String;
}

#[cfg(target_arch = "wasm32")]
fn pairs() -> Vec<(String, String)> {
    let query = arenaQuery();
    query
        .trim_start_matches('?')
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, "1"));
            (decode(k), decode(v))
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn pairs() -> Vec<(String, String)> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let key = args[i].trim_start_matches('-').to_string();
        let flag = matches!(key.as_str(), "hosted" | "demo");
        if flag || i + 1 >= args.len() {
            out.push((key, "1".into()));
            i += 1;
        } else {
            out.push((key, args[i + 1].clone()));
            i += 2;
        }
    }
    out
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(b) => {
                        out.push(b);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Names are shown large on the HUD: printable, trimmed, at most 18 characters.
fn clean(name: &str) -> Option<String> {
    let n: String = name.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(18).collect();
    (!n.is_empty()).then_some(n)
}

pub fn from_pairs(pairs: &[(String, String)]) -> Config {
    let get = |k: &str| pairs.iter().rev().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
    let on = |k: &str| get(k).is_some_and(|v| matches!(v, "1" | "true" | "yes" | ""));
    let demo = on("demo");
    let hosted = on("hosted");
    let cpu_side = get("cpu").and_then(|v| v.parse::<u8>().ok());
    let mut cpu = match cpu_side {
        Some(1) => [true, false],
        Some(2) => [false, true],
        Some(3) => [true, true],
        _ => [false, true],
    };
    if demo {
        cpu = [true, true];
    }
    let seed = get("seed").and_then(|v| v.parse::<u64>().ok()).unwrap_or(if demo { crate::DEMO_SEED } else { 1 });
    let fallback = |i: usize| {
        if cpu[i] && !demo { "CPU".to_string() } else { format!("PLAYER {}", i + 1) }
    };
    let names = [
        get("p1").and_then(clean).unwrap_or_else(|| fallback(0)),
        get("p2").and_then(clean).unwrap_or_else(|| fallback(1)),
    ];
    Config { names, cpu, seed, hosted, demo, sides_given: cpu_side.is_some() || demo || hosted }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(s: &[(&str, &str)]) -> Vec<(String, String)> {
        s.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }
    #[test]
    fn params() {
        let c = from_pairs(&p(&[("p1", "Team Nova"), ("p2", "Z"), ("cpu", "1"), ("hosted", "1"), ("seed", "12")]));
        assert_eq!(c.names, ["Team Nova".to_string(), "Z".to_string()]);
        assert_eq!(c.cpu, [true, false]);
        assert!(c.hosted && !c.demo);
        assert_eq!(c.seed, 12);
        let d = from_pairs(&p(&[("demo", "1")]));
        assert_eq!(d.cpu, [true, true]);
        assert_eq!(d.seed, crate::DEMO_SEED);
        assert_eq!(decode("A%20b+c%2"), "A b c%2");
    }
}
