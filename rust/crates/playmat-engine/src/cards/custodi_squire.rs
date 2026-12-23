//! Custodi Squire: "Flying. Will of the council - When Custodi Squire enters, starting with you, each player votes
//! for an artifact, creature, or enchantment card in your graveyard. Return each card with the most votes or tied for
//! most votes to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CustodiSquire.CustodiSquireVoteEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let eligible: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&id| {
            let def = &game.obj(id).def;
            def.is(CardType::Artifact) || def.is(CardType::Creature) || def.is(CardType::Enchantment)
        })
        .collect();
    if eligible.is_empty() {
        return Some(());
    }
    let seats = game.seats();
    let mut votes: Vec<(ObjId, usize)> = Vec::new();
    for offset in 0..seats {
        let voter = (you + offset) % seats;
        if game.player(voter).lost {
            continue;
        }
        let chosen = choose_cards(
            game,
            d,
            voter,
            &eligible,
            &eligible,
            1,
            1,
            "artifact, creature, or enchantment card in graveyard to vote for",
        )?;
        if let Some(&card) = chosen.first() {
            if let Some(entry) = votes.iter_mut().find(|(c, _)| *c == card) {
                entry.1 += 1;
            } else {
                votes.push((card, 1));
            }
        }
    }
    let max_votes = votes.iter().map(|(_, n)| *n).max().unwrap_or(0);
    if max_votes == 0 {
        return Some(());
    }
    let winners: Vec<ObjId> = votes.into_iter().filter(|(_, n)| *n == max_votes).map(|(c, _)| c).collect();
    for card in winners {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
