//! Kaima, the Fractured Calm: "At the beginning of your end step, goad each creature your opponents control that's
//! enchanted by an Aura you control. Put a +1/+1 counter on Kaima, the Fractured Calm for each creature goaded this
//! way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KaimaTheFracturedCalm.KaimaTheFracturedCalmEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller != you
                && game.has_type(p, CardType::Creature)
                && game.attachments(p).any(|a| {
                    game.obj(a).zone == Zone::Battlefield
                        && game.obj(a).controller == you
                        && game.has_subtype(a, "Aura")
                })
        })
        .collect();
    let mut goaded = 0;
    for p in targets {
        let zcc = game.obj(p).zcc;
        game.goaded.push((p, zcc, you));
        goaded += 1;
    }
    if goaded > 0 && cx.source_on_battlefield(game) {
        put_counters(game, cx.source_id(), "+1/+1", goaded, you);
    }
    Some(())
}
