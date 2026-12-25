//! Pardic Dragon: "Flying. {R}: Pardic Dragon gets +1/+0 until end of turn. Suspend 2 -- {R}{R}.
//! Whenever an opponent casts a spell, if Pardic Dragon is suspended, that player may put a time counter on Pardic
//! Dragon."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PardicDragon.PardicDragonEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let (src, src_zcc) = cx.source;
    if game.obj(src).zone != Zone::Exile || game.obj(src).zcc != src_zcc {
        return Some(());
    }
    let name = game.obj(src).name().to_string();
    let msg = format!("Put a time counter on {name}?");
    if choose_use(game, d, opponent, &msg)? {
        let counters = &mut game.obj_mut(src).counters;
        match counters.iter_mut().find(|(k, _)| k == "time") {
            Some((_, n)) => *n += 1,
            None => counters.push(("time".into(), 1)),
        }
    }
    Some(())
}
