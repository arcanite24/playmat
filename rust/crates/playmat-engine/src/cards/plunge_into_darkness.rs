//! Plunge into Darkness: "Sacrifice any number of creatures, then you gain 3 life for each sacrificed creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlungeIntoDarkness.PlungeIntoDarknessLifeEffect", apply)];

/// Lets you sacrifice any number of creatures, then gains 3 life for each creature actually sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == controller && game.has_type(*id, CardType::Creature))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, controller, &creatures, &creatures, 0, usize::MAX, &rule)?;
    let mut num_sacrificed = 0i32;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield && game.obj(id).controller == controller {
            let before_zcc = game.obj(id).zcc;
            sacrifice(game, id);
            if game.obj(id).zone != Zone::Battlefield || game.obj(id).zcc != before_zcc {
                num_sacrificed += 1;
            }
        }
    }
    if num_sacrificed > 0 {
        gain_life(game, controller, 3 * num_sacrificed);
    }
    Some(())
}
