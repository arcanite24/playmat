//! Lavalanche: "Lavalanche deals X damage to target player or planeswalker and each creature that player or that
//! planeswalker's controller controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Lavalanche.LavalancheEffect", apply)];

/// Deals X damage to the targeted player (or the targeted planeswalker's controller) and to each creature that player
/// controls (matching XMage's `getPlayerOrPlaneswalkerController`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target_player = match cx.target(0) {
        Some(Target::Player(p)) => p,
        Some(Target::Obj(o)) => game.obj(o).controller,
        None => return Some(()),
    };
    let x = cx.item.x;
    let src = cx.source_id();
    deal_damage(game, src, Target::Player(target_player), x, false);
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == target_player && !o.phased_out && game.has_type(p, CardType::Creature)
        })
        .collect();
    for c in creatures {
        deal_damage(game, src, Target::Obj(c), x, false);
    }
    Some(())
}
