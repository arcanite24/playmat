//! Fell Beast's Shriek: "Each opponent chooses a creature they control. Tap and goad the chosen creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FellBeastsShriek.FellBeastsShriekEffect", apply)];

/// Has each opponent choose a creature they control, then taps and goads all chosen creatures until your next turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let rule = item_rule(game, cx.item);
    let mut chosen_all = Vec::new();
    for opp in game.opponents_of(controller) {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| game.obj(p).controller == opp && game.has_type(p, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, opp, &creatures, &creatures, 1, 1, &rule)?;
        if let Some(&c) = chosen.first() {
            chosen_all.push(c);
        }
    }
    for p in chosen_all {
        if game.obj(p).zone == Zone::Battlefield {
            tap(game, p);
            let zcc = game.obj(p).zcc;
            game.goaded.push((p, zcc, controller));
        }
    }
    Some(())
}
