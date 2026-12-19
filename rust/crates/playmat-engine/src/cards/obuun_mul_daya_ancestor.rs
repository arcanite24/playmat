//! Obuun, Mul Daya Ancestor: "At the beginning of combat on your turn, up to one target land you control becomes an X/X
//! Elemental creature with trample and haste until end of turn, where X is Obuun's power. It's still a land.
//! Landfall - Whenever a land you control enters, put a +1/+1 counter on target creature."

use super::*;
use crate::card::{AbilityDef, Duration, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("ObuunMulDayaAncestor.ObuunMulDayaAncestorEffect", apply)];

/// Animates up to one target land you control into an X/X Elemental creature with trample and haste until end of turn,
/// where X is Obuun's current power (if Obuun is still on the battlefield).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(land) = cx.obj(0) else { return Some(()) };
    if game.obj(land).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(cx.source_id()).0;
    let token = TokenDef {
        types: vec![CardType::Creature],
        subtypes: vec!["Elemental".into()],
        power,
        toughness: power,
        abilities: vec![AbilityDef::TrampleAbility, AbilityDef::HasteAbility],
        ..Default::default()
    };
    let e = EffectDef::BecomesCreatureTargetEffect {
        token,
        duration: Duration::EndOfTurn,
        lose_abilities: false,
        still_land: true,
        named: None,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(land)]);
    if d.stopped() {
        return None;
    }
    Some(())
}
