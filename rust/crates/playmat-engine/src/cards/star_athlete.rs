//! Star Athlete: "Whenever this creature attacks, choose up to one target nonland permanent. Its controller may
//! sacrifice it. If they don't, this creature deals 5 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StarAthlete.StarAthleteEffect", apply)];

/// Asks the target nonland permanent's controller whether to sacrifice it; if they don't, deals 5 damage to them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let player = game.obj(perm).controller;
    let can_sac = !game.obj(perm).phased_out;
    let sacrificed = if can_sac {
        let message = format!("Sacrifice {} or take 5 damage?", game.obj(perm).name());
        if choose_use(game, d, player, &message)? {
            let zcc = game.obj(perm).zcc;
            sacrifice(game, perm);
            game.obj(perm).zone != Zone::Battlefield || game.obj(perm).zcc != zcc
        } else {
            false
        }
    } else {
        false
    };
    if !sacrificed {
        deal_damage(game, cx.source_id(), Target::Player(player), 5, false);
    }
    Some(())
}
