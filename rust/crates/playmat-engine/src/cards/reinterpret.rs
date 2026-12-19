//! Reinterpret: "Counter target spell. You may cast a spell with an equal or lesser mana value from your hand without
//! paying its mana cost."

use super::*;
use crate::card::{Cmp, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("Reinterpret.ReinterpretEffect", apply)];

/// Counters the target spell (if possible), then lets the controller cast a nonland card from hand with equal or
/// lesser mana value without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let spell_x = game
        .stack
        .iter()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .map(|i| i.x)
        .unwrap_or(0);
    let mv = {
        let c = game.obj(spell).def.printed();
        c.mana_value() as i32 + spell_x * c.x as i32
    };
    if !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.item.card, cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let filter = Filter(vec![Pred::Mv { cmp: Cmp::FewerThan, n: mv + 1 }]);
    if !cast_one_for_free_from(game, d, you, cx.source_id(), &filter, &hand) {
        return None;
    }
    Some(())
}
