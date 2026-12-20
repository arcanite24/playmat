//! Shapeshifter's Marrow: "At the beginning of each opponent's upkeep, that player reveals the top card of their
//! library. If it's a creature card, the player puts the card into their graveyard and Shapeshifter's Marrow becomes
//! a copy of that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShapeshiftersMarrow.ShapeshiftersMarrowEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0).or(game.active) else { return Some(()) };
    let Some(card) = game.player(opp).library.first().copied() else { return Some(()) };
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if log::kept(game) {
        let line = format!("{} revealed {}", log::player(opp), log::object(game, card));
        log::inform(game, line);
    }
    if game.has_type(card, CardType::Creature) {
        let copy = game.obj(card).copiable();
        game.move_to(card, Zone::Graveyard);
        if cx.source_on_battlefield(game) {
            let src = cx.source_id();
            let o = game.obj_mut(src);
            if o.printed_def.is_none() {
                let prev = o.def.clone();
                o.printed_def = Some(prev);
            }
            o.copied_def = Some(copy.clone());
            o.def = copy;
        }
    }
    Some(())
}
