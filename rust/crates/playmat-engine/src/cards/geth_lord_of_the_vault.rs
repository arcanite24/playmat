//! Geth, Lord of the Vault: "{X}{B}: Put target artifact or creature card with mana value X from an opponent's
//! graveyard onto the battlefield under your control tapped. Then that player mills X cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GethLordOfTheVault.GethLordOfTheVaultEffect", apply)];

/// Puts the target card onto the battlefield tapped under your control, then its owner mills cards equal to its mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let owner = game.obj(card).owner;
    let mv = game.obj(card).def.mana_value() as usize;
    if !put_cards(game, d, you, &[card], crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    let top: Vec<ObjId> = game.player(owner).library.iter().take(mv).copied().collect();
    note(game, EventKind::Milled, Some(owner), None, None, top.len() as i32);
    for c in top {
        game.move_to(c, Zone::Graveyard);
    }
    Some(())
}
