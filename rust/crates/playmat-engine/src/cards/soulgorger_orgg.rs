//! Soulgorger Orgg: "Trample. When Soulgorger Orgg enters, you lose all but 1 life. When Soulgorger Orgg leaves
//! the battlefield, you gain life equal to the life you lost when it entered."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SoulgorgerOrgg.SoulgorgerOrggLoseLifeEffect", lose_all_but_one),
    Handler::effect("SoulgorgerOrgg.SoulgorgerOrggGainLifeEffect", gain_lost_life),
];

fn lose_all_but_one(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let life = game.player(you).life;
    let lost = (life - 1).max(0);
    let key = format!("soulgorger:{you}:{}", cx.source.1);
    game.set_game_watch(&key, cx.source_id(), lost);
    if lost > 0 {
        lose_life(game, you, lost);
    }
    Some(())
}

fn gain_lost_life(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let prev_zcc = cx.source.1.saturating_sub(1);
    let key = format!("soulgorger:{you}:{prev_zcc}");
    let lost = game.get_game_watch(&key, cx.source_id());
    if lost > 0 {
        gain_life(game, you, lost);
    }
    Some(())
}
