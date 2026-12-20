//! Rakdos Augermage: "{T}: Reveal your hand and discard a card of target opponent's choice. Then that player reveals
//! their hand and discards a card of your choice. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RakdosAugermage.RakdosAugermageEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards: Vec<(ObjId, Zone)> = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, opp, &hand, &hand, 1, 1, &rule)?;
        if let Some(&card) = chosen.first() {
            discard_card(game, you, card);
            game.discarded_cards();
        }
    }
    Some(())
}
