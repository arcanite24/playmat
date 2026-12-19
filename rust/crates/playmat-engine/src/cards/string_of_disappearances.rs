//! String of Disappearances: "Return target creature to its owner's hand. Then that creature's controller may pay
//! {U}{U}. If the player does, they may copy this spell and may choose a new target for that copy."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("StringOfDisappearances.StringOfDisappearancesEffect", apply)];

/// Returns the target creature to its owner's hand, then offers that creature's controller to pay `{U}{U}` to copy
/// this spell and choose a new target for the copy.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let affected = game.obj(perm).controller;
    game.move_to(perm, Zone::Hand);
    if !choose_use(game, d, affected, "Pay {U}{U} to copy the spell?")? {
        return Some(());
    }
    let Ok(cost) = ManaCost::parse("{U}{U}") else { return Some(()) };
    let paid = pay_mana(game, d, affected, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        return Some(());
    }
    if let Some(original) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == cx.source_id() && i.ability.is_none() && i.delayed.is_none())
        .cloned()
        .or_else(|| {
            game.resolving_item
                .as_ref()
                .filter(|i| i.card == cx.source_id() && i.ability.is_none() && i.delayed.is_none())
                .cloned()
        })
    {
        copy_spell_with(game, d, &original, affected, true, false)?;
    }
    Some(())
}
