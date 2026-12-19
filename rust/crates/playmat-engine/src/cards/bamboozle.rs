//! Bamboozle: "Target player reveals the top four cards of their library. You choose two of those cards and put them
//! into that player's graveyard. Put the rest on top of their library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Bamboozle.BamboozleEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    if game.player(target).lost {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(target).library.iter().take(4).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown = top.iter().map(|c| (*c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    // Matches XMage BamboozleEffect: TargetCard(2, ...) cannot be chosen when fewer than 2 cards are revealed.
    if top.len() < 2 {
        return Some(());
    }
    game.set_card_prompt("Choose 2 cards to put into their graveyard", &top);
    let chosen = choose_cards(
        game,
        d,
        cx.controller(),
        &top,
        &top,
        2,
        2,
        "2 cards out of this stack to put into their graveyard",
    );
    game.card_prompt = None;
    let chosen = chosen?;
    for &c in &chosen {
        game.move_to(c, Zone::Graveyard);
    }
    let rest: Vec<ObjId> = top.into_iter().filter(|c| !chosen.contains(c)).collect();
    // Matches XMage BamboozleEffect: calls targetPlayer.putCardsOnTopOfLibrary(putOnTopLibrary, game, source, true).
    if !put_on_library(game, d, target, &rest, true, true) {
        return None;
    }
    Some(())
}
