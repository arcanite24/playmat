//! Saskia the Unyielding: "Vigilance, haste. As Saskia the Unyielding enters, choose a player. Whenever a creature
//! you control deals combat damage to a player, it deals that much damage to the chosen player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SaskiaTheUnyielding.SaskiaTheUnyieldingEffect", apply)];

/// Deals damage equal to the combat damage dealt (`cx.item.x`) from the damaging creature (`cx.item.combat_damager`)
/// to the player chosen as Saskia entered.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(chosen) = game.obj(cx.source_id()).chosen_player else {
        return Some(());
    };
    if game.player(chosen).lost {
        return Some(());
    }
    let damage = cx.item.x;
    let Some((damager, _)) = cx.item.combat_damager else {
        return Some(());
    };
    if damage > 0 {
        deal_damage(game, damager, Target::Player(chosen), damage, false);
    }
    Some(())
}
