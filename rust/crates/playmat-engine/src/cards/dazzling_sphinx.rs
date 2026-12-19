//! Dazzling Sphinx: "Whenever this creature deals combat damage to a player, that player exiles cards from the top of
//! their library until they exile an instant or sorcery card. You may cast that card without paying its mana cost.
//! Then that player puts the exiled cards that weren't cast this way on the bottom of their library in a random
//! order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DazzlingSphinx.DazzlingSphinxEffect", apply)];

/// Exiles cards from the top of the damaged player's library until an instant or sorcery is exiled, lets the
/// controller cast it for free, then puts any cards still in exile on the bottom of that player's library in a random
/// order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    if game.player(opponent).lost {
        return Some(());
    }
    let mut exiled = Vec::new();
    for card in game.player(opponent).library.clone() {
        exiled.push(card);
        game.move_to(card, Zone::Exile);
        if game.obj(card).is(CardType::Instant) || game.obj(card).is(CardType::Sorcery) {
            let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
            if choose_use(game, d, you, &message)? {
                cast_free(game, d, you, card);
                if d.stopped() {
                    return None;
                }
            }
            break;
        }
    }
    exiled.retain(|&c| game.obj(c).zone == Zone::Exile);
    if !put_on_library(game, d, opponent, &exiled, false, false) {
        return None;
    }
    Some(())
}
