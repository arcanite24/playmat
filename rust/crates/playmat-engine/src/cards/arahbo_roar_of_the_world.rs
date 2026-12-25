//! Arahbo, Roar of the World: "Whenever another Cat you control attacks, you may pay {1}{G}{W}. If you do, it gains
//! trample and gets +X/+X until end of turn, where X is its power."

use super::*;
use crate::card::{Amount, Duration};

pub const HANDLERS: &[Handler] = &[Handler::effect("ArahboRoarOfTheWorld.ArahboEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield || !game.has_type(creature, CardType::Creature) {
        return Some(());
    }
    let pow = game.power_toughness(creature).0;
    let boost = EffectDef::BoostTargetEffect {
        power: Amount::Fixed(pow),
        toughness: Amount::Fixed(pow),
        duration: Duration::EndOfTurn,
    };
    let trample = EffectDef::GainAbilityTargetEffect {
        ability: Box::new(AbilityDef::TrampleAbility),
        duration: Duration::EndOfTurn,
    };
    cx.run_on(game, d, &[boost, trample], vec![Target::Obj(creature)]);
    if d.stopped() {
        return None;
    }
    Some(())
}
