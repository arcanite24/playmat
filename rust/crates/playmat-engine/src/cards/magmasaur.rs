//! Magmasaur: "At the beginning of your upkeep, you may remove a +1/+1 counter from Magmasaur. If you don't, sacrifice
//! Magmasaur and it deals damage equal to the number of +1/+1 counters on it to each creature without flying and each
//! player."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("Magmasaur.MagmasaurEffect", apply)];

/// Offers to remove a +1/+1 counter; otherwise sacrifices Magmasaur and deals damage equal to its +1/+1 counters to
/// each creature without flying and each player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let msg = format!("Remove a +1/+1 counter from {}?", log::object(game, src));
    if choose_use(game, d, you, &msg)? {
        let ob = game.obj_mut(src);
        if ob.counter("+1/+1") > 0 {
            ob.add_counters("+1/+1", -1);
            ob.counters.retain(|(_, k)| *k > 0);
        }
    } else {
        let counters = game.obj(src).counter("+1/+1");
        sacrifice(game, src);
        if counters > 0 {
            let targets: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&p| game.has_type(p, CardType::Creature) && !game.has_ability(p, &AbilityDef::FlyingAbility))
                .collect();
            for p in targets {
                if game.obj(p).zone == Zone::Battlefield {
                    deal_damage(game, src, Target::Obj(p), counters, false);
                }
            }
            for s in 0..game.seats() {
                if !game.player(s).lost {
                    deal_damage(game, src, Target::Player(s), counters, false);
                }
            }
        }
    }
    Some(())
}
