//! Extravagant Spirit: "At the beginning of your upkeep, sacrifice this creature unless you pay {1} for each card in
//! your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExtravagantSpirit.ExtravagantSpiritEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let n = game.player(controller).hand.len() as u32;
    let cost = ManaCost { generic: n, text: format!("{{{n}}}"), ..ManaCost::default() };
    let msg = format!("Pay {{{n}}} to keep {}?", game.obj(cx.source_id()).name());
    let mut paid = false;
    if choose_use(game, d, controller, &msg)? {
        paid = pay_mana(game, d, controller, &cost);
        if d.stopped() {
            return None;
        }
    }
    if !paid && cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
