//! Palantir of Orthanc: "At the beginning of your end step, put an influence counter on Palantir of Orthanc and
//! scry 2. Then target opponent may have you draw a card. If that player doesn't, you mill X cards, where X is the
//! number of influence counters on Palantir of Orthanc, and that player loses life equal to the total mana value of
//! those cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PalantirOfOrthanc.PalantirOfOrthancEffect", apply)];

/// Target opponent chooses whether to let you draw a card; otherwise mill cards equal to influence counters on this
/// permanent and that opponent loses life equal to their total mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let your_name = log::player(you);
    if choose_use(game, d, opp, &format!("Have {your_name} draw a card?"))? {
        dredge_or_draw(game, d, you, 1);
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    let counters = game.obj(cx.source_id()).counter("influence");
    if counters < 1 {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(you).library.iter().take(counters as usize).copied().collect();
    if !top.is_empty() {
        note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    }
    for &c in &top {
        game.move_to(c, Zone::Graveyard);
    }
    let total: i32 = top.iter().map(|&c| game.obj(c).def.mana_value() as i32).sum();
    lose_life_by(game, opp, total, Some(cx.source_id()), false);
    Some(())
}
