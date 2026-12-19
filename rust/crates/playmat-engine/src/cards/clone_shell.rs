//! Clone Shell: "Imprint - When Clone Shell enters the battlefield, look at the top four cards of your library,
//! exile one face down, then put the rest on the bottom of your library in any order. When Clone Shell dies, turn
//! the exiled card face up. If it's a creature card, put it onto the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CloneShell.CloneShellEffect", imprint),
    Handler::effect("CloneShell.CloneShellDiesEffect", on_dies),
];

/// Looks at the top four cards of the controller's library, exiles one face down linked to this permanent, and
/// puts the rest on the bottom in any order.
fn imprint(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut cards: Vec<ObjId> = game.player(you).library.iter().copied().take(4).collect();
    if cards.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &cards, &cards, 1, 1, &item_rule(game, cx.item))?;
    if let Some(&card) = chosen.first() {
        cards.retain(|&c| c != card);
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let o = game.obj_mut(card);
            o.exiled_face_down = true;
            o.exiled_with = Some((src, zcc));
        }
    }
    if !cards.is_empty() && !put_on_library(game, d, you, &cards, false, true) {
        return None;
    }
    Some(())
}

/// Turns the card exiled by this permanent face up; if it is a creature card, puts it onto the battlefield under
/// the controller's control.
fn on_dies(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let zone = cx.source;
    let imprinted: Vec<ObjId> =
        game.exile.iter().copied().filter(|&c| game.obj(c).exiled_with == Some(zone)).collect();
    for card in imprinted {
        game.obj_mut(card).exiled_face_down = false;
        if game.has_type(card, CardType::Creature) {
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
