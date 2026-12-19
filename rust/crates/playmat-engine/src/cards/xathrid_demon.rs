//! Xathrid Demon:
//! "Flying, trample
//! At the beginning of your upkeep, sacrifice a creature other than Xathrid Demon, then each opponent loses life equal
//! to the sacrificed creature's power. If you can't sacrifice a creature, tap Xathrid Demon and you lose 7 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("XathridDemon.XathridDemonEffect", apply)];

/// Sacrifices another controlled creature and makes each opponent lose life equal to its power; otherwise taps
/// this source and its controller loses 7 life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| *id != src && game.obj(*id).controller == controller && game.has_type(*id, CardType::Creature))
        .collect();
    if !others.is_empty() {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, controller, &others, &others, 1, 1, &rule)?;
        if let Some(&perm) = chosen.first() {
            if game.obj(perm).zone == Zone::Battlefield {
                let amount = game.power_toughness(perm).0;
                sacrifice(game, perm);
                if amount > 0 {
                    for opp in 0..game.seats() {
                        if opp != controller && !game.player(opp).lost {
                            lose_life_by(game, opp, amount, Some(src), false);
                        }
                    }
                }
            }
        }
    } else {
        if cx.source_on_battlefield(game) {
            tap(game, src);
        }
        lose_life_by(game, controller, 7, Some(src), false);
    }
    Some(())
}
