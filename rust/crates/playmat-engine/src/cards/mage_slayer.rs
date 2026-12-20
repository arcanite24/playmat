//! Mage Slayer: "Whenever equipped creature attacks, it deals damage equal to its power to the player or planeswalker
//! it's attacking."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MageSlayer.MageSlayerEffect", apply)];

/// The attacking creature deals damage equal to its power to the player or planeswalker it is attacking.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = cx.obj(0) else {
        return Some(());
    };
    let o = game.obj(attacker);
    let defender = if let Some((pw, _)) = o.attacking_pw {
        Target::Obj(pw)
    } else if let Some(player) = o.attacking {
        Target::Player(player)
    } else {
        return Some(());
    };
    let power = game.power_toughness(attacker).0;
    deal_damage(game, attacker, defender, power, false);
    Some(())
}
