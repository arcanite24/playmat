//! `VehiclesBecomeArtifactCreatureEffect(Duration.EndOfTurn)`: "Vehicles you control become artifact creatures
//! until end of turn." (Start Your Engines, Armed and Armored, Push the Limit, The Thanos Copter).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("VehiclesBecomeArtifactCreatureEffect", apply).args(&["one_of:Duration.EndOfTurn"])];

/// Turns each Vehicle you control into an artifact creature until end of turn (CR 611.2c locks the set at resolution).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let vehicles: Vec<Target> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == you && game.has_subtype(*id, "Vehicle"))
        .map(Target::Obj)
        .collect();
    if vehicles.is_empty() {
        return Some(());
    }
    let animate = EffectDef::AddCardTypeTargetEffect {
        types: vec![CardType::Artifact, CardType::Creature],
        duration: crate::card::Duration::EndOfTurn,
    };
    cx.run_on(game, d, &[animate], vehicles);
    Some(())
}
