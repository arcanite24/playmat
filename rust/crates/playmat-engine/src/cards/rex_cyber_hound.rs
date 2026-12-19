//! Rex, Cyber-Hound: "Pay {E}{E}: Choose target creature card in a graveyard. Exile it with a brain counter on it.
//! Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RexCyberHound.RexCyberhoundTargetEffect", apply)];

/// Exiles the targeted creature card from a graveyard and puts a brain counter on it if it entered exile.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        put_counters(game, card, "brain", 1, cx.controller());
    }
    Some(())
}
