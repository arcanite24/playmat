//! Barroom Brawl: "Target creature you control fights target creature the opponent to your left controls. Then that
//! player may copy this spell and may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BarroomBrawl.BarroomBrawlEffect", apply),
    Handler::predicate("BarroomBrawl.BarroomBrawlPredicate", left_opponent),
];

fn left_opponent(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).controller == game.next_living_seat(you)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(1) else {
        return Some(());
    };
    let player = game.obj(target).controller;
    if choose_use(game, d, player, "Copy the spell?")? {
        copy_spell_with(game, d, cx.item, player, true, false)?;
    }
    Some(())
}
