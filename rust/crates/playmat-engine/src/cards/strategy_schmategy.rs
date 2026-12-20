//! Strategy, Schmategy: "Roll a six-sided die. Strategy, Schmategy has the indicated effect.
//! 1 - Do nothing.
//! 2 - Destroy all artifacts.
//! 3 - Destroy all lands.
//! 4 - Strategy, Schmategy deals 3 damage to each creature and each player.
//! 5 - Each player discards their hand and draws seven cards.
//! 6 - Repeat this process two more times."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StrategySchmategy.StrategySchmategyffect", apply)];

/// Rolls a d6 repeatedly (adding two more rolls on each 6) and executes the matching effect for each roll.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut num_times_to_do = 1;
    while num_times_to_do > 0 {
        let amount = roll_die(game, you, 6, src);
        num_times_to_do -= 1;
        match amount {
            2 => {
                let artifacts: Vec<ObjId> = game
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Artifact))
                    .collect();
                for id in artifacts {
                    destroy_with(game, id, true);
                }
            }
            3 => {
                let lands: Vec<ObjId> = game
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Land))
                    .collect();
                for id in lands {
                    destroy_with(game, id, true);
                }
            }
            4 => {
                let creatures: Vec<ObjId> = game
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature))
                    .collect();
                for id in creatures {
                    deal_damage(game, src, Target::Obj(id), 3, false);
                }
                let n = game.seats();
                for offset in 0..n {
                    let p = (you + offset) % n;
                    if !game.player(p).lost {
                        deal_damage(game, src, Target::Player(p), 3, false);
                    }
                }
            }
            5 => {
                let n = game.seats();
                for offset in 0..n {
                    let p = (you + offset) % n;
                    if game.player(p).lost {
                        continue;
                    }
                    let hand = game.player(p).hand.clone();
                    if !hand.is_empty() {
                        for c in hand {
                            discard_card(game, p, c);
                        }
                        game.discarded_cards();
                    }
                }
                for offset in 0..n {
                    let p = (you + offset) % n;
                    if !game.player(p).lost {
                        draw(game, p, 7);
                    }
                }
            }
            6 => {
                num_times_to_do += 2;
            }
            _ => {}
        }
    }
    Some(())
}
