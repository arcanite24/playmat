//! Dichotomancy: "For each tapped nonland permanent target opponent controls, search that player's library for a card
//! with the same name as that permanent, put it onto the battlefield under your control, then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Dichotomancy.DichotomancyEffect", apply)];

/// Searches target opponent's library once for each tapped nonland permanent they control for a card with the same
/// name, puts each found card onto the battlefield under the controller's control, then shuffles the opponent's
/// library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let tapped: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == opponent && game.obj(p).tapped && !game.has_type(p, CardType::Land))
        .collect();
    for perm in tapped {
        if cards::cant_search_library(game, you, opponent, cx.source_id()) {
            break;
        }
        let name = game.obj(perm).name().to_string();
        let mut shown = game.player(opponent).library.clone();
        if let Some(n) = cards::search_limit(game, you, opponent) {
            shown.truncate(n);
        }
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let matches: Vec<ObjId> = shown
            .iter()
            .copied()
            .filter(|&c| game.obj(c).def.name == name)
            .collect();
        game.searching = Some((shown.clone(), Vec::new()));
        let rule = format!("card named \"{name}\"");
        let chosen = choose_cards(game, d, you, &shown, &matches, 0, 1, &rule);
        game.searching = None;
        let chosen = chosen?;
        let sources = game.trigger_sources();
        let fired =
            game.triggers(sources, |_, _, seat, t| matches!(t, Trigger::OpponentSearchesLibrary) && seat != you);
        game.pending.extend(fired);
        if let Some(card) = chosen.first().copied() {
            if game.obj(card).zone == Zone::Library {
                put_onto_battlefield(game, d, card, you);
            }
        }
    }
    let mut library = game.player(opponent).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(opponent).library = library;
    Some(())
}
