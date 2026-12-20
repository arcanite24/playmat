//! Ooze Garden: "{1}{G}, Sacrifice a non-Ooze creature: Create an X/X green Ooze creature token, where X is the
//! sacrificed creature's power. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("OozeGarden.OozeGardenCreateTokenEffect", apply).tokens(&["OozeToken"])];

/// Creates an X/X green Ooze creature token where X is the sacrificed creature's power as it left the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let value = cx.item.sacrificed_stats[0];
    if let Some(token) = cx.tokens.first() {
        let e = EffectDef::CreateXXTokenEffect {
            token: token.clone(),
            amount: crate::card::Amount::Fixed(value),
        };
        cx.run(game, d, &[e]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
