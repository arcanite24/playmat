//! Petra Sphinx: "{T}: Target player chooses a card name, then reveals the top card of their library. If that card has
//! the chosen name, that player puts it into their hand. If it doesn't, the player puts it into their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PetraSphinx.PetraSphinxEffect", apply)];

/// Has the target player name a card, reveals the top card of their library, and puts it into their hand on a match
/// or into their graveyard otherwise.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    if game.player(player).library.is_empty() {
        return Some(());
    }
    let q = Query::Choice { message: "Choose a card name".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, player, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let Some(card) = game.player(player).library.first().copied() else {
        return Some(());
    };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.obj(card).name() == chosen {
        game.move_to(card, Zone::Hand);
    } else {
        game.move_to(card, Zone::Graveyard);
    }
    Some(())
}
