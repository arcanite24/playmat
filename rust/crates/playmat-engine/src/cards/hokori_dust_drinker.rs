//! Hokori, Dust Drinker: "At the beginning of each player's upkeep, that player untaps a land they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HokoriDustDrinker.HokoriDustDrinkerUntapEffect", apply)];

/// The active player chooses a land they control and untaps it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let target = crate::card::TargetDef::TargetPermanent {
        filter: Filter(vec![
            crate::card::Pred::Type { t: crate::card::CardType::Land },
            crate::card::Pred::Controller { who: "you".into() },
        ]),
        min: 1,
        max: 1,
        distribute: None,
        x_count: false,
        count: None,
    };
    let rule = item_rule(game, cx.item);
    let Some(chosen) = choose_target(game, d, player, &target, Some(cx.source_id()), &rule, false) else {
        return if d.stopped() { None } else { Some(()) };
    };
    for t in chosen {
        if let Target::Obj(land) = t {
            if game.obj(land).zone == Zone::Battlefield {
                untap_permanent(game, land);
            }
        }
    }
    Some(())
}
