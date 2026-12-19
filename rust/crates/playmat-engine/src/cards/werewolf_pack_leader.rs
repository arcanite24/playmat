//! Werewolf Pack Leader: "{3}{G}: Until end of turn, Werewolf Pack Leader has base power and toughness 5/3, gains
//! trample, and is a Werewolf."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WerewolfPackLeader.WerewolfPackLeaderEffect", apply)];

/// Until end of turn: layer 4 removes all creature types and adds Werewolf (non-creature subtypes stay), layer 6
/// grants trample, and layer 7b sets base power and toughness to 5/3 with its own timestamp.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let old = game.obj(src).def.clone();
    let mut def = (*old).clone();
    def.subtypes.retain(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()));
    def.all_creature_types = false;
    def.subtypes.push("Werewolf".into());
    if !def.abilities.contains(&AbilityDef::TrampleAbility) {
        def.abilities.push(AbilityDef::TrampleAbility);
    }
    def.remove_pt_cda();
    def.power = 5;
    def.toughness = 3;
    let (zcc, at) = (game.obj(src).zcc, game.timestamp());
    game.base_pt_until_eot.push((src, zcc, 5, 3, at));
    let ob = game.obj_mut(src);
    ob.creature_types = None;
    if ob.until_end_of_turn_def.is_none() {
        ob.until_end_of_turn_def = Some(old);
    }
    ob.def = Arc::new(def);
    Some(())
}
