//! Trade Secrets: "Target opponent draws two cards, then you draw up to four cards. That opponent may repeat this
//! process as many times as they choose."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TradeSecrets.TradeSecretsEffect", apply)];

/// Target opponent draws two cards and the controller draws 0 to 4 cards; repeats while the opponent chooses yes.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let repeat_msg = "Do you want to draw two cards and allow the spellcaster to draw up to four cards again?";
    loop {
        draw(game, opp, 2);
        let q = Query::Amount { min: 0, max: 4 };
        let amount = loop {
            match ask(game, d, you, &q) {
                Answer::Int(n) if (0..=4).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {
                    if d.stopped() {
                        return None;
                    }
                }
            }
        };
        if amount > 0 {
            draw(game, you, amount as usize);
        }
        if !choose_use(game, d, opp, repeat_msg)? {
            break;
        }
    }
    Some(())
}
