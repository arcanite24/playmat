//! Mob Verdict: "Secret council -- Each player secretly votes for another player, then those votes are revealed. For
//! each vote an opponent received, Mob Verdict deals 2 damage to that player and each creature that player controls.
//! For each vote you received, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MobVerdict.MobVerdictEffect", apply)];

/// Each player in range secretly votes for another player, votes are logged, each opponent takes 2 damage per vote
/// received (along with each creature they control), and the controller draws a card per vote received.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect();
    let mut votes: Vec<(Seat, Seat)> = Vec::new();
    for &voter in &players {
        let others: Vec<Seat> = players.iter().copied().filter(|&p| p != voter).collect();
        if others.is_empty() {
            continue;
        }
        let chosen = loop {
            match ask(game, d, voter, &Query::Target { players: others.clone(), objs: Vec::new(), required: true }) {
                Answer::Player(p) if others.contains(&p) => break p,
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
    let src = cx.source_id();
    for &p in &players {
        if p == you {
            continue;
        }
        let count = votes.iter().filter(|&&(_, target)| target == p).count() as i32;
        if count < 1 {
            continue;
        }
        let dmg = 2 * count;
        deal_damage(game, src, Target::Player(p), dmg, false);
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == p && game.has_type(o, CardType::Creature))
            .collect();
        for c in creatures {
            deal_damage(game, src, Target::Obj(c), dmg, false);
        }
    }
    let you_votes = votes.iter().filter(|&&(_, target)| target == you).count();
    if you_votes > 0 {
        draw(game, you, you_votes);
    }
    Some(())
}
