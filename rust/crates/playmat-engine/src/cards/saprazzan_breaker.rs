//! Saprazzan Breaker: "{U}: Mill a card. If a land card was milled this way, this creature can't be blocked this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SaprazzanBreaker.SaprazzanBreakerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top = game.player(you).library.first().copied();
    if let Some(c) = top {
        note(game, EventKind::Milled, Some(you), None, None, 1);
        game.move_to(c, Zone::Graveyard);
        if game.has_type(c, CardType::Land) && cx.source_on_battlefield(game) {
            grant(game, cx.source_id(), &AbilityDef::CantBeBlockedSourceAbility);
        }
    }
    Some(())
}
