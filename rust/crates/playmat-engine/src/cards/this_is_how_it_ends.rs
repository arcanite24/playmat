//! This Is How It Ends: "Target creature's owner shuffles it into their library, then faces a villainous choice --
//! They lose 5 life, or they shuffle another creature they own into their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThisIsHowItEnds.ThisIsHowItEndsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.obj(0).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| match t {
            Target::Obj(o) => Some(*o),
            Target::Player(_) => None,
        })
    });
    let Some(target) = target else { return Some(()) };
    let owner = game.obj(target).owner;
    if game.player(owner).lost {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let msg = "You lose 5 life? (Otherwise you shuffle a creature you own into your library)";
    if choose_use(game, d, owner, msg)? {
        lose_life(game, owner, 5);
    } else {
        let owned: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| game.obj(*id).owner == owner && game.has_type(*id, CardType::Creature))
            .collect();
        if !owned.is_empty() {
            let chosen = choose_cards(game, d, owner, &owned, &owned, 1, 1, &rule)?;
            if !chosen.is_empty() {
                for c in chosen {
                    to_library(game, c, true);
                }
                let mut library = std::mem::take(&mut game.player_mut(owner).library);
                game.rng.shuffle(&mut library);
                game.player_mut(owner).library = library;
            }
        }
    }
    Some(())
}
