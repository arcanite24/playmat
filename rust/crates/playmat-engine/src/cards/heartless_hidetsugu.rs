//! Heartless Hidetsugu: "{T}: Heartless Hidetsugu deals damage to each player equal to half that player's life total,
//! rounded down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeartlessHidetsugu.HeartlessHidetsuguDamageEffect", apply)];

/// Deals damage to each living player in turn order equal to half their life total, rounded down.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let source = cx.source_id();
    for i in 0..seats {
        let seat = (controller + i) % seats;
        if game.player(seat).lost {
            continue;
        }
        let damage = game.player(seat).life / 2;
        if damage > 0 {
            deal_damage(game, source, Target::Player(seat), damage, false);
        }
    }
    Some(())
}
