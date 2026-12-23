//! Korvold, Gleeful Glutton:
//! - "This spell costs {1} less to cast for each card type among permanents you've sacrificed this turn."
//!   (`CardTypesAmongSacrificedPermanentsCount`)
//! - "Whenever Korvold deals combat damage to a player, put X +1/+1 counters on Korvold and draw X cards, where X
//!   is the number of permanent types among cards in your graveyard." (`PermanentTypesInGraveyardCount`)

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[
    Handler::value(
        "KorvoldGleefulGlutton.CardTypesAmongSacrificedPermanentsCount",
        sacrificed_card_types,
    ),
    Handler::value(
        "KorvoldGleefulGlutton.PermanentTypesInGraveyardCount",
        permanent_types_in_gy,
    ),
];

fn sacrificed_card_types(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut types = HashSet::new();
    for &(seat, obj, _zcc) in &game.watch.sacrificed_objs {
        if seat != you {
            continue;
        }
        let o = game.obj(obj);
        let def = o.lki_def.as_deref().unwrap_or(&o.def);
        for &t in &def.types {
            types.insert(t);
        }
    }
    types.len() as i32
}

fn permanent_types_in_gy(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut types = HashSet::new();
    for &card in &game.player(you).graveyard {
        for &t in &game.obj(card).def.types {
            if matches!(
                t,
                CardType::Artifact
                    | CardType::Battle
                    | CardType::Creature
                    | CardType::Enchantment
                    | CardType::Land
                    | CardType::Planeswalker
            ) {
                types.insert(t);
            }
        }
    }
    types.len() as i32
}
