//! Grima Wormtongue: "{T}, Sacrifice another creature: Target player loses 1 life. If the sacrificed creature
//! was legendary, amass Orcs 2." (`GrimaWormtongueCondition`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "GrimaWormtongue.GrimaWormtongueCondition",
    sacrificed_legendary,
)];

fn sacrificed_legendary(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let Some(item) = game.resolving_item.as_ref().or(game.checking_item.as_ref()) else {
        return false;
    };
    item.sacrificed.iter().any(|&id| {
        let o = game.obj(id);
        let def = o.lki_def.as_deref().unwrap_or(&o.def);
        def.supertypes.iter().any(|s| s.eq_ignore_ascii_case("LEGENDARY"))
    })
}
