//! Davros, Dalek Creator: "Menace. At the beginning of your end step, create a 3/3 black Dalek artifact creature
//! token with menace if an opponent lost 3 or more life this turn. Then each opponent who lost 3 or more life this
//! turn faces a villainous choice -- You draw a card, or that player discards a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DavrosDalekCreator.DavrosDalekCreatorEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps = game.opponents_of(you);
    for opp in opps {
        if game.player(opp).life_lost < 3 {
            continue;
        }
        let message = "Face a villainous choice: Opponent draws a card (Yes), or you discard a card (No)?";
        if choose_use(game, d, opp, message)? {
            draw(game, you, 1);
        } else {
            discard(game, d, opp, 1);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
