//! Toils of Night and Day: "You may tap or untap target permanent, then you may tap or untap another target
//! permanent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ToilsOfNightAndDay.ToilsOfNightAndDayEffect", apply)];

/// For each targeted permanent still on the battlefield, asks whether to tap it, else whether to untap it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for id in cx.objs(0) {
        if game.obj(id).zone != Zone::Battlefield {
            continue;
        }
        let name = game.obj(id).name().to_string();
        if choose_use(game, d, you, &format!("Tap {name}?"))? {
            tap(game, id);
        } else if choose_use(game, d, you, &format!("Untap {name}?"))? {
            untap_permanent(game, id);
        }
    }
    Some(())
}
