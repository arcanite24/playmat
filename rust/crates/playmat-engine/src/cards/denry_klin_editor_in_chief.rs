//! Denry Klin, Editor in Chief: "Whenever a nontoken creature you control enters, if Denry has counters on it, put the
//! same number of each kind of counter on that creature."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("DenryKlinEditorInChief.DenryKlinEditorInChiefCopyCountersEffect", apply)];

/// Copies each kind of counter on Denry Klin onto the entering creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(entering) = cx.obj(0) else { return Some(()) };
    if game.obj(entering).zone != Zone::Battlefield {
        return Some(());
    }
    let src_obj = game.obj(cx.source_id());
    let counters: Vec<(String, i32)> = if cx.source_on_battlefield(game) {
        src_obj.counters.iter().filter(|(_, n)| *n > 0).cloned().collect()
    } else {
        src_obj.lki_counters.iter().filter(|(_, n)| *n > 0).cloned().collect()
    };
    let you = cx.controller();
    for (name, count) in counters {
        add_counters_by(game, entering, &name, count, Some(you));
    }
    Some(())
}
