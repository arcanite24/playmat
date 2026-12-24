//! Honest Work: "When this Aura enters, tap enchanted creature and remove all counters from it. Enchanted creature
//! loses all abilities and is a Citizen with base power and toughness 1/1 and '{T}: Add {C}' named Humble Merchant."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HonestWork.HonestWorkCountersEffect", apply),
    Handler::continuous("HonestWork.HonestWorkAbilityEffect", is_attached, Layer::SetSubTypes(citizen_only))
        .and_layers(&[
            Layer::SetName(humble_merchant),
            Layer::LoseAllAbilities,
            Layer::Ability(colorless_mana),
            Layer::SetPt(one_one),
        ]),
];

/// Matches the creature this Aura is currently attached to.
fn is_attached(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id)
}

fn citizen_only(_: &Game, _: &StaticCx, _: ObjId) -> Option<Vec<String>> {
    Some(vec!["Citizen".into()])
}

fn humble_merchant(_: &Game, _: &StaticCx, _: ObjId) -> Option<String> {
    Some("Humble Merchant".into())
}

fn colorless_mana(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::ColorlessManaAbility {
        effects: Vec::new(),
        cost: Vec::new(),
        no_tap: false,
        amount: 1,
        two_if_exiled: false,
        any_color_with: None,
        rule: "{T}: Add {C}.".into(),
    }]
}

fn one_one(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (1, 1)
}

/// Removes every counter from the permanent this Aura is (or was when it entered) attached to.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.attached(src).or_else(|| {
        let (to, zcc) = game.obj(src).lki_attached_to?;
        (game.obj(to).zone == Zone::Battlefield && game.obj(to).zcc == zcc).then_some(to)
    })?;
    let counters = game.obj(o).counters.clone();
    for (name, n) in counters {
        if n > 0 {
            game.obj_mut(o).add_counters(&name, -n);
        }
    }
    game.obj_mut(o).counters.retain(|(_, k)| *k > 0);
    Some(())
}
