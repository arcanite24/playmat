//! Giant Albatross: "When Giant Albatross dies, you may pay {1}{U}. If you do, for each creature that dealt damage to
//! Giant Albatross this turn, destroy that creature unless its controller pays 2 life. A creature destroyed this way
//! can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GiantAlbatross.GiantAlbatrossEffect", apply)];

/// For each creature that dealt damage to this permanent this turn, destroys it without regeneration unless its
/// controller pays 2 life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let damagers: Vec<ObjId> = game
        .damaged_by_source
        .iter()
        .filter(|(_, target, tzcc)| *target == src && *tzcc == src_zcc)
        .map(|(attacker, _, _)| *attacker)
        .collect();
    if damagers.is_empty() {
        return Some(());
    }
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                game.obj(o).controller == p
                    && game.has_type(o, CardType::Creature)
                    && damagers.contains(&o)
            })
            .collect();
        for creature in creatures {
            if game.obj(creature).zone != Zone::Battlefield {
                continue;
            }
            let msg = format!("Pay 2 life? (Otherwise {} will be destroyed)", game.obj(creature).name());
            let paid = game.player(p).life >= 2
                && choose_use(game, d, p, &msg)?
                && pay_cost(game, d, p, src, &CostDef::PayLifeCost { amount: 2 });
            if !paid {
                destroy_with(game, creature, false);
            }
        }
    }
    Some(())
}
