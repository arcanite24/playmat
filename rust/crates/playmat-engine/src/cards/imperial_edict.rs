//! Imperial Edict: "Target opponent chooses a creature they control. Destroy it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ImperialEdict.ImperialEdictEffect", apply)];

/// Target opponent chooses a creature they control, then that creature is destroyed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == opp && game.has_type(o, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let picked = choose_cards(game, d, opp, &possible, &possible, 1, 1, &rule)?;
    if let Some(&o) = picked.first() {
        if game.obj(o).zone == Zone::Battlefield {
            destroy(game, o);
        }
    }
    Some(())
}
