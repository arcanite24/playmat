//! Mindlink Mech: "Flying. Whenever Mindlink Mech becomes crewed for the first time each turn, until end of turn,
//! Mindlink Mech becomes a copy of target nonlegendary creature that crewed it this turn, except it's 4/3, it's a
//! Vehicle artifact in addition to its other types, and it has flying. Crew 1."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MindlinkMech.MindlinkMechTriggeredAbility",
        "new BecomesCrewedTriggeredAbility(new MindlinkMechEffect()).setTriggersLimitEachTurn(1)",
        any_batch,
    ),
    Handler::effect("MindlinkMech.MindlinkMechEffect", apply),
];

/// Until end of turn, this permanent becomes a copy of the target creature, except it is 4/3, a Vehicle artifact in
/// addition to its other types, and has flying.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(from) = cx.obj(0) else { return Some(()) };
    if game.obj(from).zone != Zone::Battlefield {
        return Some(());
    }
    let mut copy = (*game.obj(from).copiable()).clone();
    copy.power = 4;
    copy.toughness = 3;
    if !copy.types.contains(&CardType::Artifact) {
        copy.types.push(CardType::Artifact);
    }
    if !copy.subtypes.iter().any(|s| s == "Vehicle") {
        copy.subtypes.push("Vehicle".into());
    }
    if !copy.abilities.iter().any(|a| matches!(a, AbilityDef::FlyingAbility)) {
        copy.abilities.push(AbilityDef::FlyingAbility);
    }
    become_copy_until_end_of_turn(game, cx.source_id(), Arc::new(copy));
    Some(())
}
