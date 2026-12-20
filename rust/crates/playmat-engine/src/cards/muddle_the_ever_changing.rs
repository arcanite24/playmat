//! Muddle, the Ever-Changing: "Whenever you cast an instant or sorcery spell, Muddle becomes a copy of up to one target
//! nonlegendary creature you control until end of turn, except it has myriad."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MuddleTheEverChanging.MuddleTheEverChangingCopySelfEffect", copy_self)];

/// Makes this permanent a copy of the targeted nonlegendary creature until end of turn, adding myriad to the copied
/// definition.
fn copy_self(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(creature) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let mut def = (*game.obj(creature).copiable()).clone();
    let myriad: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility",
        "on": { "e": "attacks" },
        "effects": [{ "class": "MyriadEffect" }],
        "rule": "myriad <i>(Whenever this creature attacks, for each opponent other than the defending player, put a token that's a copy of this creature onto the battlefield tapped and attacking that player or a planeswalker they control. Exile those tokens at the end of combat.)</i>"
    }))
    .ok()?;
    def.abilities.push(myriad);
    become_copy_until_end_of_turn(game, cx.source_id(), Arc::new(def));
    Some(())
}
