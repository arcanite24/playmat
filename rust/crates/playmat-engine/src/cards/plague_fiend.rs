//! Plague Fiend: "Whenever Plague Fiend deals combat damage to a creature, destroy that creature unless its
//! controller pays {2}."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PlagueFiend.PlagueFiendEffect", apply).args(&["text"])];

/// Destroys the creature dealt combat damage unless its controller chooses to pay {2}.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(target).controller;
    let name = game.obj(target).name().to_string();
    let msg = format!("Pay {{2}}? (Otherwise {name} will be destroyed)");
    let mut paid = false;
    if choose_use(game, d, controller, &msg)? {
        if let Ok(cost) = ManaCost::parse("{2}") {
            paid = pay_mana(game, d, controller, &cost);
        }
    }
    if !paid && game.obj(target).zone == Zone::Battlefield {
        destroy(game, target);
    }
    Some(())
}
