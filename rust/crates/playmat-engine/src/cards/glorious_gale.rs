//! Glorious Gale: "Counter target creature spell. If it was a legendary spell, the Ring tempts you."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GloriousGale.GloriousGaleEffect", apply).effects(&["new CounterTargetEffect()"])];

/// Counters the targeted creature spell, and if it was legendary, the Ring tempts the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let legendary = game.has_supertype(spell, "LEGENDARY");
    cx.run(game, d, &cx.effects[..1]);
    if d.stopped() {
        return None;
    }
    if legendary && !tempt_with_the_ring(game, d, cx.controller()) {
        return None;
    }
    Some(())
}
