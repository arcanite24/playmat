//! Afflicted Deserter / Werewolf Ransacker: "Whenever this creature transforms into Werewolf Ransacker, you may
//! destroy target artifact. If that artifact is put into a graveyard this way, Werewolf Ransacker deals 3 damage to
//! that artifact's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AfflictedDeserter.WerewolfRansackerEffect", apply)];

/// Destroys the targeted artifact; if it is in a graveyard afterward, deals 3 damage to its former controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(target).controller;
    destroy(game, target);
    if game.obj(target).zone == Zone::Graveyard {
        deal_damage(game, cx.source_id(), Target::Player(controller), 3, false);
    }
    Some(())
}
