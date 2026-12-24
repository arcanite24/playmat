//! Dark Depths: "When Dark Depths has no ice counters on it, sacrifice it. If you do, create Marit Lage, a
//! legendary 20/20 black Avatar creature token with flying and indestructible."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger("DarkDepths.DarkDepthsAbility", "StateTriggeredAbility", no_ice_counters),
    Handler::effect("DarkDepths.DarkDepthsSacrificeEffect", sacrifice_and_create).tokens(&["MaritLageToken"]),
];

fn no_ice_counters(game: &Game, item: &StackItem) -> bool {
    let source = game.obj(item.card);
    source.zone == Zone::Battlefield && source.counter("ice") == 0
}

fn sacrifice_and_create(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let source = cx.source_id();
    if game.obj(source).zone != Zone::Battlefield || game.obj(source).counter("ice") != 0 {
        return Some(());
    }
    sacrifice(game, source);
    if game.obj(source).zone != Zone::Battlefield {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 1);
        }
    }
    (!d.stopped()).then_some(())
}
