//! Pillar Tombs of Aku: "At the beginning of each player's upkeep, that player may sacrifice a creature. If that
//! player doesn't, they lose 5 life and you sacrifice Pillar Tombs of Aku."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PillarTombsOfAku.PillarTombsOfAkuEffect", apply)];

/// Offers the active player to sacrifice a creature; otherwise they lose 5 life and Pillar Tombs of Aku is sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = cx.player(0).or(game.active) else { return Some(()) };
    if choose_use(game, d, active, "Sacrifice a creature?")? {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                !game.obj(o).phased_out && game.obj(o).controller == active && game.has_type(o, CardType::Creature)
            })
            .collect();
        if !creatures.is_empty() {
            let rule = item_rule(game, cx.item);
            let picked = choose_cards(game, d, active, &creatures, &creatures, 1, 1, &rule)?;
            if let Some(&c) = picked.first() {
                if game.obj(c).zone == Zone::Battlefield {
                    sacrifice(game, c);
                    return Some(());
                }
            }
        }
    }
    lose_life(game, active, 5);
    if cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
