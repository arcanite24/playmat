//! Flaming Gambit: "Flaming Gambit deals X damage to target player or planeswalker. That player or that planeswalker's
//! controller may choose a creature they control and have Flaming Gambit deal that damage to it instead.
//! Flashback {X}{R}{R}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FlamingGambit.FlamingGambitEffect", apply)];

/// Lets the target player or target planeswalker's controller redirect the X damage to a creature they control;
/// otherwise deals X damage to the original target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.target(0) else {
        return Some(());
    };
    let defender = match target {
        Target::Player(s) => s,
        Target::Obj(o) => {
            if game.obj(o).zone != Zone::Battlefield {
                return Some(());
            }
            game.obj(o).controller
        }
    };
    let damage = cx.item.x;
    let src = cx.source_id();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == defender && game.has_type(p, CardType::Creature))
        .collect();
    if game.battlefield.iter().any(|&p| !game.obj(p).phased_out && game.has_type(p, CardType::Creature)) {
        let msg = format!("Choose a creature you control to deal {} damage to instead?", damage);
        if choose_use(game, d, defender, &msg)? && !creatures.is_empty() {
            let chosen = choose_cards(game, d, defender, &creatures, &creatures, 1, 1, &item_rule(game, cx.item))?;
            if let Some(c) = chosen.first().copied() {
                deal_damage(game, src, Target::Obj(c), damage, false);
                return Some(());
            }
        }
    }
    deal_damage(game, src, target, damage, false);
    Some(())
}
