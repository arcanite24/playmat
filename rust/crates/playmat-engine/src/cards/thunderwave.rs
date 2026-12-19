//! Thunderwave: "Roll a d20. ... 10-19 | You may choose a creature. This spell deals 3 damage to each creature not
//! chosen this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Thunderwave.ThunderwaveEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let yours: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == you && game.has_type(*id, CardType::Creature))
        .collect();
    let chosen = choose_cards(game, d, you, &yours, &yours, 0, 1, &item_rule(game, cx.item))?;
    let spared = chosen.first().copied();
    let all_creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.has_type(*id, CardType::Creature))
        .collect();
    for c in all_creatures {
        if Some(c) != spared {
            deal_damage(game, cx.source_id(), Target::Obj(c), 3, false);
        }
    }
    Some(())
}
