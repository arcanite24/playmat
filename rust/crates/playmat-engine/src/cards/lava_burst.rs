//! Lava Burst: "Lava Burst deals X damage to any target. If Lava Burst would deal damage to a creature, that damage
//! can't be prevented or dealt instead to another permanent or player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LavaBurst.LavaBurstEffect", apply)];

/// Deals X damage to any target, disabling prevention and redirection when the target is a creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let damage = cx.item.x;
    match cx.target(0) {
        Some(Target::Player(p)) => {
            deal_damage(game, cx.source_id(), Target::Player(p), damage, false);
        }
        Some(Target::Obj(o)) if game.obj(o).zone == Zone::Battlefield => {
            if game.has_type(o, CardType::Creature) {
                let prev_no_prev = game.no_prevention_turn;
                let prev_redir = std::mem::take(&mut game.redirect_from_source);
                let turn = game.turn;
                game.no_prevention_turn = Some(turn);
                deal_damage(game, cx.source_id(), Target::Obj(o), damage, false);
                game.no_prevention_turn = prev_no_prev;
                game.redirect_from_source = prev_redir;
            } else {
                deal_damage(game, cx.source_id(), Target::Obj(o), damage, false);
            }
        }
        _ => {}
    }
    Some(())
}
