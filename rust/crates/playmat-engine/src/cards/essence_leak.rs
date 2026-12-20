//! Essence Leak: "As long as enchanted permanent is red or green, it has 'At the beginning of your upkeep, sacrifice
//! this permanent unless you pay its mana cost.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EssenceLeak.EssenceLeakEffect", apply)];

/// Offers to pay the permanent's mana cost; otherwise sacrifices it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let name = game.obj(src).name().to_string();
    let cost = game.obj(src).def.cost.clone();
    let message = format!("Pay {name}'s mana cost?");
    if choose_use(game, d, you, &message)? {
        if pay_mana(game, d, you, &cost) {
            return Some(());
        }
        if d.stopped() {
            return None;
        }
    }
    if game.obj(src).zone == Zone::Battlefield {
        sacrifice(game, src);
    }
    Some(())
}
