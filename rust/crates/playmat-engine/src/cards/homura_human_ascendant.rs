//! Homura, Human Ascendant: "When Homura dies, return it to the battlefield flipped."
//! Flipped side (Homura's Essence): Legendary Enchantment, Red, "Creatures you control get +2/+2 and have flying and
//! \"{R}: This creature gets +1/+0 until end of turn.\""

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HomuraHumanAscendant.HomuraReturnFlippedSourceEffect", apply)];

/// Returns Homura from the graveyard to the battlefield flipped into Homura's Essence.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Graveyard {
        return Some(());
    }
    enter_battlefield(game, d, src, cx.controller(), false);
    if d.stopped() {
        return None;
    }
    if game.obj(src).zone == Zone::Battlefield {
        let prev_name = game.obj(src).name().to_string();
        let cur = game.obj(src).def.clone();
        let mut flipped_def = (*cur).clone();
        flipped_def.name = "Homura's Essence".to_string();
        flipped_def.supertypes = vec!["LEGENDARY".to_string()];
        flipped_def.types = vec![crate::card::CardType::Enchantment];
        flipped_def.subtypes.clear();
        flipped_def.colors = vec![crate::card::Color::R];
        flipped_def.power = 0;
        flipped_def.toughness = 0;
        let creatures = Filter::creatures();
        let firebreathing = crate::card::AbilityDef::SimpleActivatedAbility {
            effects: vec![EffectDef::BoostSourceEffect {
                power: crate::card::Amount::Fixed(1),
                toughness: crate::card::Amount::Fixed(0),
                duration: crate::card::Duration::EndOfTurn,
            }],
            cost: vec![crate::card::CostDef::ManaCost { cost: "{R}".to_string() }],
            targets: Vec::new(),
            rule: "{R}: {this} gets +1/+0 until end of turn.".to_string(),
            min_x: 0,
            cant_be_copied: false,
            modes: Vec::new(),
            mode_count: None,
            may_activate: None,
        };
        flipped_def.abilities = vec![crate::card::AbilityDef::SimpleStaticAbility {
            effects: vec![
                EffectDef::BoostControlledEffect {
                    power: crate::card::Amount::Fixed(2),
                    toughness: crate::card::Amount::Fixed(2),
                    duration: crate::card::Duration::WhileOnBattlefield,
                    filter: creatures.clone(),
                    exclude_source: false,
                },
                EffectDef::GainAbilityControlledEffect {
                    ability: Box::new(crate::card::AbilityDef::FlyingAbility),
                    duration: crate::card::Duration::WhileOnBattlefield,
                    filter: creatures.clone(),
                    exclude_source: false,
                },
                EffectDef::GainAbilityControlledEffect {
                    ability: Box::new(firebreathing),
                    duration: crate::card::Duration::WhileOnBattlefield,
                    filter: creatures,
                    exclude_source: false,
                },
            ],
            graveyard: false,
            rule: "Creatures you control get +2/+2 and have flying and \"{R}: This creature gets +1/+0 until end of turn.\"".to_string(),
        }];
        let obj = game.obj_mut(src);
        if obj.printed_def.is_none() {
            obj.printed_def = Some(cur);
        }
        obj.def = Arc::new(flipped_def);
        obj.flipped = true;
        if log::kept(game) {
            log::inform(game, format!("{} flips {}", log::player(cx.controller()), prev_name));
        }
    }
    Some(())
}
