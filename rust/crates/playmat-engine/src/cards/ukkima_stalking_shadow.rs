//! Ukkima, Stalking Shadow: "When Ukkima leaves the battlefield, it deals X damage to target player and you gain X life,
//! where X is its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UkkimaStalkingShadow.UkkimaStalkingShadowEffect", apply)];

/// Deals damage equal to Ukkima's power (using last known information if it left the battlefield) to the target player,
/// and the controller gains that much life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let power = if cx.source_on_battlefield(game) {
        game.power_toughness(src).0
    } else {
        cx.item.lki_power.or(game.obj(src).power_lki).unwrap_or_else(|| game.power_toughness(src).0)
    };
    if power <= 0 {
        return Some(());
    }
    if let Some(target_player) = cx.player(0) {
        deal_damage(game, src, Target::Player(target_player), power, false);
    }
    gain_life(game, cx.controller(), power);
    Some(())
}
