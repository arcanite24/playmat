//! Embersmith: "Whenever you cast an artifact spell, you may pay {1}. If you do, Embersmith deals 1 damage to any
//! target."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("Embersmith.EmbersmithEffect", apply)];

/// Offers to pay {1}; if paid, deals 1 damage from Embersmith to the chosen target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cost = ManaCost::parse("{1}").ok()?;
    let paid = pay_mana(game, d, you, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        return Some(());
    }
    let Some(target) = cx.target(0) else { return Some(()) };
    match target {
        Target::Obj(o) if game.obj(o).zone == Zone::Battlefield => {
            deal_damage(game, cx.source_id(), Target::Obj(o), 1, false);
        }
        Target::Player(p) => {
            deal_damage(game, cx.source_id(), Target::Player(p), 1, false);
        }
        _ => {}
    }
    Some(())
}
