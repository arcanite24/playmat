//! Torrent of Souls: "Return up to one target creature card from your graveyard to the battlefield if {B} was spent to
//! cast this spell. Creatures target player controls get +2/+0 and gain haste until end of turn if {R} was spent to
//! cast this spell."

use super::*;
use crate::state::{Boost, Grant};

pub const HANDLERS: &[Handler] = &[Handler::effect("TorrentOfSouls.TorrentOfSoulsEffect", apply)];

/// Gives creatures the second target (target player) currently controls +2/+0 (locked in) and haste until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(1) else {
        return Some(());
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.obj(id).controller == target_player
                && game.has_type(id, CardType::Creature)
        })
        .collect();
    for id in creatures {
        let zcc = game.obj(id).zcc;
        Arc::make_mut(&mut game.boosts).push(Boost {
            target: id,
            zcc,
            power: 2,
            toughness: 0,
            until_end_of_turn: true,
            until_turn_of: None,
            noncreature_too: true,
            switch: false,
        });
        Arc::make_mut(&mut game.grants).push(Grant {
            target: id,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    Some(())
}
