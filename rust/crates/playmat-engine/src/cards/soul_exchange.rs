//! Soul Exchange: "As an additional cost to cast this spell, exile a creature you control.
//! Return target creature card from your graveyard to the battlefield. Put a +2/+2 counter on that
//! creature if the exiled creature was a Thrull."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulExchange.SoulExchangeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    enter_battlefield(game, d, card, you, false);
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let is_thrull = game.exiled_for_source.iter().filter(|(s, z, _)| *s == src && *z == zcc).any(|(_, _, e)| {
        game.obj(*e).lki_def.as_ref().is_some_and(|def| def.has_subtype("Thrull"))
            || game.has_subtype(*e, "Thrull")
    });
    if is_thrull {
        put_counters(game, card, "+2/+2", 1, you);
    }
    Some(())
}
