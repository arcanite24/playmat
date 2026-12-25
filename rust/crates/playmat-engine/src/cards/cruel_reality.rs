//! Cruel Reality: "At the beginning of enchanted player's upkeep, that player sacrifices a creature or planeswalker.
//! If the player can't, they lose 5 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CruelReality.CruelRealityEffect", apply)];

/// The enchanted player chooses and sacrifices a creature or planeswalker they control; if they can't, they lose 5
/// life
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(cursed) = cx.player(0) else { return Some(()) };
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| {
            let obj = game.obj(*o);
            obj.controller == cursed
                && !obj.phased_out
                && !cant_be_sacrificed(game, *o)
                && (game.has_type(*o, CardType::Creature) || game.has_type(*o, CardType::Planeswalker))
        })
        .collect();
    if !possible.is_empty() {
        if let Some(&chosen) = choose_cards(game, d, cursed, &possible, &possible, 1, 1, "sacrifice")?.first() {
            if game.obj(chosen).zone == Zone::Battlefield {
                sacrifice(game, chosen);
                if game.obj(chosen).zone != Zone::Battlefield {
                    return Some(());
                }
            }
        }
    }
    lose_life_by(game, cursed, 5, Some(cx.source_id()), false);
    Some(())
}
