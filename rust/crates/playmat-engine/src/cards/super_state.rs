//! Super State: "Whenever enchanted creature deals combat damage to an opponent, it deals that much damage to each
//! other opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SuperState.SuperStateEffect", apply)];

/// Deals damage equal to the saved combat damage from the enchanted creature (or its LKI) to each opponent other
/// than the damaged player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let you = cx.controller();
    let damage = cx.item.x;
    let attached = game.attached(src).or_else(|| game.obj(src).lki_attached_to.map(|(id, _)| id));
    let Some(perm) = attached else {
        return Some(());
    };
    if damage < 1 {
        return Some(());
    }
    let damaged = cx.player(0);
    for k in 1..game.seats() {
        let opp = (you + k) % game.seats();
        if game.player(opp).lost || Some(opp) == damaged {
            continue;
        }
        deal_damage(game, perm, Target::Player(opp), damage, false);
    }
    Some(())
}
