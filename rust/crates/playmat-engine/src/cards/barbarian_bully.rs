//! Barbarian Bully: "Discard a card at random: Barbarian Bully gets +2/+2 until end of turn unless a player has
//! Barbarian Bully deal 4 damage to them. Activate only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BarbarianBully.BarbarianBullyEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let you = cx.controller();
    let n = game.seats();
    let name = game.obj(src).name().to_string();
    let mut cost_paid = false;
    for k in 0..n {
        let p = (you + k) % n;
        if game.player(p).lost {
            continue;
        }
        let msg = format!("Have {name} deal 4 damage to you?");
        if choose_use(game, d, p, &msg)? {
            deal_damage(game, src, Target::Player(p), 4, false);
            cost_paid = true;
        }
    }
    if !cost_paid {
        boost(game, src, 2, 2, Duration::EndOfTurn);
    }
    Some(())
}
