//! Viper, Cruel Conspirator:
//! - "{B}: Target creature that's attacking alone gets +1/+1 until end of turn."
//! - "{B}: Target creature that's attacking alone gains your choice of deathtouch or lifelink until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "ViperCruelConspirator.AttackingAlonePredicate",
    attacking_alone,
)];

fn attacking_alone(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let mut attackers = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).attacking.is_some());
    let first = attackers.next();
    first == Some(id) && attackers.next().is_none()
}
