//! Wild Pair: "Whenever a creature enters, if you cast it from your hand, you may search your library for a creature
//! card with the same total power and toughness, put it onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WildPair.WildPairEffect", apply),
    Handler::predicate("WildPair.WildPairCastFromHandPredicate", cast_from_hand),
];

/// Matches creatures that were cast from hand.
fn cast_from_hand(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    o.cast && o.cast_from == Some(Zone::Hand)
}

/// Searches the controller's library for a creature card whose total power and toughness matches the entering
/// creature's total power and toughness, puts it onto the battlefield, and shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0).or(cx.item.entering) else { return Some(()) };
    let (p, t) = game.power_toughness(perm);
    let total = p + t;
    if cant_search_library(game, you, you, cx.source_id()) {
        let mut library = std::mem::take(&mut game.player_mut(you).library);
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
        return Some(());
    }
    let mut library = game.player(you).library.clone();
    if let Some(n) = search_limit(game, you, you) {
        library.truncate(n);
    }
    let mut shown = library.clone();
    shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
    let possible: Vec<ObjId> = library
        .iter()
        .copied()
        .filter(|&c| {
            game.has_type(c, CardType::Creature) && {
                let (cp, ct) = game.power_toughness(c);
                cp + ct == total
            }
        })
        .collect();
    game.searching = Some((shown, Vec::new()));
    let chosen = choose_cards(game, d, you, &possible, &possible, 0, 1, "search your library")?;
    game.searching = None;
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, s, trig| matches!(trig, Trigger::OpponentSearchesLibrary) && s != you);
    game.pending.extend(fired);
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Library {
            enter_battlefield(game, d, card, you, false);
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
