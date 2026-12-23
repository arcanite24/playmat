//! Devouring Rage: "Target creature gets +3/+0 until end of turn. For each Spirit sacrificed this way, that creature
//! gets an additional +3/+0 until end of turn."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("DevouringRage.DevouringRageEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let spirits = cx.item.sacrificed.len() as i32;
    let boost = 3 + spirits * 3;
    let e = EffectDef::BoostTargetEffect {
        power: Amount::Fixed(boost),
        toughness: Amount::Fixed(0),
        duration: crate::card::Duration::EndOfTurn,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(target)]);
    Some(())
}
