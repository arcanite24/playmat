//! Pollenbright Wings: "Enchant creature. Enchanted creature has flying. Whenever enchanted creature deals combat
//! damage to a player, create that many 1/1 green Saproling creature tokens."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PollenbrightWings.PollenbrightWingsAbility",
        "new DealsDamageToAPlayerAttachedTriggeredAbility(new PollenbrightWingsEffect(), \"enchanted creature\", false, false, true)",
        any_batch,
    ),
    Handler::effect("PollenbrightWings.PollenbrightWingsEffect", apply).tokens(&["SaprolingToken"]),
];

/// Creates 1/1 green Saproling tokens equal to the combat damage dealt (`cx.item.x`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let damage = cx.item.x;
    if damage > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, damage);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
