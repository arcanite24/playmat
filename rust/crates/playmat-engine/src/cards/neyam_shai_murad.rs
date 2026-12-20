//! Neyam Shai Murad: "Rogue Trader -- Whenever Neyam Shai Murad deals combat damage to a player, you may have that
//! player return target permanent card from their graveyard to their hand. If you do, that player chooses a permanent
//! card in your graveyard, then you put it onto the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NeyamShaiMurad.NeyamShaiMuradEffect", apply)];

/// Returns the targeted permanent card from the damaged player's graveyard to their hand; if that succeeds, has that
/// player choose a permanent card in your graveyard and puts it onto the battlefield under your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let damaged = game.obj(card).owner;
    game.move_to(card, Zone::Hand);
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    let gy_perms: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.owner == you && o.def.is_permanent_card()
        })
        .collect();
    if gy_perms.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, damaged, &gy_perms, &gy_perms, 1, 1, "")?;
    if let Some(&pick) = chosen.first() {
        if game.obj(pick).zone == Zone::Graveyard && game.obj(pick).owner == you {
            put_onto_battlefield(game, d, pick, you);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
