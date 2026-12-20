//! Pako, Arcane Retriever: "Whenever Pako, Arcane Retriever attacks, exile the top card of each player's library and
//! put a fetch counter on each of them. Put a +1/+1 counter on Pako for each noncreature card exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PakoArcaneRetriever.PakoArcaneRetrieverEffect", apply)];

/// Exiles the top card of each player's library in turn order, puts a fetch counter on each exiled card, and puts
/// one +1/+1 counter on Pako for each noncreature card exiled this way.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let seats = game.seats();
    let mut exiled = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        if let Some(card) = game.player(p).library.first().copied() {
            exiled.push(card);
        }
    }
    let mut kept = Vec::new();
    for card in exiled {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            kept.push(card);
        }
    }
    if kept.is_empty() {
        return Some(());
    }
    let mut noncreatures = 0i32;
    for card in kept {
        add_counters_by(game, card, "fetch", 1, Some(you));
        if !game.has_type(card, CardType::Creature) {
            noncreatures += 1;
        }
    }
    if noncreatures > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, src, "+1/+1", noncreatures, Some(you));
    }
    Some(())
}
