//! Grim Hireling: "Whenever one or more creatures you control deal combat damage to a player, create two Treasure
//! tokens. {B}, Sacrifice X Treasures: Target creature gets -X/-X until end of turn. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GrimHireling.GrimHirelingEffect", apply)];

/// Gives target creature -X/-X until end of turn, where X is the ability's X value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0).filter(|&o| game.obj(o).zone == Zone::Battlefield) else {
        return Some(());
    };
    let x = cx.item.x;
    let zcc = game.obj(target).zcc;
    Arc::make_mut(&mut game.boosts).push(crate::state::Boost {
        target,
        zcc,
        power: -x,
        toughness: -x,
        until_end_of_turn: true,
        until_turn_of: None,
        noncreature_too: false,
        switch: false,
    });
    Some(())
}
