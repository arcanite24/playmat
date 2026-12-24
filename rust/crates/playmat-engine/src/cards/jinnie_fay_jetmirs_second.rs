//! Jinnie Fay, Jetmir's Second: "If you would create one or more tokens, you may instead create that many 2/2 green
//! Cat creature tokens with haste or that many 3/1 green Dog creature tokens with vigilance."

use super::*;
use crate::card::{Color, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "JinnieFayJetmirsSecond.JinnieFayJetmirsSecondEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let amount = ev.amount;
    if amount < 1 || !choose_use(game, d, cx.controller, "Replace this token event?")? {
        return Some(false);
    }
    let is_cat = ask_choice_bool(
        game,
        d,
        cx.controller,
        "Choose 2/2 Cat or 3/1 Dog".into(),
        "Cat",
        "Dog",
    )?;
    let token = if is_cat {
        TokenDef {
            name: "Cat Token".into(),
            class: "CatHasteToken".into(),
            types: vec![CardType::Creature],
            colors: vec![Color::G],
            subtypes: vec!["Cat".into()],
            supertypes: Vec::new(),
            power: 2,
            toughness: 2,
            abilities: vec![AbilityDef::HasteAbility],
            all_creature_types: false,
            loyalty: None,
            images: std::collections::BTreeMap::new(),
            back: None,
            cost: String::new(),
        }
    } else {
        TokenDef {
            name: "Dog Token".into(),
            class: "DogVigilanceToken".into(),
            types: vec![CardType::Creature],
            colors: vec![Color::G],
            subtypes: vec!["Dog".into()],
            supertypes: Vec::new(),
            power: 3,
            toughness: 1,
            abilities: vec![AbilityDef::VigilanceAbility],
            all_creature_types: false,
            loyalty: None,
            images: std::collections::BTreeMap::new(),
            back: None,
            cost: String::new(),
        }
    };
    let def = Arc::new(token.card());
    for _ in 0..amount {
        let id = game.create_obj(Arc::clone(&def), cx.controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, cx.controller, false);
        if d.stopped() {
            return None;
        }
    }
    Some(true)
}
