//! Experiment Kraj: "Experiment Kraj has all activated abilities of each other creature with a +1/+1 counter on it.
//! {T}: Put a +1/+1 counter on target creature."

use super::*;
use crate::card::AbilityDef;
use std::cell::Cell;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("ExperimentKraj.ExperimentKrajEffect", itself, Layer::Ability(gives))];

fn itself(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(cx.source).zone == Zone::Battlefield
}

/// Grants all battlefield activated and mana abilities of each other creature with a +1/+1 counter on it.
/// Guarded against re-entrancy because reading `granted_abilities` invokes Layer 6 handlers.
fn gives(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    thread_local!(static INSIDE: Cell<bool> = const { Cell::new(false) });
    if INSIDE.with(|b| b.replace(true)) {
        return Vec::new();
    }
    let out = gives_inner(game, cx);
    INSIDE.with(|b| b.set(false));
    out
}

fn gives_inner(game: &Game, cx: &StaticCx) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    for &p in game.battlefield.iter() {
        if p == cx.source {
            continue;
        }
        let o = game.obj(p);
        if !game.has_type(p, CardType::Creature) || o.counter("+1/+1") <= 0 {
            continue;
        }
        for a in o.def.abilities.iter().chain(game.granted_abilities(p).iter()) {
            let elsewhere = matches!(
                a,
                AbilityDef::CyclingAbility { .. }
                    | AbilityDef::ChannelAbility { .. }
                    | AbilityDef::NinjutsuAbility { .. }
                    | AbilityDef::TurnFaceUpAbility { .. }
                    | AbilityDef::GraveyardActivatedAbility { .. }
            );
            if !elsewhere && (a.activated().is_some() || a.mana().is_some()) && !out.contains(a) {
                out.push(a.clone());
            }
        }
    }
    out
}
