//! Balan, Wandering Knight: "{1}{W}: Attach all Equipment you control to this creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BalanWanderingKnight.BalanWanderingKnightEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let zcc = cx.source.1;
    let you = cx.controller();
    let equipments: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_subtype(p, "Equipment"))
        .collect();
    for eq in equipments {
        game.attach_to(eq, src, zcc);
    }
    Some(())
}
