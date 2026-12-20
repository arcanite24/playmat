//! Otherworld Atlas: "{T}: Put a charge counter on Otherworld Atlas. {T}: Each player draws a card for each charge
//! counter on Otherworld Atlas."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OtherworldAtlas.OtherworldAtlasDrawEffect", apply)];

/// Each player draws a card for each charge counter on Otherworld Atlas, in turn order starting with you.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let amount = game.obj(cx.source_id()).counter("charge");
    if amount <= 0 {
        return Some(());
    }
    let you = cx.controller();
    let mut order = Vec::new();
    let mut seat = you;
    for _ in 0..game.seats() {
        if !game.player(seat).lost && !order.contains(&seat) {
            order.push(seat);
        }
        seat = game.next_living_seat(seat);
        if order.contains(&seat) {
            break;
        }
    }
    for p in order {
        draw(game, p, amount as usize);
    }
    Some(())
}
