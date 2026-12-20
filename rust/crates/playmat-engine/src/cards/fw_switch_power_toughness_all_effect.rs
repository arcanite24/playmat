//! `SwitchPowerToughnessAllEffect(Duration.EndOfTurn)`: switches each creature's power and
//! toughness until end of turn (Mannichi, the Fevered Dream).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "SwitchPowerToughnessAllEffect",
    apply,
)
.args(&["one_of:Duration.EndOfTurn"])];

/// Snapshots all non-phased-out creatures on the battlefield at resolution time and registers a
/// layer 7d switch boost lasting until end of turn (rule 611.2c; switching twice cancels via XOR).
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature))
        .collect();
    for id in creatures {
        boost(game, id, 0, 0, Duration::EndOfTurn);
        if let Some(b) = Arc::make_mut(&mut game.boosts).last_mut() {
            b.switch = true;
            b.noncreature_too = true;
        }
    }
    Some(())
}
