//! Pair o' Dice Lost: "Roll two six-sided dice. Return any number of cards with total mana value X or less from your
//! graveyard to your hand, where X is the total of those results. Exile Pair o' Dice Lost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PairODiceLost.PairODiceLostEffect", apply)];

/// Rolls two d6, lets the controller choose any number of cards from their graveyard with total mana value at most the
/// sum of the rolls, and returns them to hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let first = roll_die(game, you, 6, src);
    let second = roll_die(game, you, 6, src);
    let total = first + second;
    let gy = game.player(you).graveyard.clone();
    let mut chosen: Vec<ObjId> = Vec::new();
    let mut chosen_mv = 0i32;
    loop {
        let left: Vec<ObjId> = gy
            .iter()
            .copied()
            .filter(|c| !chosen.contains(c) && chosen_mv + game.obj(*c).def.mana_value() as i32 <= total)
            .collect();
        let prev_progress = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: true,
        });
        let answer = ask(game, d, you, &Query::Cards { objs: left.clone(), required: false });
        game.target_progress = prev_progress;
        match answer {
            Answer::Obj(o) if chosen.contains(&o) => {
                chosen.retain(|c| *c != o);
                chosen_mv -= game.obj(o).def.mana_value() as i32;
            }
            Answer::Obj(o) if left.contains(&o) => {
                chosen.push(o);
                chosen_mv += game.obj(o).def.mana_value() as i32;
                let any_more = gy
                    .iter()
                    .any(|c| !chosen.contains(c) && chosen_mv + game.obj(*c).def.mana_value() as i32 <= total);
                if !any_more {
                    break;
                }
            }
            Answer::Stop => return None,
            Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }
    for c in chosen {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
