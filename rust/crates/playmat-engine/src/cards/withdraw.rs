//! Withdraw: "Return target creature to its owner's hand. Then return another target creature to its owner's hand
//! unless its controller pays {1}."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("Withdraw.WithdrawEffect", apply)];

/// Returns the first target creature to its owner's hand, then returns the second target creature to its owner's hand
/// unless its controller pays {1}.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(first) = cx.obj(0) {
        if game.obj(first).zone == Zone::Battlefield {
            game.move_to(first, Zone::Hand);
        }
    }
    if let Some(second) = cx.obj(1) {
        if game.obj(second).zone == Zone::Battlefield {
            let ctrl = game.obj(second).controller;
            let name = game.obj(second).name().to_string();
            let mut paid = false;
            let msg = format!("Pay {{1}}? (Otherwise {name} will be returned to its owner's hand)");
            if choose_use(game, d, ctrl, &msg)? {
                let cost = ManaCost::parse("{1}").unwrap_or_default();
                paid = pay_mana(game, d, ctrl, &cost);
                if d.stopped() {
                    return None;
                }
            }
            if !paid && game.obj(second).zone == Zone::Battlefield {
                game.move_to(second, Zone::Hand);
            }
        }
    }
    Some(())
}
