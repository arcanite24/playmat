//! Jaws of Defeat: "Whenever a creature you control enters, target opponent loses life equal to the difference
//! between that creature's power and its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JawsOfDefeat.JawsOfDefeatEffect", apply)];

/// Causes the targeted opponent to lose life equal to `|toughness - power|` of the entering creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let Some(entering) = cx.item.entering else { return Some(()) };
    let (power, toughness) = if game.obj(entering).zone == Zone::Battlefield {
        game.power_toughness(entering)
    } else {
        let obj = game.obj(entering);
        let def = obj.lki_def.as_ref().unwrap_or(&obj.def);
        (obj.power_lki.unwrap_or(def.power), obj.toughness_lki.unwrap_or(def.toughness))
    };
    let diff = (toughness - power).abs();
    if diff > 0 {
        lose_life(game, opponent, diff);
    }
    Some(())
}
