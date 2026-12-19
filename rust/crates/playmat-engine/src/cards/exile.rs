//! Exile: "Exile target nonwhite attacking creature. You gain life equal to its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Exile.ExileEffect", apply)];

/// Gains life equal to the target creature's last known toughness on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let ob = game.obj(target);
    let toughness = if ob.zone == Zone::Battlefield {
        game.power_toughness(target).1
    } else {
        ob.toughness_lki.unwrap_or(ob.lki_def.as_ref().unwrap_or(&ob.def).toughness)
    };
    if toughness > 0 {
        gain_life(game, cx.controller(), toughness);
    }
    Some(())
}
