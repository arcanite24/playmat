//! Runed Halo: "As Runed Halo enters, choose a card name. You have protection from the chosen card name."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("RunedHalo.RunedHaloSetProtectionEffect", apply)];

/// Grants the controller a static protection ability from objects with the name chosen by `ChooseACardNameEffect`
/// for as long as Runed Halo remains on the battlefield (saving `printed_def` so leaving restores it).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let source = cx.source_id();
    let Some(name) = game.obj(source).chosen_name.clone().filter(|n| !n.is_empty()) else {
        return Some(());
    };
    let protection =
        AbilityDef::ProtectionAbility { filter: Filter::of(vec![Pred::Name { n: name }]), permanent_only: false };
    let ability = AbilityDef::SimpleStaticAbility {
        effects: vec![EffectDef::GainAbilityControllerEffect {
            ability: Box::new(protection),
            until_end_of_turn: false,
            until_your_next_turn: false,
        }],
        graveyard: false,
        rule: "You have protection from the chosen card name.".to_string(),
    };
    let original = game.obj(source).def.clone();
    let mut def = (*original).clone();
    def.abilities.push(ability);
    let o = game.obj_mut(source);
    if o.printed_def.is_none() {
        o.printed_def = Some(original);
    }
    o.def = Arc::new(def);
    Some(())
}
