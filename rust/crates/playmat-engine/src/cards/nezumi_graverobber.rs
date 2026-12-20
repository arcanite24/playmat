//! Nezumi Graverobber: "{1}{B}: Exile target card from an opponent's graveyard. If no cards are in that graveyard,
//! flip Nezumi Graverobber." (Flips into Nighteyes the Desecrator, 4/2 Legendary Rat Wizard with "{4}{B}: Put target
//! creature card from a graveyard onto the battlefield under your control.")

use super::*;
use crate::card::TargetDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("NezumiGraverobber.NezumiGraverobberFlipEffect", apply)];

/// If the targeted card's owner's graveyard is now empty, flips Nezumi Graverobber into Nighteyes the Desecrator.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    let owner = game.obj(card).owner;
    if !game.player(owner).graveyard.is_empty() {
        return Some(());
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    if game.obj(src).flipped {
        return Some(());
    }
    let prev_name = game.obj(src).name().to_string();
    let cur = game.obj(src).def.clone();
    let mut flipped_def = (*cur).clone();
    flipped_def.name = "Nighteyes the Desecrator".to_string();
    flipped_def.supertypes = vec!["LEGENDARY".to_string()];
    flipped_def.types = vec![CardType::Creature];
    flipped_def.subtypes = vec!["Rat".to_string(), "Wizard".to_string()];
    flipped_def.colors = vec![Color::B];
    flipped_def.power = 4;
    flipped_def.toughness = 2;
    flipped_def.abilities = vec![AbilityDef::SimpleActivatedAbility {
        effects: vec![EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
            tapped: false,
            owner: false,
            from_exile: false,
            transformed: false,
            counters: None,
            attacking: false,
        }],
        cost: vec![crate::card::CostDef::ManaCost { cost: "{4}{B}".to_string() }],
        targets: vec![TargetDef::TargetCardInGraveyard {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
            min: 1,
            max: 1,
            single: false,
            max_x: false,
            x_count: false,
            count: None,
            permanents: None,
            exiled: None,
        }],
        rule: "{4}{B}: Put target creature card from a graveyard onto the battlefield under your control.".to_string(),
        min_x: 0,
        cant_be_copied: false,
        modes: Vec::new(),
        mode_count: None,
        may_activate: None,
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
    Some(())
}
