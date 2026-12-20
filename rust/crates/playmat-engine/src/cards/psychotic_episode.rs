//! Psychotic Episode: "Target player reveals their hand and the top card of their library. You choose a card revealed
//! this way. That player puts the chosen card on the bottom of their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PsychoticEpisode.PsychoticEpisodeEffect", apply)];

/// Reveals target player's hand and top library card, lets the controller choose one, and puts it on the bottom.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let hand = game.player(player).hand.clone();
    let top = game.player(player).library.first().copied();
    if !hand.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: hand.iter().map(|&c| (c, Zone::Hand)).collect(),
        });
    }
    if let Some(t) = top {
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: vec![(t, Zone::Library)],
        });
    }
    let mut options = hand;
    if let Some(t) = top {
        options.push(t);
    }
    if options.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    if let Some(&card) = choose_cards(game, d, you, &options, &options, 1, 1, &rule)?.first() {
        if log::kept(game) {
            let line = format!("{} was chosen.", log::object(game, card));
            log::inform(game, line);
        }
        to_library(game, card, false);
    }
    Some(())
}
