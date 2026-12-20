//! Thrakkus the Butcher: "Whenever Thrakkus the Butcher attacks, double the power of each Dragon you control until
//! end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThrakkusTheButcher.ThrakkusTheButcherEffect", apply)];

/// Gives each Dragon creature you control +X/+0 until end of turn, where X is its current power.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let dragons: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).controller == you
                && game.has_type(id, CardType::Creature)
                && game.has_subtype(id, "Dragon")
        })
        .collect();
    for id in dragons {
        let power = game.power_toughness(id).0;
        if power != 0 {
            boost(game, id, power, 0, Duration::EndOfTurn);
        }
    }
    Some(())
}
