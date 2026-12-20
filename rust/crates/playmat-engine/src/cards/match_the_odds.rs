//! Match the Odds: "Create a 1/1 white Ally creature token. Put a +1/+1 counter on it for each creature your
//! opponents control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MatchTheOdds.MatchTheOddsEffect", apply).tokens(&["AllyToken"])];

/// Creates a 1/1 white Ally token, then puts a +1/+1 counter on it for each active creature your opponents control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let you = cx.controller();
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller != you && game.has_type(id, CardType::Creature)
        })
        .count() as i32;
    if count < 1 {
        return Some(());
    }
    let created: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token && game.obj(*id).controller == you)
        .collect();
    for id in created {
        if game.obj(id).zone == Zone::Battlefield {
            put_counters(game, id, "+1/+1", count, you);
        }
    }
    Some(())
}
