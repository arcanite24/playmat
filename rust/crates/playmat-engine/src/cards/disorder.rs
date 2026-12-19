//! Disorder: "Disorder deals 2 damage to each white creature and each player who controls a white creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Disorder.DisorderEffect", apply)];

/// Deals 2 noncombat damage to each distinct player who controls an active white creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut players: Vec<Seat> = Vec::new();
    for p in game.battlefield.iter().copied() {
        let o = game.obj(p);
        if !o.phased_out
            && game.has_type(p, CardType::Creature)
            && game.colors(p).contains(&Color::W)
            && !players.contains(&o.controller)
        {
            players.push(o.controller);
        }
    }
    let src = cx.source_id();
    for seat in players {
        deal_damage(game, src, Target::Player(seat), 2, false);
    }
    Some(())
}
