//! Yidaro, Wandering Monster: "Trample, haste. Cycling {1}{R}. When you cycle Yidaro, Wandering Monster, shuffle
//! it into your library from your graveyard. If you've cycled a card named Yidaro, Wandering Monster four or more
//! times this game, put it onto the battlefield from your graveyard instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("YidaroWanderingMonster.YidaroWanderingMonsterEffect", apply)];

/// Tracks how many times this player cycled Yidaro this game; puts it onto the battlefield at 4+, else shuffles it in.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let key = format!("yidaro_cycled_{you}");
    game.inc_game_watch(&key, ObjId(0), 1);
    let count = game.get_game_watch(&key, ObjId(0));
    let src = cx.source_id();
    let o = game.obj(src);
    if o.zone != Zone::Graveyard || o.def.name != "Yidaro, Wandering Monster" {
        return Some(());
    }
    if count >= 4 {
        put_onto_battlefield(game, d, src, you);
    } else {
        to_library(game, src, false);
        let owner = game.obj(src).owner;
        let mut library = std::mem::take(&mut game.player_mut(owner).library);
        game.rng.shuffle(&mut library);
        game.player_mut(owner).library = library;
    }
    Some(())
}
