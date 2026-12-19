//! Ruthless Technomancer: "When Ruthless Technomancer enters, you may sacrifice another creature you control. If you
//! do, create a number of Treasure tokens equal to that creature's power. {2}{B}, Sacrifice X artifacts: Return target
//! creature card with power X or less from your graveyard to the battlefield. X can't be 0."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RuthlessTechnomancer.RuthlessTechnomancerEffect", apply)
    .tokens(&["TreasureToken"])];

/// Lets the controller optionally sacrifice another creature they control and creates Treasure tokens equal to its
/// power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| o != src && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &possible, &possible, 0, 1, &rule)?;
    let Some(perm) = chosen.first().copied() else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(perm).0;
    sacrifice(game, perm);
    if power >= 1 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, power);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
