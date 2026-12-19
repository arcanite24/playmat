//! Trap the Trespassers: "Secret council - Each player secretly votes for a creature you don't control, then those
//! votes are revealed. For each creature with one or more votes, put that many stun counters on it, then tap it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TrapTheTrespassers.TrapTheTrespassersEffect", apply)];

/// Each alive player in turn order secretly votes for a creature the controller does not control (not targeting).
/// After logging all votes, puts that many stun counters on each voted creature and taps it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opp_creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller != you && game.has_type(o, CardType::Creature))
        .collect();
    if opp_creatures.is_empty() {
        return Some(());
    }
    let seats = game.seats();
    let players: Vec<Seat> = (0..seats).map(|i| (you + i) % seats).filter(|&p| !game.player(p).lost).collect();
    let mut votes: Vec<(Seat, ObjId)> = Vec::new();
    for &voter in &players {
        let chosen = choose_cards(game, d, voter, &opp_creatures, &opp_creatures, 1, 1, "")?;
        if let Some(&creature) = chosen.first() {
            votes.push((voter, creature));
        }
    }
    if log::kept(game) {
        for &(voter, creature) in &votes {
            log::inform(game, format!("{} voted for {}", log::player(voter), log::object(game, creature)));
        }
    }
    let mut counts: Vec<(ObjId, i32)> = Vec::new();
    for &(_, creature) in &votes {
        if let Some((_, count)) = counts.iter_mut().find(|(id, _)| *id == creature) {
            *count += 1;
        } else {
            counts.push((creature, 1));
        }
    }
    for (creature, count) in counts {
        if game.obj(creature).zone == Zone::Battlefield {
            add_counters_by(game, creature, "stun", count, Some(you));
            tap(game, creature);
        }
    }
    Some(())
}
