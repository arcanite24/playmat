//! Interdict: "Counter target activated ability from an artifact, creature, enchantment, or land. That permanent's
//! activated abilities can't be activated this turn. Draw a card."

use super::*;

const CANT_ACTIVATE: &str = "Interdict.InterdictCantActivateEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("Interdict.InterdictPredicate", is_valid_source),
    Handler::effect("Interdict.InterdictCounterEffect", counter_ability),
    Handler::rule("Interdict.InterdictCantActivateEffect", Rule::CantUseActivatedAbilities(cant_use)),
];

/// Matches stack objects whose source object is an artifact, creature, enchantment, or land.
fn is_valid_source(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.has_type(id, CardType::Artifact)
        || game.has_type(id, CardType::Enchantment)
        || game.has_type(id, CardType::Creature)
        || game.has_type(id, CardType::Land)
}

/// Counters the targeted activated ability; if its source permanent is still on the battlefield, locks its activated
/// abilities (including mana abilities) for the rest of the turn.
fn counter_ability(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let Some(idx) = game.stack.iter().rposition(|i| i.card == target && (i.ability.is_some() || i.delayed.is_some()))
    else {
        return Some(());
    };
    Arc::make_mut(&mut game.stack).remove(idx);
    if game.obj(target).zone == Zone::Battlefield {
        let handler = serde_json::from_value(serde_json::json!(CANT_ACTIVATE)).ok()?;
        let effect = EffectDef::CardStatic {
            handler,
            args: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
            abilities: Vec::new(),
        };
        cx.run_on(game, d, &[effect], vec![Target::Obj(target)]);
    }
    Some(())
}

fn cant_use(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
}
