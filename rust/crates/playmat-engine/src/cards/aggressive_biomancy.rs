//! Aggressive Biomancy: "Create X tokens that are copies of target creature you control, except they have \"When this
//! creature enters, it fights up to one target creature you don't control.\""

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AggressiveBiomancy.AggressiveBiomancyEffect", apply)];

/// Copies target creature you control X times with the enters-the-battlefield fight trigger added to each token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let x = cx.item.x.max(0) as u32;
    if x == 0 {
        return Some(());
    }
    let e = serde_json::json!({
        "class": "CreateTokenCopyTargetEffect",
        "number": x,
        "abilities": [{
            "class": "TriggeredAbility",
            "on": {"e": "enters"},
            "effects": [{"class": "FightTargetSourceEffect"}],
            "rule": "When this creature enters, it fights up to one target creature you don't control.",
            "targets": [{
                "class": "TargetPermanent",
                "filter": [{"p": "type", "t": "CREATURE"}, {"p": "controller", "who": "opponent"}],
                "min": 0,
                "max": 1
            }]
        }]
    });
    let effect: EffectDef = serde_json::from_value(e).ok()?;
    cx.run(game, d, &[effect]);
    (!d.stopped()).then_some(())
}
