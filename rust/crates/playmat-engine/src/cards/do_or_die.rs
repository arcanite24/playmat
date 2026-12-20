//! Do or Die: "Separate all creatures target player controls into two piles. Destroy all creatures in the pile of
//! that player's choice. They can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DoOrDie.DoOrDieEffect", apply)];

/// The controller puts any number of target player's creatures into the first pile and the rest go into the second
/// pile; the target player chooses a pile to destroy (they cannot be regenerated).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let all: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == target_player && game.has_type(p, CardType::Creature))
        .collect();
    let pile1 = choose_cards(game, d, you, &all, &all, 0, usize::MAX, "creatures to put in the first pile")?;
    let pile2: Vec<ObjId> = all.into_iter().filter(|id| !pile1.contains(id)).collect();
    let destroy_first = choose_use(game, d, target_player, "Choose a pile to destroy.")?;
    let chosen = if destroy_first { pile1 } else { pile2 };
    for p in chosen {
        if game.obj(p).zone == Zone::Battlefield {
            destroy_with(game, p, false);
        }
    }
    Some(())
}
