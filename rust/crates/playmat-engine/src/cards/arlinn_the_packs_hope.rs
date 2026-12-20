//! Arlinn, the Pack's Hope // Arlinn, the Moon's Fury:
//! Back face 0: "Until end of turn, Arlinn, the Moon's Fury becomes a 5/5 Werewolf creature with trample, indestructible,
//! and haste."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArlinnThePacksHope.ArlinnTheMoonsFuryEffect", apply)];

/// Until end of turn, Arlinn, the Moon's Fury becomes a 5/5 Werewolf creature with trample, indestructible, and haste:
/// layer 4 removes all card types and creature types, adds Creature and Werewolf; layer 6 adds trample, indestructible,
/// and haste; layer 7b sets base power and toughness to 5/5.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let old = game.obj(src).def.clone();
    let mut def = (*old).clone();
    def.types = vec![CardType::Creature];
    def.subtypes.retain(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()));
    def.all_creature_types = false;
    def.subtypes.push("Werewolf".into());
    for ab in [AbilityDef::TrampleAbility, AbilityDef::IndestructibleAbility, AbilityDef::HasteAbility] {
        if !def.abilities.contains(&ab) {
            def.abilities.push(ab);
        }
    }
    def.remove_pt_cda();
    def.power = 5;
    def.toughness = 5;
    let (zcc, at) = (game.obj(src).zcc, game.timestamp());
    game.base_pt_until_eot.push((src, zcc, 5, 5, at));
    let ob = game.obj_mut(src);
    ob.creature_types = None;
    if ob.until_end_of_turn_def.is_none() {
        ob.until_end_of_turn_def = Some(old);
    }
    ob.def = Arc::new(def);
    Some(())
}
