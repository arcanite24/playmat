//! Sculpted Sunburst: "Choose a creature you control, then each opponent chooses a creature they control with equal
//! or lesser power. If you chose a creature this way, exile each creature not chosen by any player this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SculptedSunburst.SculptedSunburstEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mine: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    if mine.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &mine, &mine, 1, 1, &rule)?;
    let Some(&my_creature) = chosen.first() else { return Some(()) };
    if game.obj(my_creature).zone != Zone::Battlefield {
        return Some(());
    }
    let max_power = game.power_toughness(my_creature).0;
    let mut keep: Vec<ObjId> = vec![my_creature];
    for opp in game.opponents_of(you) {
        let cands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                game.obj(id).controller == opp
                    && game.has_type(id, CardType::Creature)
                    && game.power_toughness(id).0 <= max_power
            })
            .collect();
        if cands.is_empty() {
            continue;
        }
        let pick = choose_cards(game, d, opp, &cands, &cands, 1, 1, &rule)?;
        keep.extend(pick);
    }
    let to_exile: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Creature) && !keep.contains(&id))
        .collect();
    for id in to_exile {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Exile);
        }
    }
    Some(())
}
