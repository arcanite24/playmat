//! Ashling the Pilgrim: "{1}{R}: Put a +1/+1 counter on Ashling the Pilgrim. If this is the third time this ability
//! has resolved this turn, remove all +1/+1 counters from Ashling the Pilgrim, and it deals that much damage to each
//! creature and each player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AshlingThePilgrim.AshlingThePilgrimEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let removed = game.obj(src).counter("+1/+1");
    game.obj_mut(src).counters.retain(|(n, _)| n != "+1/+1");
    if removed > 0 {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| !game.obj(*o).phased_out && game.has_type(*o, CardType::Creature))
            .collect();
        for c in creatures {
            deal_damage(game, src, Target::Obj(c), removed, false);
        }
        let seats = game.seats();
        for k in 0..seats {
            let s = (cx.controller() + k) % seats;
            if !game.player(s).lost {
                deal_damage(game, src, Target::Player(s), removed, false);
            }
        }
    }
    Some(())
}
