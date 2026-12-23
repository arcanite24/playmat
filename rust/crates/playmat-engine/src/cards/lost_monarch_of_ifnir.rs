//! Lost Monarch of Ifnir: "At the beginning of your second main phase, if a player was dealt combat damage by a
//! Zombie this turn, mill three cards, then you may return a creature card from your graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "LostMonarchOfIfnir.LostMonarchOfIfnirCondition",
    zombie_hit_player,
)];

fn zombie_hit_player(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.watch.damage.iter().any(|d| {
        if !d.combat || d.amount <= 0 || !matches!(d.to, Target::Player(_)) {
            return false;
        }
        let o = game.obj(d.source);
        if o.zone == Zone::Battlefield && o.zcc == d.source_zcc {
            game.has_subtype(d.source, "Zombie")
        } else if let Some(def) = &o.lki_def {
            def.subtypes.iter().any(|s| s.eq_ignore_ascii_case("Zombie"))
        } else {
            o.def.subtypes.iter().any(|s| s.eq_ignore_ascii_case("Zombie"))
        }
    })
}
