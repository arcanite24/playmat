//! Evelyn, the Covetous: "Whenever Evelyn, the Covetous or another Vampire you control enters, exile the top card of
//! each player's library with a collection counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EvelynTheCovetous.EvelynTheCovetousExileEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut cards = Vec::new();
    for k in 0..game.seats() {
        let p = (controller + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(top) = game.player(p).library.first().copied() {
            cards.push(top);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    for &c in &cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(cx.source);
        }
    }
    for c in cards {
        if game.obj(c).zone == Zone::Exile {
            add_counters_by(game, c, "collection", 1, Some(controller));
        }
    }
    Some(())
}
