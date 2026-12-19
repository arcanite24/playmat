//! Zareth San, the Trickster: "Flash. {2}{U}{B}, Return an unblocked attacking Rogue you control to its owner's
//! hand: Put Zareth San, the Trickster from your hand onto the battlefield tapped and attacking."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ZarethSanTheTrickster.ZarethSanTheTricksterEffect", apply)];

/// Puts Zareth San from your hand onto the battlefield tapped and attacking if it is still that card in your hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let card = cx.source_id();
    if game.obj(card).zone != Zone::Hand
        || game.obj(card).zcc != cx.source.1
        || !game.player(you).hand.contains(&card)
    {
        return Some(());
    }
    if !put_cards(game, d, you, &[card], crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let defender = game.opponent(you);
    let pw = choose_defender(game, d, you, defender)?;
    let o = game.obj_mut(card);
    o.attacking = Some(defender);
    o.attacking_pw = pw;
    join_combat(game, card);
    Some(())
}
