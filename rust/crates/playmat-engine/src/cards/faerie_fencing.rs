//! Faerie Fencing: "Target creature gets -X/-X until end of turn. It gets an additional -3/-3 if you controlled a
//! Faerie as you cast this spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FaerieFencing.FaerieFencingEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let you = cx.controller();
    let has_faerie = game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        o.controller == you && game.has_subtype(id, "Faerie")
    });
    let mut reduction = cx.item.x.max(0);
    if has_faerie {
        reduction += 3;
    }
    let e = EffectDef::BoostTargetEffect {
        power: Amount::Fixed(-reduction),
        toughness: Amount::Fixed(-reduction),
        duration: Duration::EndOfTurn,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(target)]);
    (!d.stopped()).then_some(())
}
