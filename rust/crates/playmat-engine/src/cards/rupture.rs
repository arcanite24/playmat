//! Rupture: "Sacrifice a creature. Rupture deals damage equal to that creature's power to each creature without flying
//! and each player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Rupture.RuptureEffect", apply)];

/// Sacrifices a creature controlled by the spell's controller, then deals damage equal to its power to each creature
/// without flying and each player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, &rule)?;
    let Some(sac) = chosen.first().copied() else { return Some(()) };
    if game.obj(sac).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(sac).0;
    sacrifice(game, sac);
    if power > 0 {
        let targets: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.has_type(o, CardType::Creature) && !game.has_ability(o, &AbilityDef::FlyingAbility))
            .collect();
        for o in targets {
            deal_damage(game, src, Target::Obj(o), power, false);
        }
        for s in 0..game.seats() {
            deal_damage(game, src, Target::Player(s), power, false);
        }
    }
    Some(())
}
