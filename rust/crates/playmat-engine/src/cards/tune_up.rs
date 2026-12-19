//! Tune Up: "Return target artifact card from your graveyard to the battlefield. If it's a Vehicle, it becomes an
//! artifact creature."

use super::*;
use crate::card::Duration;

pub const HANDLERS: &[Handler] = &[Handler::effect("TuneUp.TuneUpEffect", apply)];

/// If the targeted permanent returned to the battlefield is a Vehicle, permanently adds the Creature card type
/// while it remains on the battlefield (`Duration::WhileOnBattlefield`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(id) = cx.obj(0) else { return Some(()) };
    if game.obj(id).zone == Zone::Battlefield && game.has_subtype(id, "Vehicle") {
        let e = EffectDef::AddCardTypeTargetEffect {
            types: vec![CardType::Creature],
            duration: Duration::WhileOnBattlefield,
        };
        cx.run_on(game, d, &[e], vec![Target::Obj(id)]);
    }
    Some(())
}
