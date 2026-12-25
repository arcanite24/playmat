//! Kylo Ren: "Whenever Kylo Ren attacks, it gets +1/+0 for each creature in your graveyard and you may tap target
//! creature defending player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KyloRen.KyloRenTapTargetEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if game.obj(cx.source_id()).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(cx.source_id()).name().to_string();
    if choose_use(game, d, cx.controller(), &format!("Tap target creature defending player controls ({name})"))? {
        if let Some(target) = cx.obj(0) {
            if game.obj(target).zone == Zone::Battlefield {
                tap(game, target);
            }
        }
    }
    Some(())
}
