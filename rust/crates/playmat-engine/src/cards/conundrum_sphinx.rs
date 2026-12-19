//! Conundrum Sphinx: "Whenever Conundrum Sphinx attacks, each player chooses a card name. Then each player reveals
//! the top card of their library. If the card a player revealed has the name they chose, that player puts it into
//! their hand. If it doesn't, that player puts it on the bottom of their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ConundrumSphinx.ConundrumSphinxEffect", apply)];

/// In turn order starting with the controller, each player with cards in their library chooses a card name, reveals
/// the top card of their library, and puts it into their hand if it matches or on the bottom otherwise.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let src = cx.source_id();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost || game.player(p).library.is_empty() {
            continue;
        }
        let q = Query::Choice { message: "Choose a card name".into(), choices: Vec::new() };
        let card_name = loop {
            match ask(game, d, p, &q) {
                Answer::Text(t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        let Some(card) = game.player(p).library.first().copied() else {
            continue;
        };
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        if !card_name.is_empty() && game.obj(card).def.name == card_name {
            game.move_to(card, Zone::Hand);
        } else {
            to_library(game, card, false);
        }
    }
    Some(())
}
