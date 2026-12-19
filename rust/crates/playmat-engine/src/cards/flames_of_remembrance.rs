//! Flames of Remembrance: "Sacrifice Flames of Remembrance: Exile the top X cards of your library, where X is the
//! number of lore counters on Flames of Remembrance. Until end of turn, you may play cards exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FlamesOfRemembrance.FlamesOfRemembranceExileEffect", apply)];

/// Exiles the top X cards of your library (where X is the lore counters on the source as it last existed) and allows
/// playing them until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let counters = if cx.source_on_battlefield(game) { &src.counters } else { &src.lki_counters };
    let amount = counters.iter().filter(|(k, _)| k == "lore").map(|(_, n)| *n).sum::<i32>().max(0) as usize;
    let you = cx.controller();
    let turn = game.turn;
    let top: Vec<ObjId> = game.player(you).library.iter().take(amount).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.exiled_for_source.push((cx.source.0, cx.source.1, c));
            let o = game.obj_mut(c);
            o.may_play = Some((you, turn));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = false;
            o.cast_only = false;
            o.exiled_face_down = false;
        }
    }
    Some(())
}
