//! Gollum, Scheming Guide: "Whenever Gollum, Scheming Guide attacks, look at the top two cards of your library, put
//! them back in any order, then choose land or nonland. An opponent guesses whether the top card of your library is
//! the chosen kind. Reveal that card. If they guessed right, remove Gollum from combat. Otherwise, you draw a card
//! and Gollum can't be blocked this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GollumSchemingGuide.GollumSchemingGuideEffect", apply)
    .effects(&["new CantBeBlockedSourceEffect(Duration.EndOfTurn)"])];

/// Looks at and reorders top two cards, chooses land or nonland, lets an opponent guess, and resolves based on the
/// revealed top card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top_two: Vec<ObjId> = game.player(you).library.iter().take(2).copied().collect();
    if !put_on_library(game, d, you, &top_two, true, true) {
        return None;
    }
    let guess_land = choose_use(game, d, you, "Choose land or nonland (opponent must then guess)")?;
    let opps: Vec<Seat> = (0..game.seats()).filter(|&s| s != you && !game.player(s).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let opp = {
        let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
        loop {
            match ask(game, d, you, &q) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let text_guess = if guess_land { "land" } else { "nonland" };
    let msg = format!("Is the top card of {}'s library a {text_guess} card?", log::player(you));
    let guess_opp = choose_use(game, d, opp, &msg)?;
    let top = game.player(you).library.first().copied();
    let guessed_right = match top {
        Some(card) => {
            let is_land = game.has_type(card, CardType::Land);
            let matches_filter = if guess_land { is_land } else { !is_land };
            matches_filter == guess_opp
        }
        None => false,
    };
    if guessed_right {
        if log::kept(game) {
            log::inform(game, format!("{} guessed right.", log::player(opp)));
        }
        if cx.source_on_battlefield(game) {
            remove_from_combat(game, cx.source_id());
        }
    } else {
        if log::kept(game) {
            log::inform(game, format!("{} guessed wrong.", log::player(opp)));
        }
        draw(game, you, 1);
        if cx.source_on_battlefield(game) {
            cx.run(game, d, cx.effects);
        }
    }
    Some(())
}
