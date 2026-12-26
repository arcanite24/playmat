//! Fallaji Antiquarian: "Haste. When Fallaji Antiquarian enters, conjure a duplicate of another target nontoken
//! creature or artifact you control into your graveyard. The duplicate perpetually gains unearth {1}{R}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FallajiAntiquarian.FallajiAntiquarianEffect", apply)];

/// Creates a duplicate card of the targeted nontoken creature or artifact in its controller's graveyard with
/// unearth {1}{R} added to its abilities.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let you = cx.controller();
    let target_obj = game.obj(target);
    let mut def = (*target_obj.printed_def.as_ref().unwrap_or(&target_obj.def)).clone();
    let unearth: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "GraveyardActivatedAbility",
        "cost": [{"class": "ManaCost", "cost": "{1}{R}"}],
        "effects": [{"class": "UnearthEffect"}],
        "rule": "Unearth {1}{R} <i>({1}{R}: Return this card from your graveyard to the battlefield. It gains haste. Exile it at the beginning of the next end step or if it would leave the battlefield. Unearth only as a sorcery.)</i>",
        "sorcery": true
    }))
    .expect("FallajiAntiquarian unearth ability");
    def.abilities.push(unearth);
    let dup = game.create_obj(Arc::new(def), you, Zone::Graveyard);
    Arc::make_mut(&mut game.player_mut(you).graveyard).push(dup);
    Some(())
}
