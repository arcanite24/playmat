//! Mephidross Vampire: "Each creature you control is a Vampire in addition to its other creature types and has
//! \"Whenever this creature deals damage to a creature, put a +1/+1 counter on this creature.\""

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "MephidrossVampire.MephidrossVampireEffect",
    controlled_creature,
    Layer::Type(add_vampire),
)
.abilities(&[
    "new DealsDamageToACreatureTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), false, false, false)",
])
.and_layers(&[Layer::Ability(grant_trigger)])];

/// Matches each creature you control while Mephidross Vampire remains on the battlefield.
fn controlled_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Creature)
}

/// Adds the Vampire subtype in Layer 4.
fn add_vampire(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Vampire".into()]
}

/// Grants the damage-to-a-creature trigger in Layer 6.
fn grant_trigger(_: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    cx.abilities
        .iter()
        .cloned()
        .map(|mut a| {
            if let AbilityDef::TriggeredAbility { ref mut rule, .. } = a {
                if rule.is_empty() {
                    *rule = "Whenever {this} deals damage to a creature, put a +1/+1 counter on {this}.".into();
                }
            }
            a
        })
        .collect()
}
