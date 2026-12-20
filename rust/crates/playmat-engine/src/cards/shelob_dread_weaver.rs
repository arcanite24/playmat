//! Shelob, Dread Weaver: "Whenever a nontoken creature an opponent controls dies, exile it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShelobDreadWeaver.ShelobDreadWeaverExileEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let cards = cx.objs(0);
    if cards.is_empty() {
        return Some(());
    }
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(cx.source);
        }
    }
    Some(())
}
