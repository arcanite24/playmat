//! Biotransference: "Creatures you control are artifacts in addition to their other types. The same is true for
//! creature spells you control and creature cards you own that aren't on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Biotransference.BiotransferenceEffect",
    is_affected,
    Layer::CardType(add_artifact),
)
.in_any_zone()];

fn is_affected(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    if !o.def.types.contains(&CardType::Creature) {
        return false;
    }
    match o.zone {
        Zone::Battlefield | Zone::Stack => o.controller == cx.controller,
        Zone::Hand | Zone::Graveyard | Zone::Library | Zone::Exile | Zone::Command => o.owner == cx.controller,
        Zone::Outside => false,
    }
}

fn add_artifact(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact]
}
