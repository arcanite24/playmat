//! Isolated Watchtower: "{2}, {T}: Scry 1, then you may reveal the top card of your library. If a basic land card is
//! revealed this way, put it onto the battlefield tapped. Activate this ability only if an opponent controls at least
//! two more lands than you."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("IsolatedWatchtower.IsolatedWatchtowerEffect", apply),
    Handler::condition("IsolatedWatchtower.IsolatedWatchtowerCondition", opponent_has_two_more_lands),
];

/// Scries 1, then optionally reveals the top card of the library; if it is a basic land card, puts it onto the
/// battlefield tapped.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !scry(game, d, you, 1, &item_rule(game, cx.item)) {
        return None;
    }
    if !choose_use(game, d, you, "Reveal the top card of your library?")? {
        return Some(());
    }
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.has_supertype(card, "Basic") && game.has_type(card, CardType::Land) {
        enter_battlefield(game, d, card, you, false);
        if game.obj(card).zone == Zone::Battlefield {
            game.obj_mut(card).tapped = true;
        }
    }
    Some(())
}

/// True if any opponent controls at least two more lands than `you`.
fn opponent_has_two_more_lands(game: &Game, you: Seat, _source: ObjId) -> bool {
    let count_lands = |seat: Seat| {
        game.battlefield
            .iter()
            .filter(|&&id| !game.obj(id).phased_out && game.obj(id).controller == seat && game.has_type(id, CardType::Land))
            .count()
    };
    let num_lands = count_lands(you);
    game.opponents_of(you).into_iter().any(|opp| count_lands(opp) >= num_lands + 2)
}
