//! Counterpoint: "Counter target spell. You may cast a creature, instant, sorcery, or planeswalker spell from your
//! graveyard with mana value less than or equal to that spell's mana value without paying its mana cost."

use super::*;
use crate::card::{Cmp, Filter, Pred};

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Counterpoint.CounterpointEffect", apply).effects(&["new CounterTargetEffect()"])];

/// Computes the target spell's mana value on the stack, counters it, then offers casting a creature, instant,
/// sorcery, or planeswalker card with mana value at most that value from the controller's graveyard for free.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(x) = game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none()).map(|i| i.x) else {
        return Some(());
    };
    let mv = {
        let c = game.obj(spell).def.printed();
        c.mana_value() as i32 + x * c.x as i32
    };
    cx.run(game, d, &cx.effects[..1]);
    if d.stopped() {
        return None;
    }
    let you = cx.controller();
    let graveyard = game.player(you).graveyard.clone();
    let filter = Filter::of(vec![
        Pred::Or {
            xs: vec![
                Pred::Type { t: CardType::Creature },
                Pred::Type { t: CardType::Instant },
                Pred::Type { t: CardType::Sorcery },
                Pred::Type { t: CardType::Planeswalker },
            ],
        },
        Pred::Mv { cmp: Cmp::FewerThan, n: mv + 1 },
    ]);
    cast_one_for_free_from(game, d, you, cx.source_id(), &filter, &graveyard).then_some(())
}
