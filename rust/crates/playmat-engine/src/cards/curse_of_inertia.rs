//! Curse of Inertia: "Enchant player. Whenever a player attacks enchanted player with one or more creatures, that
//! attacking player may tap or untap target permanent of their choice."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CurseOfInertia.CurseOfInertiaTriggeredAbility",
        "new EnchantedPlayerAttackedTriggeredAbility(new CurseOfInertiaTapOrUntapTargetEffect(), new TargetActiveChoicePermanent())",
        any_batch,
    ),
    Handler::effect("CurseOfInertia.CurseOfInertiaTapOrUntapTargetEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = game.active else {
        return Some(());
    };
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    if game.obj(perm).tapped {
        if choose_use(game, d, attacker, "Untap that permanent?")? {
            untap_permanent(game, perm);
        }
    } else if choose_use(game, d, attacker, "Tap that permanent?")? {
        tap(game, perm);
    }
    Some(())
}
