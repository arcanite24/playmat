//! Sunflare Shaman: "{1}{R}, {T}: Sunflare Shaman deals X damage to any target and X damage to itself, where X is the
//! number of Elemental cards in your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SunflareShaman.SunflareShamanEffect", apply)];

/// Deals damage equal to the number of Elemental cards in the controller's graveyard to the target and to Sunflare
/// Shaman itself.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let amount = game.player(you).graveyard.iter().filter(|&&c| game.has_subtype(c, "Elemental")).count() as i32;
    if amount <= 0 {
        return Some(());
    }
    if let Some(target) = cx.target(0) {
        deal_damage(game, src, target, amount, false);
    }
    deal_damage(game, src, Target::Obj(src), amount, false);
    Some(())
}
