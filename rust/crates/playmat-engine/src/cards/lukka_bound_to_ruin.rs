//! Lukka, Bound to Ruin:
//! "Compleated
//! +1: Add {R}{G}. Spend this mana only to cast creature spells or activate abilities of creatures.
//! -1: Create a 3/3 green Phyrexian Beast creature token with toxic 1.
//! -4: Lukka deals X damage divided as you choose among any number of target creatures and/or planeswalkers, where X is
//! the greatest power among creatures you control as you activate this ability."

use super::*;
use crate::card::{AbilityDef, Color, Mana};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LukkaBoundToRuin.LukkaBoundToRuinManaEffect", add_mana),
    Handler::target(
        "LukkaBoundToRuin.LukkaBoundToRuinAdjuster",
        "new TargetCreatureOrPlaneswalkerAmount(GreatestAmongPermanentsValue.POWER_CONTROLLED_CREATURES)",
        always_legal,
    ),
];

/// Adds {R}{G} conditional mana that can only be spent to cast creature spells or activate abilities of creatures.
fn add_mana(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut m = Mana::of(Color::R, 1);
    m.colored[Color::G.index()] += 1;
    let spec = serde_json::json!({
        "class": "ConditionalManaAbility",
        "filter": [{"p": "type", "t": "CREATURE"}],
        "creature_abilities": true,
    });
    let Ok(mut ability) = serde_json::from_value::<AbilityDef>(spec) else { return Some(()) };
    if let AbilityDef::ConditionalManaAbility { mana, .. } = &mut ability {
        *mana = Some(m);
    }
    let k = game.effect_mana.len();
    Arc::make_mut(&mut game.effect_mana).push(ability);
    game.player_mut(you).conditional_pool.push((m, cx.source_id(), EFFECT_MANA + k));
    Some(())
}

/// Target adjuster filter is already restricted to creatures and planeswalkers by its base target.
fn always_legal(_game: &Game, _seat: Seat, _source: Option<ObjId>, _id: ObjId) -> bool {
    true
}
