//! Smuggler's Buggy: "Hideaway 4. Whenever Smuggler's Buggy deals combat damage to a player, you may cast the exiled
//! card without paying its mana cost. If you do, return Smuggler's Buggy to its owner's hand. Crew 2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SmugglersBuggy.SmugglersBuggyCastAndReturnEffect", apply)];

/// Optionally casts the card exiled with Hideaway without paying its mana cost; if cast, returns Smuggler's Buggy to
/// its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let zone = (src, game.obj(src).zcc);
    let cards: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            game.obj(c).zone == Zone::Exile
                && game.obj(c).exiled_with == Some(zone)
                && !game.obj(c).is(CardType::Land)
        })
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &cards, &cards, 0, 1, "card to cast without paying its mana cost")?;
    let Some(&card) = chosen.first() else { return Some(()) };
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let cast = cast_free(game, d, you, card);
    if d.stopped() {
        return None;
    }
    if cast && cx.source_on_battlefield(game) {
        game.move_to(src, Zone::Hand);
    }
    Some(())
}
