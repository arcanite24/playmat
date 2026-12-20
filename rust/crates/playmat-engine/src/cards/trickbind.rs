//! Trickbind: "Split second. Counter target activated or triggered ability. If a permanent's ability is countered this
//! way, activated abilities of that permanent can't be activated this turn."

use super::*;

const CANT_ACTIVATE: &str = "Trickbind.TrickbindCantActivateEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Trickbind.TrickbindCounterEffect", counter_ability),
    Handler::rule(CANT_ACTIVATE, Rule::CantUseActivatedAbilities(cant_use)),
];

/// Counters the targeted activated or triggered ability; if its source permanent is on the battlefield, its activated
/// abilities (including mana abilities) can't be activated for the rest of the turn.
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
