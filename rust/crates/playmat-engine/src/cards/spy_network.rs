//! Spy Network: "Look at target player's hand, the top card of that player's library, and any face-down creatures they
//! control. Look at the top four cards of your library, then put them back in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SpyNetwork.SpyNetworkLookAtTargetPlayerHandEffect", apply),
    Handler::effect("SpyNetwork.SpyNetworkFaceDownEffect", face_down),
];

fn apply(_game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(_target_player) = cx.player(0) else { return Some(()) };
    Some(())
}

fn face_down(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let you = cx.controller();
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == target_player && o.face_down && game.has_type(id, CardType::Creature)
        })
        .collect();
    if pool.is_empty() {
        return Some(());
    }
    while choose_use(game, d, you, "Look at a face down creature controlled by that player?")? {
        let _ = pick_objects(game, d, you, &pool, 1, 1)?;
    }
    Some(())
}
