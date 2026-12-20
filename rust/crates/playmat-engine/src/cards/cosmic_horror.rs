//! Cosmic Horror: "At the beginning of your upkeep, destroy Cosmic Horror unless you pay {3}{B}{B}{B}. If Cosmic Horror
//! is destroyed this way, it deals 7 damage to you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CosmicHorror.CosmicHorrorEffect", apply)];

/// Offers to pay {3}{B}{B}{B} to prevent destroying Cosmic Horror; if destroyed, it deals 7 damage to its controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let controller = cx.controller();
    if choose_use(game, d, controller, "Pay {3}{B}{B}{B} to prevent destroy effect?")? {
        if let Ok(cost) = ManaCost::parse("{3}{B}{B}{B}") {
            if pay_mana(game, d, controller, &cost) {
                return Some(());
            }
            if d.stopped() {
                return None;
            }
        }
    }
    let zcc_before = game.obj(src).zcc;
    destroy_with(game, src, true);
    if game.obj(src).zone != Zone::Battlefield || game.obj(src).zcc != zcc_before {
        deal_damage(game, src, Target::Player(controller), 7, false);
    }
    Some(())
}
