//! Harbor Guardian: "Whenever Harbor Guardian attacks, defending player may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HarborGuardian.HarborGuardianEffect", apply)];

/// Asks the defending player whether to draw a card and draws it if they accept.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let defender = game.obj(src).attacking.or_else(|| {
        game.combat_groups.iter().find_map(|g| {
            if g.attacker == src {
                g.left.as_ref().map(|(seat, _, _, _)| *seat)
            } else {
                None
            }
        })
    });
    if let Some(defender) = defender {
        if choose_use(game, d, defender, "Draw a card?")? {
            dredge_or_draw(game, d, defender, 1);
        }
    }
    Some(())
}
