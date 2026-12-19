//! Lash Out: "Lash Out deals 3 damage to target creature. Clash with an opponent. If you win, Lash Out deals 3 damage
//! to that creature's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LashOut.LashOutEffect", apply)];

/// Deals 3 damage to target creature, clashes with an opponent, and if won deals 3 damage to that creature's
/// controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let creatures_controller = game.obj(creature).controller;
    deal_damage(game, cx.source_id(), Target::Obj(creature), 3, false);
    let (won, _) = do_clash(game, d, cx.controller(), cx.source)?;
    if won {
        deal_damage(game, cx.source_id(), Target::Player(creatures_controller), 3, false);
    }
    Some(())
}
