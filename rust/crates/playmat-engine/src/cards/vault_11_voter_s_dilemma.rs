//! Vault 11: Voter's Dilemma chapters II and III: "Each player secretly votes for up to one creature, then those votes
//! are revealed. If no creature got votes, each player draws a card. Otherwise, destroy each creature with the most
//! votes or tied for most votes."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Vault11VotersDilemma.Vault11VotersDilemmaEffect", apply)];

/// Each living player in range starting with the controller votes for up to one creature. If no creature received a
/// vote, each player draws a card; otherwise destroys each creature tied for the most votes.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&s| !game.player(s).lost).collect();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.has_type(p, CardType::Creature))
        .collect();
    let mut tallies: Vec<(ObjId, usize)> = Vec::new();
    for &p in &players {
        let chosen = choose_cards(game, d, p, &creatures, &creatures, 0, 1, "Vote for up to one creature (to exile)")?;
        if let Some(&c) = chosen.first() {
            if let Some(entry) = tallies.iter_mut().find(|(id, _)| *id == c) {
                entry.1 += 1;
            } else {
                tallies.push((c, 1));
            }
        }
    }
    let Some(max_votes) = tallies.iter().map(|(_, count)| *count).max() else {
        for p in players {
            draw(game, p, 1);
        }
        return Some(());
    };
    for (c, count) in tallies {
        if count == max_votes && game.obj(c).zone == Zone::Battlefield {
            destroy(game, c);
        }
    }
    Some(())
}
