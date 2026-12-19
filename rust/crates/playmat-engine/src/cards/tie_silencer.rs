//! TIE Silencer: "Whenever TIE Silencer attacks, it deals 1 damage to defending player and 1 damage to up to one
//! target creature that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TIESilencer.TIESilencerEffect", apply)];

/// Deals 1 damage to the defending player and 1 damage to the optional targeted creature if it is still on the
/// battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(defender) = game.obj(src).attacking else {
        return Some(());
    };
    deal_damage(game, src, Target::Player(defender), 1, false);
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield {
            deal_damage(game, src, Target::Obj(target), 1, false);
        }
    }
    Some(())
}
