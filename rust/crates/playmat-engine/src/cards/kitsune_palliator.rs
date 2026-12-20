//! Kitsune Palliator: "{T}: Prevent the next 1 damage that would be dealt to each creature and each player this
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KitsunePalliator.KitsunePalliatorEffect", apply)];

/// Adds a 1-damage prevention shield until end of turn for each creature on the battlefield and each living player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let controller = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature))
        .collect();
    for p in creatures {
        let zcc = game.obj(p).zcc;
        game.prevent_to_target.push((Target::Obj(p), zcc, 1, false, src));
    }
    let seats = game.seats();
    for offset in 0..seats {
        let seat = (controller + offset) % seats;
        if !game.player(seat).lost {
            game.prevent_to_target.push((Target::Player(seat), 0, 1, false, src));
        }
    }
    Some(())
}
