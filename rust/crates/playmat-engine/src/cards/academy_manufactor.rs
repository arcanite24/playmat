//! Academy Manufactor: "If you would create a Clue, Food, or Treasure token, instead create one of each."

use super::*;
use crate::card::{Amount, CostDef, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "AcademyManufactor.AcademyManufactorEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

fn is_cft(token: &TokenDef) -> bool {
    token.subtypes.iter().any(|s| s == "Clue" || s == "Food" || s == "Treasure")
}

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0 && ev.token.as_ref().is_some_and(is_cft)
}

fn spawn_token(game: &mut Game, d: &mut dyn Decider, controller: Seat, token: &TokenDef, count: i32) -> Option<()> {
    let def = Arc::new(token.card());
    for _ in 0..count {
        let id = game.create_obj(Arc::clone(&def), controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, controller, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let count = ev.amount;
    if count <= 0 {
        return Some(false);
    }
    let clue = TokenDef {
        name: "Clue Token".into(),
        class: "ClueArtifactToken".into(),
        types: vec![CardType::Artifact],
        colors: Vec::new(),
        subtypes: vec!["Clue".into()],
        supertypes: Vec::new(),
        power: 0,
        toughness: 0,
        abilities: vec![AbilityDef::SimpleActivatedAbility {
            effects: vec![EffectDef::DrawCardSourceControllerEffect { amount: Amount::Fixed(1) }],
            cost: vec![CostDef::ManaCost { cost: "{2}".into() }, CostDef::SacrificeSourceCost],
            targets: Vec::new(),
            rule: "{2}, Sacrifice this artifact: Draw a card.".into(),
            min_x: 0,
            cant_be_copied: false,
            modes: Vec::new(),
            mode_count: None,
            may_activate: None,
        }],
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let food = TokenDef {
        name: "Food Token".into(),
        class: "FoodToken".into(),
        types: vec![CardType::Artifact],
        colors: Vec::new(),
        subtypes: vec!["Food".into()],
        supertypes: Vec::new(),
        power: 0,
        toughness: 0,
        abilities: vec![AbilityDef::SimpleActivatedAbility {
            effects: vec![EffectDef::GainLifeEffect { amount: Amount::Fixed(3) }],
            cost: vec![
                CostDef::ManaCost { cost: "{2}".into() },
                CostDef::TapSourceCost,
                CostDef::SacrificeSourceCost,
            ],
            targets: Vec::new(),
            rule: "{2}, {T}, Sacrifice {this}: You gain 3 life.".into(),
            min_x: 0,
            cant_be_copied: false,
            modes: Vec::new(),
            mode_count: None,
            may_activate: None,
        }],
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let treasure = TokenDef {
        name: "Treasure Token".into(),
        class: "TreasureToken".into(),
        types: vec![CardType::Artifact],
        colors: Vec::new(),
        subtypes: vec!["Treasure".into()],
        supertypes: Vec::new(),
        power: 0,
        toughness: 0,
        abilities: vec![AbilityDef::AnyColorManaAbility {
            amount: 1,
            effects: Vec::new(),
            cost: vec![CostDef::SacrificeSourceCost],
            no_tap: false,
            rule: "{T}, Sacrifice this artifact: Add one mana of any color.".into(),
        }],
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    spawn_token(game, d, cx.controller, &clue, count)?;
    spawn_token(game, d, cx.controller, &food, count)?;
    spawn_token(game, d, cx.controller, &treasure, count)?;
    Some(true)
}
