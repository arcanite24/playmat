//! Stridehangar Automaton: "If one or more artifact tokens would be created under your control, those tokens plus an
//! additional 1/1 colorless Thopter artifact creature token with flying are created instead."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "StridehangarAutomaton.StridehangarAutomatonReplacementEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
        && ev.amount > 0
        && ev.token.as_ref().is_some_and(|t| t.types.contains(&CardType::Artifact))
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let token = TokenDef {
        name: "Thopter".into(),
        class: "ThopterColorlessToken".into(),
        types: vec![CardType::Artifact, CardType::Creature],
        colors: Vec::new(),
        subtypes: vec!["Thopter".into()],
        supertypes: Vec::new(),
        power: 1,
        toughness: 1,
        abilities: vec![AbilityDef::FlyingAbility],
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let token_def = Arc::new(token.card());
    let id = game.create_obj(token_def, cx.controller, Zone::Library);
    let o = game.obj_mut(id);
    o.token = true;
    o.trigger_order = (1 << 32) + id.0 as u64;
    enter_battlefield(game, d, id, cx.controller, false);
    if d.stopped() {
        return None;
    }
    Some(false)
}
