//! Truth or Consequences: "Secret council - Each player secretly votes for truth or consequences, then those votes
//! are revealed. You draw cards equal to the number of truth votes. Then choose an opponent at random. Truth or
//! Consequences deals 3 damage to that player for each consequences vote."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TruthOrConsequences.TruthOrConsequencesEffect", apply)];

/// Collects secret votes for Truth or Consequences from all living players, reveals them, draws cards equal to Truth
/// votes, picks a living opponent at random, and deals 3 damage per Consequences vote to that opponent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut votes: Vec<(Seat, bool)> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let vote_truth = ask_choice_bool(
            game,
            d,
            p,
            "Vote for truth or consequences".into(),
            "Truth (draw card)",
            "Consequences (deal damage)",
        )?;
        votes.push((p, vote_truth));
    }
    let mut truth_count = 0usize;
    let mut consequences_count = 0i32;
    for &(p, vote_truth) in &votes {
        if vote_truth {
            truth_count += 1;
            log::inform(game, format!("{} voted for Truth (draw card)", log::player(p)));
        } else {
            consequences_count += 1;
            log::inform(game, format!("{} voted for Consequences (deal damage)", log::player(p)));
        }
    }
    if truth_count > 0 {
        draw(game, you, truth_count);
    }
    let opps: Vec<Seat> = (0..seats).filter(|&p| p != you && !game.player(p).lost).collect();
    if !opps.is_empty() {
        let idx = if opps.len() > 1 { game.rng.next_int_bound(opps.len() as i32) as usize } else { 0 };
        let opponent = opps[idx];
        log::inform(game, format!("{} has been chosen at random.", log::player(opponent)));
        if consequences_count > 0 {
            deal_damage(game, cx.source_id(), Target::Player(opponent), 3 * consequences_count, false);
        }
    }
    Some(())
}
