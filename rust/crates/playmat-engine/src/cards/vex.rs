//! Vex: "Counter target spell. That spell's controller may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Vex.VexEffect", apply)];

/// Counters the targeted spell, then its controller draws a card (matching XMage, which calls `drawCards(1)`
/// unconditionally rather than prompting with `chooseUse`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    let controller = game.obj(spell).controller;
    cx.run(game, d, &[EffectDef::CounterTargetEffect]);
    if !game.player(controller).lost {
        draw(game, controller, 1);
    }
    Some(())
}
