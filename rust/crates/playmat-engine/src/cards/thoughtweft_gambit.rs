//! Thoughtweft Gambit: "Tap all creatures your opponents control and untap all creatures you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThoughtweftGambit.ThoughtweftGambitEffect", apply)];

/// Taps all creatures controlled by opponents, then untaps all creatures controlled by the caster.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let bf: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for p in &bf {
        if game.obj(*p).phased_out || !game.has_type(*p, CardType::Creature) {
            continue;
        }
        let ctrl = game.obj(*p).controller;
        if !game.is_ally(you, ctrl) {
            tap(game, *p);
        }
    }
    for p in &bf {
        if game.obj(*p).zone != Zone::Battlefield
            || game.obj(*p).phased_out
            || !game.has_type(*p, CardType::Creature)
        {
            continue;
        }
        if game.obj(*p).controller == you {
            untap_permanent(game, *p);
        }
    }
    Some(())
}
