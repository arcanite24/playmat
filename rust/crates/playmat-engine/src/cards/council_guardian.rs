//! Council Guardian: "Will of the council - When Council Guardian enters, starting with you, each player votes for
//! blue, black, red, or green. Council Guardian gains protection from each color with the most votes or tied for most
//! votes."

use super::*;
use crate::state::ResolvedStatic;

const GRANT_PROT: &str = "CouncilGuardian.CouncilGuardianGrantProtEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CouncilGuardian.CouncilsGuardianEffect", apply),
    Handler::continuous(GRANT_PROT, affects, Layer::Ability(grant_prot)).lasting(),
];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn grant_prot(_game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let color = match cx.args.first().map(String::as_str) {
        Some("Blue") => Color::U,
        Some("Black") => Color::B,
        Some("Red") => Color::R,
        Some("Green") => Color::G,
        _ => return Vec::new(),
    };
    vec![AbilityDef::ProtectionFromColorAbility { c: color }]
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let choices = ["Blue", "Black", "Red", "Green"];
    let mut counts = [0usize; 4];
    let q = Query::Choice {
        message: "Choose color".into(),
        choices: choices.iter().map(|c| (*c).to_string()).collect(),
    };
    for offset in 0..seats {
        let voter = (you + offset) % seats;
        if game.player(voter).lost {
            continue;
        }
        let picked = loop {
            match ask(game, d, voter, &q) {
                Answer::Text(t) => {
                    if let Some(i) = choices.iter().position(|c| *c == t) {
                        break i;
                    }
                }
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        counts[picked] += 1;
    }
    let max_votes = counts.iter().copied().max().unwrap_or(0);
    if max_votes == 0 || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(GRANT_PROT)) else {
        return Some(());
    };
    for (i, &c) in counts.iter().enumerate() {
        if c == max_votes {
            let effect = EffectDef::CardStatic {
                handler,
                args: vec![choices[i].to_string()],
                effects: Vec::new(),
                filters: Vec::new(),
                abilities: Vec::new(),
            };
            let ts = game.timestamp();
            game.card_statics.push(ResolvedStatic {
                effect,
                source: src,
                controller: you,
                timestamp: ts,
                targets: vec![(Target::Obj(src), zcc)],
                until_turn_of: None,
                lasting: true,
            });
        }
    }
    Some(())
}
