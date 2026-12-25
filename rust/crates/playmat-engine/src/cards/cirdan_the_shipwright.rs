//! Cirdan the Shipwright: "Secret council - Whenever Cirdan the Shipwright enters or attacks, each
//! player secretly votes for a player, then those votes are revealed. Each player draws a card for
//! each vote they received. Each player who received no votes may put a permanent card from their
//! hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CirdanTheShipwright.CirdanTheShipwrightEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect();
    let mut votes: Vec<(Seat, Seat)> = Vec::new();
    for &voter in &players {
        if players.is_empty() {
            continue;
        }
        let chosen = loop {
            match ask(game, d, voter, &Query::Target { players: players.clone(), objs: Vec::new(), required: true }) {
                Answer::Player(p) if players.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        votes.push((voter, chosen));
    }
    if log::kept(game) {
        for &(voter, target) in &votes {
            log::inform(game, format!("{} voted for {}", log::player(voter), log::player(target)));
        }
    }
    for &p in &players {
        let count = votes.iter().filter(|&&(_, target)| target == p).count();
        if count > 0 {
            dredge_or_draw(game, d, p, count);
            if d.stopped() {
                return None;
            }
        }
    }
    let mut to_put: Vec<(Seat, ObjId)> = Vec::new();
    for &p in &players {
        let count = votes.iter().filter(|&&(_, target)| target == p).count();
        if count > 0 {
            continue;
        }
        let hand = game.player(p).hand.clone();
        let perms: Vec<ObjId> = hand
            .iter()
            .copied()
            .filter(|&c| {
                let def = &game.obj(c).def;
                def.is(CardType::Artifact)
                    || def.is(CardType::Battle)
                    || def.is(CardType::Creature)
                    || def.is(CardType::Enchantment)
                    || def.is(CardType::Land)
                    || def.is(CardType::Planeswalker)
            })
            .collect();
        if perms.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &hand, &perms, 0, 1, "permanent card to put onto the battlefield")?;
        if let Some(&card) = chosen.first() {
            to_put.push((p, card));
        }
    }
    for (p, card) in to_put {
        if game.obj(card).zone == Zone::Hand {
            put_onto_battlefield(game, d, card, p);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
