//! Domri Rade: "+1: Look at the top card of your library. If it's a creature card, you may reveal it and put it into
//! your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DomriRade.DomriRadeEffect1", apply)];

/// Look at the top card of your library; if it's a creature card, you may reveal it and put it into your hand
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let zcc = game.obj(src).zcc;
    game.looked_at.push(crate::state::LookedAt { viewer: you, source: src, zcc, bare: false, cards: vec![card] });
    if game.has_type(card, CardType::Creature) {
        let name = game.obj(card).def.name.clone();
        if choose_use(game, d, you, &format!("Reveal {name} and put it into your hand?"))? {
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc,
                paren: false,
                cards: vec![(card, Zone::Library)],
            });
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
