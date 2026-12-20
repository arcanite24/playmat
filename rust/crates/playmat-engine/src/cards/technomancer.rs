//! Technomancer: "When Technomancer enters the battlefield, mill three cards, then return any number of artifact
//! creature cards with total mana value 6 or less from your graveyard to the battlefield."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("Technomancer.TechnomancerEffect", apply)];

/// Lets the controller choose any number of artifact creature cards with total mana value 6 or less from their
/// graveyard and puts them onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Artifact) && game.has_type(c, CardType::Creature))
        .collect();
    let mut chosen: Vec<ObjId> = Vec::new();
    let mut used = 0i32;
    loop {
        let left: Vec<ObjId> = possible
            .iter()
            .copied()
            .filter(|c| !chosen.contains(c) && used + game.obj(*c).def.mana_value() as i32 <= 6)
            .collect();
        if !chosen.is_empty() && left.is_empty() {
            break;
        }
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
                used -= game.obj(o).def.mana_value() as i32;
            }
            Answer::Obj(o) if left.contains(&o) => {
                chosen.push(o);
                used += game.obj(o).def.mana_value() as i32;
            }
            Answer::Stop => return None,
            Answer::Bool(_) => break,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, PutCards::Battlefield) {
        return None;
    }
    Some(())
}
