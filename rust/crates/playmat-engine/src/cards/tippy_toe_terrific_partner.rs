//! Tippy-Toe, Terrific Partner: "If you would create one or more tokens, instead create those tokens plus an
//! additional Food token. At the beginning of your end step, if you gained life this turn, draw a card."

use super::*;
use crate::card::{Amount, CostDef, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "TippyToeTerrificPartner.TippyToeTerrificPartnerEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let food_ability = AbilityDef::SimpleActivatedAbility {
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
        abilities: vec![food_ability],
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let food_def = Arc::new(food.card());
    let id = game.create_obj(food_def, cx.controller, Zone::Library);
    let o = game.obj_mut(id);
    o.token = true;
    o.trigger_order = (1 << 32) + id.0 as u64;
    enter_battlefield(game, d, id, cx.controller, false);
    if d.stopped() {
        return None;
    }
    Some(false)
}
