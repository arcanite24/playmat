//! Sphinx Ambassador: "Flying. Whenever Sphinx Ambassador deals combat damage to a player, search that player's
//! library for a card, then that player chooses a card name. If you searched for a creature card that doesn't have
//! that name, you may put it onto the battlefield under your control. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SphinxAmbassador.SphinxAmbassadorEffect", apply)];

/// Searches the damaged player's library for a card; if found, that player names a card, and if the found card is a
/// creature card with a different name, the controller may put it onto the battlefield under their control. That
/// player then shuffles their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let mut chosen_card = None;
    if !cards::cant_search_library(game, you, target_player, src) {
        let mut shown = game.player(target_player).library.clone();
        if let Some(limit) = cards::search_limit(game, you, target_player) {
            shown.truncate(limit);
        }
        let possible = shown.clone();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        game.searching = Some((shown, Vec::new()));
        let chosen = choose_cards(
            game,
            d,
            you,
            &[],
            &possible,
            1,
            1,
            "Search that player's library for a card",
        );
        game.searching = None;
        let chosen = chosen?;
        let sources = game.trigger_sources();
        let fired =
            game.triggers(sources, |_, _, p, t| matches!(t, Trigger::OpponentSearchesLibrary) && p != you);
        game.pending.extend(fired);
        chosen_card = chosen.first().copied();
    }
    if let Some(card) = chosen_card {
        let q = Query::Choice { message: "Choose a card name".into(), choices: Vec::new() };
        let card_name = loop {
            match ask(game, d, target_player, &q) {
                Answer::Text(t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if log::kept(game) {
            log::inform(game, format!("{}, named card: [{}].", game.obj(src).name(), card_name));
        }
        let card_obj_name = game.obj(card).name().to_string();
        if card_obj_name != card_name && game.has_type(card, CardType::Creature) {
            let msg = format!("Put {} onto the battlefield?", card_obj_name);
            if choose_use(game, d, you, &msg)? && game.obj(card).zone == Zone::Library {
                put_onto_battlefield(game, d, card, you);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(target_player).library);
    game.rng.shuffle(&mut library);
    game.player_mut(target_player).library = library;
    Some(())
}
