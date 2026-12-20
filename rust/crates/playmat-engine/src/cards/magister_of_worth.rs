//! Magister of Worth: "Will of the council - When Magister of Worth enters, starting with you, each player votes for
//! grace or condemnation. If grace gets more votes, each player returns each creature card from their graveyard to the
//! battlefield. If condemnation gets more votes or the vote is tied, destroy all creatures other than Magister of
//! Worth."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MagisterOfWorth.MagisterOfWorthEffect", apply)];

const GRACE: &str = "Grace (return from graveyard)";
const CONDEMNATION: &str = "Condemnation (destroy all)";

/// Conducts the grace/condemnation vote; on condemnation win or tie destroys all other creatures, otherwise returns
/// all creature cards from all graveyards to the battlefield under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut grace = 0usize;
    let mut condemnation = 0usize;
    for offset in 0..seats {
        let voter = (you + offset) % seats;
        if game.player(voter).lost {
            continue;
        }
        let vote_grace = choose_use(game, d, voter, &format!("Vote, step {} of {}", offset + 1, seats))?;
        let pick = if vote_grace { GRACE } else { CONDEMNATION };
        if log::kept(game) {
            log::inform(game, format!("{} votes for {}", log::player(voter), pick));
        }
        if vote_grace {
            grace += 1;
        } else {
            condemnation += 1;
        }
    }
    if condemnation >= grace {
        let e: EffectDef = serde_json::from_value(serde_json::json!({
            "class": "DestroyAllEffect",
            "filter": [{"p": "type", "t": "CREATURE"}, {"p": "another"}]
        }))
        .ok()?;
        cx.run(game, d, &[e]);
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    let mut cards = Vec::new();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        for c in game.player(p).graveyard.iter().copied() {
            if game.obj(c).def.is(CardType::Creature) {
                cards.push(c);
            }
        }
    }
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            let owner = game.obj(c).owner;
            put_onto_battlefield(game, d, c, owner);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
