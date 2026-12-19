//! Lorcan, Warlock Collector: "Whenever a creature card is put into an opponent's graveyard from anywhere, you may pay
//! life equal to its mana value. If you do, put it onto the battlefield under your control. It's a Warlock in addition
//! to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LorcanWarlockCollector.LorcanWarlockCollectorReturnEffect", apply)];

/// Pays life equal to the target creature card's mana value if able; if paid, puts that card onto the battlefield under
/// the controller's control as a Warlock in addition to its other types.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let you = cx.controller();
    let mv = game.obj(card).def.mana_value() as i32;
    if mv > 0 {
        if game.player(you).life < mv {
            return Some(());
        }
        lose_life(game, you, mv);
    }
    enter_battlefield(game, d, card, you, false);
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        game.subtypes_while_there.push((card, zcc, "Warlock".into()));
    }
    Some(())
}
