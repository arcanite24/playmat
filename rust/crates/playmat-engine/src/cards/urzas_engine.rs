//! Urza's Engine: "Trample. {3}: Urza's Engine gains banding until end of turn. {3}: Attacking creatures banded
//! with Urza's Engine gain trample until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UrzasEngine.UrzasEngineEffect", apply)];

/// Grants trample until end of turn to each attacking creature banded with Urza's Engine.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let src_obj = game.obj(src);
    if src_obj.zone != Zone::Battlefield {
        return Some(());
    }
    let banded: Vec<ObjId> = src_obj.banded_cards.clone();
    for id in banded {
        let o = game.obj(id);
        if o.zone == Zone::Battlefield && o.attacking.is_some() && o.banded_cards.contains(&src) {
            let zcc = o.zcc;
            Arc::make_mut(&mut game.grants).push(crate::state::Grant {
                target: id,
                zcc,
                ability: AbilityDef::TrampleAbility,
                until_end_of_turn: true,
                until_turn_of: None,
            });
        }
    }
    Some(())
}
