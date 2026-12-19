//! Encroaching Mycosynth: "Nonland permanents you control are artifacts in addition to their other types. The same is
//! true for permanent spells you control and nonland permanent cards you own that aren't on the battlefield."

use super::*;
use crate::state::Obj;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("EncroachingMycosynth.EncroachingMycosynthEffect", affects, Layer::CardType(artifact_type))
        .in_any_zone(),
];

fn is_permanent_card(o: &Obj) -> bool {
    o.is(CardType::Artifact)
        || o.is(CardType::Battle)
        || o.is(CardType::Creature)
        || o.is(CardType::Enchantment)
        || o.is(CardType::Land)
        || o.is(CardType::Planeswalker)
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    match o.zone {
        Zone::Battlefield => o.controller == cx.controller && !game.has_type(id, CardType::Land),
        Zone::Stack => {
            is_permanent_card(o)
                && !o.is(CardType::Land)
                && game.stack.iter().any(|s| s.card == id && s.ability.is_none() && s.controller == cx.controller)
        }
        Zone::Graveyard | Zone::Hand | Zone::Exile | Zone::Library | Zone::Command => {
            o.owner == cx.controller && is_permanent_card(o) && !o.is(CardType::Land)
        }
        Zone::Outside => false,
    }
}

fn artifact_type(game: &Game, _cx: &StaticCx, id: ObjId) -> Vec<CardType> {
    if game.obj(id).is(CardType::Artifact) {
        Vec::new()
    } else {
        vec![CardType::Artifact]
    }
}
