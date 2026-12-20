//! Liege of the Pit: "At the beginning of your upkeep, sacrifice a creature other than this creature. If you can't,
//! this creature deals 7 damage to you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LiegeOfThePit.LiegeOfThePitEffect", apply)];

/// Forces the controller to sacrifice another creature they control, or deals 7 damage to them from the source.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let on_bf = cx.source_on_battlefield(game);
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature) && (!on_bf || o != src))
        .collect();
    if others.is_empty() {
        deal_damage(game, src, Target::Player(you), 7, false);
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let picked = choose_cards(game, d, you, &others, &others, 1, 1, &rule)?;
    if let Some(&target) = picked.first() {
        if game.obj(target).zone == Zone::Battlefield {
            sacrifice(game, target);
        }
    }
    Some(())
}
