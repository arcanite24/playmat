//! Liar's Pendulum: "{2}, {T}: Choose a card name. Target opponent guesses whether a card with that name is in your
//! hand. You may reveal your hand. If you do and your opponent guessed wrong, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LiarsPendulum.LiarsPendulumEffect", apply)];

/// Asks the controller for a card name, asks the target opponent to guess whether a card with that name is in the
/// controller's hand, then optionally reveals the hand and draws a card if the opponent guessed wrong.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let q = Query::Choice { message: "Choose a card name".into(), choices: Vec::new() };
    let card_name = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let guess_msg = format!("Is the chosen card ({card_name}) in {}'s hand?", log::player(you));
    let opp_guess = choose_use(game, d, opp, &guess_msg)?;
    let in_hand = game.player(you).hand.iter().any(|&c| game.obj(c).name().eq_ignore_ascii_case(&card_name));
    let right_guess = opp_guess == in_hand;
    if log::kept(game) {
        let not = if opp_guess { "" } else { "not " };
        log::inform(
            game,
            format!("{} guesses that {card_name} is {not}in {}'s hand", log::player(opp), log::player(you)),
        );
    }
    if choose_use(game, d, you, "Reveal your hand?")? {
        let hand: Vec<ObjId> = game.player(you).hand.clone();
        let shown: Vec<(ObjId, Zone)> = hand.iter().copied().map(|c| (c, Zone::Hand)).collect();
        if !shown.is_empty() {
            game.revealed.push(crate::state::Revealed {
                source: cx.source_id(),
                zcc: cx.source.1,
                paren: false,
                cards: shown,
            });
        }
        if log::kept(game) {
            let names: Vec<String> = hand.iter().map(|&c| log::object(game, c)).collect();
            log::inform(game, format!("{} reveals {}", log::player(you), names.join(", ")));
        }
        if !right_guess {
            draw(game, you, 1);
        }
    }
    Some(())
}
