//! Ouphe Vandals: "{G}, Sacrifice Ouphe Vandals: Counter target activated ability from an artifact source and destroy
//! that artifact if it's on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OupheVandals.OupheVandalsEffect", apply)];

/// Counters the targeted activated ability from an artifact source, then destroys that artifact if it is still on the
/// battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let Some(idx) = game.stack.iter().rposition(|i| i.card == target && (i.ability.is_some() || i.delayed.is_some()))
    else {
        return Some(());
    };
    Arc::make_mut(&mut game.stack).remove(idx);
    if game.obj(target).zone == Zone::Battlefield {
        destroy_with(game, target, true);
    }
    Some(())
}
