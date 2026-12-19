//! Fiery Bombardment: "Chroma: {2}, Sacrifice a creature: Fiery Bombardment deals damage to any target equal to the
//! number of red mana symbols in the sacrificed creature's mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FieryBombardment.FieryBombardmentEffect", apply)];

/// Deals damage to any target equal to the number of red mana symbols in the sacrificed creature's mana cost.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut damage = 0i32;
    for &perm in &cx.item.sacrificed {
        let o = game.obj(perm);
        let def = o.lki_def.as_deref().unwrap_or(&o.def);
        damage = def.cost.colored[Color::R.index()] as i32;
    }
    if damage > 0 {
        if let Some(target) = cx.target(0) {
            deal_damage(game, cx.source_id(), target, damage, false);
        }
    }
    Some(())
}
