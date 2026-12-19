//! Pale Wayfarer: "{2}{W}{W}, {Q}: Target creature gains protection from the color of its controller's choice until
//! end of turn."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("PaleWayfarer.PaleWayfarerEffect", apply)];

const COLOR_NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Prompts the targeted creature's controller to choose a color, then grants that creature protection from that color
/// until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(target).controller;
    let choices: Vec<String> = COLOR_NAMES.iter().map(|s| s.to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let color_idx = loop {
        match ask(game, d, controller, &q) {
            Answer::Text(t) => {
                if let Some(i) = COLOR_NAMES.iter().position(|n| *n == t) {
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
    let color = Color::ALL[color_idx];
    if log::kept(game) {
        log::inform(
            game,
            format!("{}: {} has chosen {}", game.obj(target).name(), log::player(controller), COLOR_NAMES[color_idx]),
        );
    }
    let ability = AbilityDef::ProtectionFromColorAbility { c: color };
    grant(game, target, &ability);
    Some(())
}
