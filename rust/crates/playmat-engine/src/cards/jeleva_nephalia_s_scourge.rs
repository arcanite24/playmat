//! Jeleva, Nephalia's Scourge: "Flying. When Jeleva enters, each player exiles the top X cards of their library,
//! where X is the amount of mana spent to cast this spell. Whenever Jeleva attacks, you may cast an instant or
//! sorcery spell from among cards exiled with Jeleva without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JelevaNephaliasScourge.JelevaNephaliasScourgeEffect", apply),
];

/// Each living player in turn order starting with the controller exiles the top X cards of their library into
/// Jeleva's exile zone, where X is the amount of mana spent to cast Jeleva.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let x = game.obj(src).mana_spent as usize;
    if x == 0 {
        return Some(());
    }
    let seats: Vec<Seat> = (0..game.seats())
        .map(|i| (you + i) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    for p in seats {
        let top: Vec<ObjId> = game.player(p).library.iter().take(x).copied().collect();
        for c in top {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                game.obj_mut(c).exiled_with = Some(cx.source);
                game.exiled_for_source.push((cx.source.0, cx.source.1, c));
            }
        }
    }
    Some(())
}
