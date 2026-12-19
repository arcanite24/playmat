//! Trial of a Time Lord chapter IV: "Starting with you, each player votes for innocent or guilty. If guilty gets more
//! votes, the owner of each card exiled with Trial of a Time Lord puts that card on the bottom of their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TrialOfATimeLord.TrialOfATimeLordEffect", apply)];

/// Runs the Innocent/Guilty vote starting with the controller. If Guilty strictly wins, puts each card exiled with this
/// Saga on the bottom of its owner's library in random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let mut innocent = 0usize;
    let mut guilty = 0usize;
    for i in 0..n {
        let p = (you + i) % n;
        if game.player(p).lost {
            continue;
        }
        let vote = ask_choice_bool(game, d, p, "Vote for Innocent or Guilty".to_string(), "Innocent", "Guilty")?;
        if vote {
            innocent += 1;
        } else {
            guilty += 1;
        }
    }
    // On a tie, Java's TwoChoiceVote.getMostVoted() contains Boolean.TRUE, so nothing happens.
    if innocent >= guilty {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let mut cards: Vec<ObjId> = Vec::new();
    for (s, z, c) in game.exiled_until_leaves.iter().copied() {
        if s == src
            && (z == zcc || z + 1 == zcc)
            && game.obj(c).zone == Zone::Exile
            && !game.obj(c).token
            && !cards.contains(&c)
        {
            cards.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with.is_some_and(|(s, z)| s == src && (z == zcc || z + 1 == zcc))
            && !game.obj(c).token
            && !cards.contains(&c)
        {
            cards.push(c);
        }
    }
    if !cards.is_empty() {
        if !put_on_library(game, d, you, &cards, false, false) {
            return None;
        }
        game.exiled_until_leaves
            .retain(|(s, z, c)| !(*s == src && (*z == zcc || *z + 1 == zcc) && cards.contains(c)));
    }
    Some(())
}
