//! Leyline of Lightning: "Whenever you cast a spell, you may pay {1}. If you do, Leyline of Lightning deals 1
//! damage to target player or planeswalker."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("LeylineOfLightning.LeylineOfLightningEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.target(0) else { return Some(()) };
    let cost = ManaCost::parse("{1}").ok()?;
    let paid = pay_mana(game, d, you, &cost);
    if d.stopped() {
        return None;
    }
    if paid {
        deal_damage(game, cx.source_id(), target, 1, false);
    }
    Some(())
}
