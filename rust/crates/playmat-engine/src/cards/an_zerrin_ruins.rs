//! An-Zerrin Ruins: "As An-Zerrin Ruins enters, choose a creature type. Creatures of the chosen type
//! don't untap during their controllers' untap steps."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("AnZerrinRuins.AnZerrinRuinsDontUntapEffect", Rule::CantUntap(applies))];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield || !game.has_type(id, CardType::Creature) {
        return false;
    }
    let Some(chosen) = game.obj(cx.source).chosen_type.as_deref() else {
        return false;
    };
    game.has_subtype(id, chosen) && game.active == Some(game.obj(id).controller)
        && game.step == Some(crate::state::Step::Untap)
}
