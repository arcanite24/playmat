//! Descendants' Path: "At the beginning of your upkeep, reveal the top card of your library. If it's a creature card
//! that shares a creature type with a creature you control, you may cast that card without paying its mana cost. If you
//! don't cast it, put it on the bottom of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DescendantsPath.DescendantsPathEffect", apply)];

/// reveals top library card; if it matches a controlled creature's type, offers a free cast; otherwise bottoms it
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    if log::kept(game) {
        let line =
            format!("{} reveals {} (source: {})", log::player(you), log::object(game, card), log::object(game, cx.source_id()));
        log::inform(game, line);
    }
    let shares = game.obj(card).is(CardType::Creature)
        && game.battlefield.iter().any(|&id| {
            let o = game.obj(id);
            !o.phased_out
                && o.controller == you
                && game.has_type(id, CardType::Creature)
                && super::invasion_of_new_capenna::share_creature_types(game, id, card)
        });
    if shares && !cast_one_for_free_from(game, d, you, cx.source_id(), &Filter::of(vec![]), &[card]) {
        return None;
    }
    if game.obj(card).zone == Zone::Library {
        to_library(game, card, false);
    }
    Some(())
}
