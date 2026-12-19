//! Ripples of Undeath: "At the beginning of your first main phase, mill three cards. Then you may pay {1} and 3 life.
//! If you do, put a card from among those cards into your hand."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("RipplesOfUndeath.RipplesOfUndeathEffect", apply)];

/// Mills three cards, then optionally pays {1} and 3 life to return one of those milled cards from the graveyard to
/// the controller's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let milled: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    note(game, EventKind::Milled, Some(you), None, None, milled.len() as i32);
    for c in &milled {
        game.move_to(*c, Zone::Graveyard);
    }
    if game.player(you).life < 3 {
        return Some(());
    }
    let prompt = "Pay {1} and 3 life to put a card from among those cards into your hand?";
    if !choose_use(game, d, you, prompt)? {
        return Some(());
    }
    let cost = ManaCost { generic: 1, ..ManaCost::default() };
    if !pay_mana(game, d, you, &cost) {
        return (!d.stopped()).then_some(());
    }
    if game.player(you).life < 3 {
        return Some(());
    }
    lose_life(game, you, 3);
    let in_gy: Vec<ObjId> = milled.into_iter().filter(|c| game.obj(*c).zone == Zone::Graveyard).collect();
    if in_gy.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &in_gy, &in_gy, 1, 1, "")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
