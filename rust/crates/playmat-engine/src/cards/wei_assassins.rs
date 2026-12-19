//! Wei Assassins: "When this creature enters, target opponent chooses a creature they control. Destroy it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WeiAssassins.WeiAssassinsEffect", apply)];

/// Has the target opponent choose a creature they control and destroys it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == opp && game.has_type(p, CardType::Creature))
        .collect();
    if !creatures.is_empty() {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, opp, &creatures, &creatures, 1, 1, &rule)?;
        if let Some(&c) = chosen.first() {
            if game.obj(c).zone == Zone::Battlefield {
                destroy(game, c);
            }
        }
    }
    Some(())
}
