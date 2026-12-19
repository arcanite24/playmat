//! Lightform: "When Lightform enters the battlefield, it becomes an Aura with enchant creature. Manifest the top card
//! of your library and attach Lightform to it. Enchanted creature has flying and lifelink."

use super::*;
use crate::card::{Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Lightform.BecomesAuraAttachToManifestSourceEffect", apply)];

/// Manifests the top card of the controller's library, then turns this permanent into an Aura with enchant creature
/// (preserving its existing abilities and saving its printed def so leaving the battlefield restores it) and attaches
/// it to the manifested creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let enchantment = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(top) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let made = manifest(game, d, you, &[top], false);
    if d.stopped() {
        return None;
    }
    let Some(&enchanted) = made.first() else {
        return Some(());
    };
    if cx.source_on_battlefield(game) && game.obj(enchanted).zone == Zone::Battlefield {
        let original = game.obj(enchantment).def.clone();
        let mut aura = (*original).clone();
        if !aura.subtypes.iter().any(|s| s == "Aura") {
            aura.subtypes.push("Aura".to_string());
        }
        aura.spell.targets = vec![TargetDef::TargetPermanent {
            filter: Filter::of(vec![Pred::Type { t: CardType::Creature }]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }];
        if !aura
            .abilities
            .iter()
            .any(|a| matches!(a, AbilityDef::SimpleStaticAbility { rule, .. } if rule == "Enchant creature"))
        {
            aura.abilities.push(AbilityDef::SimpleStaticAbility {
                effects: Vec::new(),
                graveyard: false,
                rule: "Enchant creature".to_string(),
            });
        }
        let target_zcc = game.obj(enchanted).zcc;
        {
            let o = game.obj_mut(enchantment);
            if o.printed_def.is_none() {
                o.printed_def = Some(original);
            }
            o.def = Arc::new(aura);
        }
        game.attach_to(enchantment, enchanted, target_zcc);
    }
    Some(())
}
