//! Bribery: "Search target opponent's library for a creature card and put that card onto the battlefield under
//! your control. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Bribery.BriberyEffect", apply)];

/// Searches target opponent's library for up to one creature card, puts it onto the battlefield under the
/// controller's control, then shuffles that opponent's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let controller = cx.controller();
    if !cards::cant_search_library(game, controller, opponent, cx.source_id()) {
        let mut shown = game.player(opponent).library.clone();
        if let Some(n) = cards::search_limit(game, controller, opponent) {
            shown.truncate(n);
        }
        let possible: Vec<ObjId> =
            shown.iter().copied().filter(|&c| game.obj(c).is(CardType::Creature)).collect();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        game.searching = Some((shown, Vec::new()));
        let chosen = choose_cards(
            game,
            d,
            controller,
            &[],
            &possible,
            0,
            1,
            "Search target opponent's library for a creature card",
        );
        game.searching = None;
        let chosen = chosen?;
        let sources = game.trigger_sources();
        let fired =
            game.triggers(sources, |_, _, you, t| matches!(t, Trigger::OpponentSearchesLibrary) && you != controller);
        game.pending.extend(fired);
        if let Some(&card) = chosen.first() {
            if game.obj(card).zone == Zone::Library {
                put_onto_battlefield(game, d, card, controller);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    let mut library = game.player(opponent).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(opponent).library = library;
    Some(())
}
