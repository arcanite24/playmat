//! Search the City:
//! - "When Search the City enters, exile the top five cards of your library."
//! - "Whenever you play a card with the same name as one of the exiled cards, you may put one of those cards with that
//!   name into its owner's hand. Then if there are no cards exiled with Search the City, sacrifice it. If you do, take
//!   an extra turn after this one."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SearchTheCity.SearchTheCityExileEffect", exile_top_five),
    Handler::trigger(
        "SearchTheCity.SearchTheCityTriggeredAbility",
        "new PlayLandOrCastSpellTriggeredAbility(new SearchTheCityExiledCardToHandEffect())",
        matches_exiled_name,
    ),
    Handler::effect("SearchTheCity.SearchTheCityExiledCardToHandEffect", return_and_check),
];

/// Exiles the top five cards of the controller's library, linked to this permanent instance in `exiled_for_source`.
fn exile_top_five(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let top: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    Some(())
}

/// Checks whether the land played or spell cast shares a name with a card currently exiled with this permanent.
/// Returns true on resolution because `SearchTheCityTriggeredAbility.checkTrigger` is not an intervening-if clause.
fn matches_exiled_name(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(played) = item.cast_spell.or(item.entering) else {
        return false;
    };
    let played_name = game.obj(played).name();
    if played_name.is_empty() {
        return false;
    }
    let src_zcc = item.ability.map_or_else(|| game.obj(item.card).zcc, |(_, z)| z);
    game.exiled_for_source
        .iter()
        .any(|&(s, z, c)| s == item.card && z == src_zcc && game.obj(c).zone == Zone::Exile && game.obj(c).name() == played_name)
}

/// Optionally returns the first matching exiled card to its owner's hand; if no cards remain exiled with this
/// permanent, sacrifices it and gives the controller an extra turn.
fn return_and_check(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let Some(played) = cx.item.cast_spell.or(cx.item.entering) else {
        return Some(());
    };
    let played_name = game.obj(played).name().to_string();
    if played_name.is_empty() {
        return Some(());
    }
    let Some(card) = game
        .exiled_for_source
        .iter()
        .find(|&&(s, z, c)| s == src && z == src_zcc && game.obj(c).zone == Zone::Exile && game.obj(c).name() == played_name)
        .map(|&(_, _, c)| c)
    else {
        return Some(());
    };
    if !choose_use(game, d, you, "Put one of those exiled cards with that name into its owner's hand?")? {
        return Some(());
    }
    game.move_to(card, Zone::Hand);
    if log::kept(game) {
        let line = format!("Search the City: put {} into owner's hand", log::object(game, card));
        log::inform(game, line);
    }
    let any_left = game
        .exiled_for_source
        .iter()
        .any(|&(s, z, c)| s == src && z == src_zcc && game.obj(c).zone == Zone::Exile);
    if !any_left && cx.source_on_battlefield(game) {
        sacrifice(game, src);
        game.extra_turns.push(you);
    }
    Some(())
}
