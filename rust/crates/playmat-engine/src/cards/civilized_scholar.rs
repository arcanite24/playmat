//! Civilized Scholar // Homicidal Brute: "{T}: Draw a card, then discard a card. If a creature card is discarded
//! this way, untap Civilized Scholar, then transform it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CivilizedScholar.CivilizedScholarEffect", apply)];

/// Discards a card; if it is a creature card and the source is still on the battlefield, untaps and transforms it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let discarded = discard(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    let Some(&card) = discarded.first() else {
        return Some(());
    };
    if !game.has_type(card, CardType::Creature) {
        return Some(());
    }
    if cx.source_on_battlefield(game) {
        let src = cx.source_id();
        untap(game.obj_mut(src));
        transform(game, src);
    }
    Some(())
}
