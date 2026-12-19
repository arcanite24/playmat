//! Summoner's Sending: "At the beginning of your end step, you may exile target creature card from a graveyard. If you
//! do, create a 1/1 white Spirit creature token with flying. Put a +1/+1 counter on it if the exiled card's mana value
//! is 4 or greater."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SummonersSending.SummonersSendingEffect", apply).tokens(&["SpiritWhiteToken"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let mv = game.obj(card).def.mana_value();
    game.move_to(card, Zone::Exile);
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    if mv < 4 {
        return Some(());
    }
    let created: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token && game.obj(*id).controller == you)
        .collect();
    for tok in created {
        if game.obj(tok).zone == Zone::Battlefield {
            add_counters_by(game, tok, "+1/+1", 1, Some(you));
        }
    }
    Some(())
}
