//! Mana Vortex:
//! - "When you cast Mana Vortex, counter it unless you sacrifice a land."
//! - "At the beginning of each player's upkeep, that player sacrifices a land."
//! - "When there are no lands on the battlefield, sacrifice Mana Vortex."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ManaVortex.CounterSourceEffect", counter_unless_sac_land),
    Handler::trigger(
        "ManaVortex.ManaVortexStateTriggeredAbility",
        "StateTriggeredAbility",
        no_lands,
    ),
];

fn counter_unless_sac_land(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let you = cx.controller();
    let Some(spell_idx) = game.stack.iter().position(|it| it.card == src && it.ability.is_none()) else {
        return Some(());
    };
    let name = game.obj(src).name().to_string();
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Land))
        .collect();
    if !lands.is_empty() && choose_use(game, d, you, &format!("Sacrifice a land to not counter {name}?"))? {
        let chosen = choose_cards(game, d, you, &lands, &lands, 1, 1, "land to sacrifice")?;
        if let Some(&land) = chosen.first() {
            sacrifice(game, land);
            return Some(());
        }
        // Match ManaVortex.java: counter only if the player chose yes and then failed to pay the sacrifice cost.
        if spell_idx < game.stack.len() && game.stack[spell_idx].card == src && !cant_be_countered(game, src) {
            note_countered(game, src, src, you);
            Arc::make_mut(&mut game.stack).retain(|it| it.card != src || it.ability.is_some() || it.delayed.is_some());
        }
    }
    Some(())
}

fn no_lands(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.battlefield.iter().all(|id| !game.has_type(*id, CardType::Land))
}
