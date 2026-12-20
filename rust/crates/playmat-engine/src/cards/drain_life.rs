//! Drain Life: "Spend only black mana on X. Drain Life deals X damage to any target. You gain life equal to the damage
//! dealt, but not more life than the player's life total before the damage was dealt, the planeswalker's loyalty
//! before the damage was dealt, or the creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DrainLife.DrainLifeEffect", apply)];

/// Deals X damage to the target and gains life capped by the target's toughness, loyalty, or life total before damage.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    if amount == 0 {
        return Some(());
    }
    let Some(target) = cx.target(0) else { return Some(()) };
    let mut lifetogain = amount;
    match target {
        Target::Obj(o) => {
            if game.obj(o).zone != Zone::Battlefield {
                return Some(());
            }
            if game.has_type(o, CardType::Creature) {
                lifetogain = game.power_toughness(o).1.min(lifetogain);
            } else if game.has_type(o, CardType::Planeswalker) {
                lifetogain = game.obj(o).counter("loyalty").min(lifetogain);
            } else {
                return Some(());
            }
            deal_damage(game, cx.source_id(), Target::Obj(o), amount, false);
        }
        Target::Player(p) => {
            lifetogain = game.player(p).life.min(lifetogain);
            deal_damage(game, cx.source_id(), Target::Player(p), amount, false);
        }
    }
    gain_life(game, cx.controller(), lifetogain);
    Some(())
}
