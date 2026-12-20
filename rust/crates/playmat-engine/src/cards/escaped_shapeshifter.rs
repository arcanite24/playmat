//! Escaped Shapeshifter: "As long as an opponent controls a creature with flying not named Escaped Shapeshifter,
//! Escaped Shapeshifter has flying. The same is true for first strike, trample, and protection from any color."

use super::*;
use crate::card::Pred;
use std::cell::Cell;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "EscapedShapeshifter.EscapedShapeshifterEffect",
    is_source,
    Layer::Ability(copied_abilities),
)];

fn is_source(_: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// Copies flying, first strike, trample, and protection from any color from opponents' creatures not named Escaped
/// Shapeshifter. Guarded against re-entrancy because reading `granted_abilities` invokes Layer 6 handlers.
fn copied_abilities(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    thread_local!(static INSIDE: Cell<bool> = const { Cell::new(false) });
    if INSIDE.with(|b| b.replace(true)) {
        return Vec::new();
    }
    let out = copied_abilities_inner(game, cx);
    INSIDE.with(|b| b.set(false));
    out
}

fn copied_abilities_inner(game: &Game, cx: &StaticCx) -> Vec<AbilityDef> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Vec::new();
    }
    let mut out = Vec::new();
    for &p in game.battlefield.iter() {
        let o = game.obj(p);
        if o.phased_out || o.controller == cx.controller || !game.has_type(p, CardType::Creature) {
            continue;
        }
        if o.name() == "Escaped Shapeshifter" {
            continue;
        }
        let granted = game.granted_abilities(p);
        for a in o.def.abilities.iter().chain(granted.iter()) {
            let matches_keyword = matches!(
                a,
                AbilityDef::FlyingAbility
                    | AbilityDef::FirstStrikeAbility
                    | AbilityDef::TrampleAbility
                    | AbilityDef::ProtectionFromColorAbility { .. }
            ) || matches!(
                a,
                AbilityDef::ProtectionAbility { filter, .. }
                    if filter.0.iter().any(|pred| matches!(pred, Pred::Color { .. }))
            );
            if matches_keyword && game.has_ability(p, a) && !out.contains(a) {
                out.push(a.clone());
            }
        }
    }
    out
}
