//! `LoseAllAbilitiesTargetEffect(Duration.UntilYourNextTurn)`: targeted permanents lose all abilities until the
//! controller's next turn (Azure Beastbinder, Will Kenrith). `Duration.EndOfTurn` and
//! `Duration.UntilSourceLeavesBattlefield` are handled natively in `transpile.py`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "LoseAllAbilitiesTargetEffect",
    affects,
    Layer::LoseAllAbilities,
)
.args(&["one_of:Duration.UntilYourNextTurn"])
.until_your_next_turn()];

/// Matches each targeted object that is still the same permanent on the battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx.targets.iter().any(|(t, zcc)| *t == Target::Obj(id) && game.obj(id).zcc == *zcc)
}
