//! Adrestia: "Whenever Adrestia attacks, if an Assassin crewed it this turn, draw a card. Adrestia becomes an Assassin
//! in addition to its other types until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("Adrestia.AdrestiaCondition", assassin_crewed_this_turn)];

/// Checks `game.watch.crewed` for any creature with the Assassin subtype that crewed this Vehicle (current or LKI zcc).
fn assassin_crewed_this_turn(game: &Game, _you: Seat, src: ObjId) -> bool {
    let s = game.obj(src);
    let vzcc = if s.zone == Zone::Battlefield {
        s.zcc
    } else if s.zone == Zone::Stack {
        s.zcc.saturating_sub(1)
    } else {
        s.zcc
    };
    game.watch.crewed.iter().any(|&(v, vz, crewer, cz)| {
        if v != src || vz != vzcc {
            return false;
        }
        let c = game.obj(crewer);
        if c.zone == Zone::Battlefield && c.zcc == cz {
            game.has_subtype(crewer, "Assassin")
        } else {
            c.def.subtypes.iter().any(|st| st.eq_ignore_ascii_case("Assassin"))
        }
    })
}
