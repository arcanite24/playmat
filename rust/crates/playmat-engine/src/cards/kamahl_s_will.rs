//! Kamahl's Will: "Choose target creature you don't control. Each creature you control deals damage equal to its
//! power to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KamahlsWill.KamahlsWillEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&c| game.obj(c).controller == you && game.has_type(c, CardType::Creature))
        .collect();
    for creature in creatures {
        let power = game.power_toughness(creature).0;
        if power < 1 {
            continue;
        }
        deal_damage(game, creature, Target::Obj(target), power, false);
    }
    Some(())
}
