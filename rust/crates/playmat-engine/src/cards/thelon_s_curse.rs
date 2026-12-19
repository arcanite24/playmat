//! Thelon's Curse: "At the beginning of each player's upkeep, that player may choose any number of tapped blue
//! creatures they control and pay {U} for each creature chosen this way. If the player does, untap those creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThelonsCurse.ThelonsCurseEffect", apply)];

/// Repeatedly offers the active player the option to choose a tapped blue creature they control, pay {U}, and untap
/// that creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let cost = ManaCost::parse("{U}").ok()?;
    loop {
        let candidates: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                game.obj(id).controller == player
                    && game.obj(id).tapped
                    && game.has_type(id, CardType::Creature)
                    && game.colors(id).contains(&Color::U)
            })
            .collect();
        if candidates.is_empty() {
            break;
        }
        if !choose_use(game, d, player, "Pay {U} and untap a tapped blue creature under your control?")? {
            break;
        }
        let chosen = choose_cards(game, d, player, &candidates, &candidates, 1, 1, "")?;
        if let Some(&creature) = chosen.first() {
            let paid = pay_mana(game, d, player, &cost);
            if d.stopped() {
                return None;
            }
            if paid && game.obj(creature).zone == Zone::Battlefield {
                untap_permanent(game, creature);
            }
        }
    }
    Some(())
}
