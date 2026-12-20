//! Judge Unworthy: "Choose target attacking or blocking creature. Scry 3, then reveal the top card of your library.
//! Judge Unworthy deals damage equal to that card's mana value to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JudgeUnworthy.JudgeUnworthyEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else {
        return Some(());
    };
    let zone = game.obj(card).zone;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: vec![(card, zone)],
    });
    if let Some(creature) = cx.obj(0) {
        if game.obj(creature).zone == Zone::Battlefield {
            let mv = game.obj(card).def.mana_value() as i32;
            deal_damage(game, cx.source_id(), Target::Obj(creature), mv, false);
        }
    }
    Some(())
}
