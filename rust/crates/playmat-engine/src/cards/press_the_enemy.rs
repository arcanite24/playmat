//! Press the Enemy: "Return target spell or nonland permanent an opponent controls to its owner's hand. You may cast an
//! instant or sorcery spell with equal or lesser mana value from your hand without paying its mana cost."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[Handler::effect("PressTheEnemy.PressTheEnemyEffect", apply)];

/// Returns the targeted spell or permanent to its owner's hand, then offers a free instant/sorcery cast with MV <= mv.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.obj(0)?;
    let zone = game.obj(target).zone;
    let mv = match zone {
        Zone::Stack => {
            let x = game.stack.iter().rev().find(|i| i.card == target && i.ability.is_none()).map_or(0, |i| i.x);
            let cost = &game.obj(target).def.cost;
            let mv = cost.mana_value() as i32 + x * cost.x as i32;
            Arc::make_mut(&mut game.stack).retain(|i| i.card != target || i.ability.is_some() || i.delayed.is_some());
            game.move_to(target, Zone::Hand);
            mv
        }
        Zone::Battlefield => {
            let mv = game.obj(target).def.mana_value() as i32;
            game.move_to(target, Zone::Hand);
            mv
        }
        _ => return Some(()),
    };
    let filter = Filter(vec![
        Pred::Or { xs: vec![Pred::Type { t: CardType::Instant }, Pred::Type { t: CardType::Sorcery }] },
        Pred::Mv { cmp: Cmp::OrLess, n: mv },
    ]);
    if !cast_one_for_free(game, d, cx.controller(), cx.source_id(), &filter) {
        return None;
    }
    Some(())
}
