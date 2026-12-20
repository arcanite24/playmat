//! Crater Hellion: "When Crater Hellion enters the battlefield, it deals 4 damage to each other creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CraterHellion.CraterHellionEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if p != src
            && game.obj(p).zone == Zone::Battlefield
            && !game.obj(p).phased_out
            && game.has_type(p, CardType::Creature)
        {
            deal_damage(game, src, Target::Obj(p), 4, false);
        }
    }
    Some(())
}
