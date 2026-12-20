//! Lord of the Pit: "At the beginning of your upkeep, sacrifice a creature other than Lord of the Pit. If you can't,
//! Lord of the Pit deals 7 damage to you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LordOfThePit.LordOfThePitEffect", apply)];

/// Sacrifices another creature you control if able; otherwise deals 7 damage to you.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| p != src && game.obj(p).controller == you && game.has_type(p, CardType::Creature))
        .collect();
    if !pool.is_empty() {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, you, &pool, &pool, 1, 1, &rule)?;
        if let Some(&p) = chosen.first() {
            if game.obj(p).zone == Zone::Battlefield {
                sacrifice(game, p);
            }
        }
    } else {
        deal_damage(game, src, Target::Player(you), 7, false);
    }
    Some(())
}
