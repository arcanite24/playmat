//! `RevealHandEachPlayerEffect([TargetController])`: each matching player reveals their hand
//! (Unpleasant Discovery uses `TargetController.OPPONENT`).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RevealHandEachPlayerEffect", apply)
    .args(&["one_of:TargetController.ANY|TargetController.OPPONENT|TargetController.NOT_YOU"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let who = cx.args.first().map(|s| s.trim()).unwrap_or("TargetController.ANY");
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        match who {
            "TargetController.NOT_YOU" if p == you => continue,
            "TargetController.OPPONENT" if !game.opponents_of(you).contains(&p) => continue,
            _ => {}
        }
        let hand = game.player(p).hand.clone();
        if !hand.is_empty() {
            let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
            game.revealed.push(crate::state::Revealed {
                source: cx.source_id(),
                zcc: cx.source.1,
                paren: false,
                cards,
            });
        }
    }
    Some(())
}
