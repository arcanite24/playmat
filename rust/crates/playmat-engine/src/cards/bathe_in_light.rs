//! Bathe in Light: "Radiance - Choose a color. Target creature and each other creature that shares a color with it
//! gain protection from the chosen color until end of turn."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("BatheInLight.BatheInLightEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Chooses a color, then grants protection from that color until end of turn to the target creature and each other
/// creature on the battlefield sharing a color with it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let choices: Vec<String> = NAMES.iter().map(|n| (*n).to_string()).collect();
    let q = Query::Choice { message: "Choose a color".into(), choices };
    let (color_name, color) = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) => {
                if let Some(i) = NAMES.iter().position(|n| *n == t) {
                    break (NAMES[i], Color::ALL[i]);
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        let line = format!(
            "{}: {} has chosen {}",
            game.obj(target).name(),
            log::player(cx.controller()),
            color_name
        );
        log::inform(game, line);
    }
    let ability = AbilityDef::ProtectionFromColorAbility { c: color };
    let shared_colors = game.colors(target);
    grant(game, target, &ability);
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if p == target || game.obj(p).phased_out || !game.has_type(p, CardType::Creature) {
            continue;
        }
        let colors = game.colors(p);
        if colors.iter().any(|c| shared_colors.contains(c)) {
            grant(game, p, &ability);
        }
    }
    Some(())
}
