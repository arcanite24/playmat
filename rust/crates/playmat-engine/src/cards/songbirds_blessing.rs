//! Songbirds' Blessing: "Enchant creature. Whenever enchanted creature attacks, reveal cards from the top of your
//! library until you reveal an Aura card. You may put that card onto the battlefield. If you don't, put it into your
//! hand. Put the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SongbirdsBlessing.SongbirdsBlessingEffect", apply)];

/// Reveals cards from the top of your library until an Aura card is revealed, lets you put it onto the battlefield or
/// into your hand, and puts the rest on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let library = game.player(you).library.clone();
    if library.is_empty() {
        return Some(());
    }
    let mut revealed = Vec::new();
    let mut aura = None;
    for c in library {
        revealed.push(c);
        if game.has_subtype(c, "Aura") {
            aura = Some(c);
            break;
        }
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown = revealed.iter().map(|c| (*c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: shown,
    });
    if let Some(card) = aura {
        let message = format!("Put {} onto the battlefield?", log::object(game, card));
        if choose_use(game, d, you, &message)? {
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
        } else {
            game.move_to(card, Zone::Hand);
        }
    }
    let rest: Vec<ObjId> = revealed
        .into_iter()
        .filter(|c| Some(*c) != aura && game.obj(*c).zone == Zone::Library)
        .collect();
    if !rest.is_empty() && !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}
