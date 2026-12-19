//! Bison Whistle: "{1}, {T}: Look at the top card of your library. If it's a Bison card, you may put it onto the
//! battlefield. If it's a creature card, you may reveal it and put it into your hand. Otherwise, you may put it into
//! your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BisonWhistle.BisonWhistleEffect", apply)];

/// Look at the top card of your library: if Bison, may put onto battlefield; if still in library and creature, may
/// reveal and put into hand; otherwise may put into graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    game.looked_at.push(crate::state::LookedAt { viewer: you, source: src, zcc, bare: false, cards: vec![card] });
    let name = game.obj(card).name().to_string();
    if game.has_subtype(card, "Bison") && choose_use(game, d, you, &format!("Put {name} onto the battlefield?"))? {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
        if game.obj(card).zone != Zone::Library {
            return Some(());
        }
    }
    if game.has_type(card, CardType::Creature) && choose_use(game, d, you, &format!("Put {name} into your hand?"))? {
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        game.move_to(card, Zone::Hand);
        return Some(());
    }
    if choose_use(game, d, you, &format!("Put {name} into your graveyard?"))? {
        game.move_to(card, Zone::Graveyard);
    }
    Some(())
}
