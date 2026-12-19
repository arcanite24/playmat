//! Localized Destruction: "You get {E}, then you may pay one or more {E}. If you do, each creature you control with
//! power equal to the amount of {E} paid this way gains indestructible until end of turn. Destroy all creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LocalizedDestruction.LocalizedDestructionEffect", apply)];

/// Optionally pays one or more energy counters; if paid, gives each creature the controller controls with power equal
/// to the amount paid indestructible until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let total = energy(game, you);
    if total <= 0 {
        return Some(());
    }
    let msg = "Pay 1 or more {E}? Each creature you control with power equal to the amount of paid this way gains indestructible until end of turn";
    if !choose_use(game, d, you, msg)? {
        return Some(());
    }
    let amount = if total == 1 {
        1
    } else {
        loop {
            match ask(game, d, you, &Query::Amount { min: 1, max: total }) {
                Answer::Int(n) if (1..=total).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    add_energy(game, you, -amount);
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(p).controller == you
            && game.has_type(p, CardType::Creature)
            && game.power_toughness(p).0 == amount
        {
            grant(game, p, &AbilityDef::IndestructibleAbility);
        }
    }
    Some(())
}
