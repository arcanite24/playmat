//! Volcanic Eruption: "Destroy X target Mountains. Volcanic Eruption deals damage to each creature and each player
//! equal to the number of Mountains put into a graveyard this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VolcanicEruption.VolcanicEruptionEffect", apply)];

/// Destroys each targeted Mountain and counts how many end up in a graveyard; if any, deals that much damage to
/// each creature and each player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut destroyed = 0i32;
    for id in cx.objs(0) {
        if game.obj(id).zone == Zone::Battlefield {
            destroy_with(game, id, true);
            if game.obj(id).zone == Zone::Graveyard {
                destroyed += 1;
            }
        }
    }
    if destroyed > 0 {
        let src = cx.source_id();
        let creatures: Vec<ObjId> =
            game.battlefield.iter().copied().filter(|&o| game.has_type(o, CardType::Creature)).collect();
        for c in creatures {
            deal_damage(game, src, Target::Obj(c), destroyed, false);
        }
        let you = cx.controller();
        let seats = game.seats();
        for i in 0..seats {
            let p = (you + i) % seats;
            if !game.player(p).lost {
                deal_damage(game, src, Target::Player(p), destroyed, false);
            }
        }
    }
    Some(())
}
