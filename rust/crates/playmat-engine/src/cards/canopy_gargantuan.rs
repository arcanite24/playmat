//! Canopy Gargantuan: "At the beginning of your upkeep, put a number of +1/+1 counters on each other creature
//! you control equal to that creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CanopyGargantuan.CanopyGargantuanEffect", apply)];

/// Adds +1/+1 counters equal to toughness to each other creature the controller controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if p != src && game.obj(p).controller == you && !game.obj(p).phased_out && game.has_type(p, CardType::Creature) {
            let toughness = game.power_toughness(p).1;
            if toughness > 0 {
                add_counters_by(game, p, "+1/+1", toughness, Some(you));
            }
        }
    }
    Some(())
}
