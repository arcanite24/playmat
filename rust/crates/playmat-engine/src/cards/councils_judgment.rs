//! Council's Judgment: "Will of the council - Starting with you, each player votes for a nonland permanent you
//! don't control. Exile each permanent with the most votes or tied for most votes."
//! (`CouncilsJudgmentEffect`, `CouncilsJudgmentVote`)

use super::*;
use std::collections::HashMap;

pub const HANDLERS: &[Handler] = &[Handler::effect("CouncilsJudgment.CouncilsJudgmentEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.zone == Zone::Battlefield && o.controller != you && !game.has_type(id, CardType::Land)
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let mut votes: HashMap<ObjId, usize> = HashMap::new();
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let chosen = choose_cards(
            game,
            d,
            p,
            &candidates,
            &candidates,
            1,
            1,
            "Vote for a nonland permanent to exile",
        )?;
        if let Some(&id) = chosen.first() {
            *votes.entry(id).or_insert(0) += 1;
        }
    }
    let max_votes = votes.values().copied().max().unwrap_or(0);
    if max_votes == 0 {
        return Some(());
    }
    let to_exile: Vec<ObjId> = votes
        .into_iter()
        .filter_map(|(id, count)| (count == max_votes).then_some(id))
        .collect();
    for id in to_exile {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Exile);
        }
    }
    Some(())
}
