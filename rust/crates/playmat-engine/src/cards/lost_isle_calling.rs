//! Lost Isle Calling: "{4}{U}{U}, Exile Lost Isle Calling: Draw a card for each verse counter on Lost Isle Calling.
//! If it had seven or more verse counters on it, take an extra turn after this one. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LostIsleCalling.LostIsleCallingEffect", apply)];

/// Draws a card for each verse counter on the source (or its LKI after exile); takes an extra turn if seven or more.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = game.obj(cx.source_id());
    let count = if cx.source_on_battlefield(game) {
        src.counter("verse")
    } else {
        src.lki_counters.iter().filter(|(k, _)| k == "verse").map(|(_, n)| *n).sum()
    };
    if count > 0 {
        draw(game, you, count as usize);
    }
    if count >= 7 {
        game.extra_turns.push(you);
    }
    Some(())
}
