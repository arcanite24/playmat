//! Mirrodin Besieged: "Phyrexian - At the beginning of your end step, draw a card, then discard a card. Then if there
//! are fifteen or more artifact cards in your graveyard, target opponent loses the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MirrodinBesieged.MirrodinBesiegedEffect", apply)];

/// `DrawDiscardControllerEffect(1, 1)`, then if the controller has fifteen or more artifact cards in their graveyard,
/// target opponent loses the game (`opponent.lost(game)`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 1);
    discard(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let artifacts = game
        .player(you)
        .graveyard
        .iter()
        .filter(|&&c| game.has_type(c, CardType::Artifact))
        .count();
    if artifacts >= 15
        && !game.player(opponent).lost
        && !game.player(opponent).won
        && !game.over
        && !cards::cant_lose_or_win(game, opponent, false)
    {
        game.player_mut(opponent).lost = true;
        if log::kept(game) {
            let line = format!("{} has lost the game", log::player(opponent));
            log::inform(game, line);
        }
        let alive: Vec<Seat> = (0..game.seats()).filter(|s| !game.player(*s).lost).collect();
        if let ([w], false) = (&alive[..], game.over) {
            let w = *w;
            if log::kept(game) {
                let line = format!("{} has won the game", log::player(w));
                log::inform(game, line);
            }
            game.player_mut(w).won = true;
            game.over = true;
            return None;
        }
    }
    Some(())
}
