//! Sardian Avenger: "Whenever an artifact an opponent controls is put into a graveyard from the battlefield, Sardian
//! Avenger deals 1 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SardianAvenger.SardianAvengerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx
        .item
        .died
        .map(|(_, seat)| seat)
        .or_else(|| cx.obj(0).map(|o| game.obj(o).controller))
        .or_else(|| cx.player(0));
    if let Some(seat) = controller {
        deal_damage(game, cx.source_id(), Target::Player(seat), 1, false);
    }
    Some(())
}
