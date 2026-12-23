//! Flitwing, Lyev Detective: "Flying. If you would create one or more tokens, you may create that many Clue tokens
//! instead."

use super::*;
use crate::card::{Amount, CostDef, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "FlitwingLyevDetective.FlitwingLyevDetectiveEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let amount = ev.amount;
    if amount < 1 || !choose_use(game, d, cx.controller, "Replace this create token event with Clues?")? {
        return Some(false);
    }
    let clue_ability = AbilityDef::SimpleActivatedAbility {
        effects: vec![EffectDef::DrawCardSourceControllerEffect { amount: Amount::Fixed(1) }],
        cost: vec![CostDef::ManaCost { cost: "{2}".into() }, CostDef::SacrificeSourceCost],
        targets: Vec::new(),
        rule: "{2}, Sacrifice this artifact: Draw a card.".into(),
        min_x: 0,
        cant_be_copied: false,
        modes: Vec::new(),
        mode_count: None,
        may_activate: None,
    };
    let clue = TokenDef {
        name: "Clue Token".into(),
        class: "ClueArtifactToken".into(),
        types: vec![CardType::Artifact],
        colors: Vec::new(),
        subtypes: vec!["Clue".into()],
        supertypes: Vec::new(),
        power: 0,
        toughness: 0,
        abilities: vec![clue_ability],
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let clue_def = Arc::new(clue.card());
    for _ in 0..amount {
        let id = game.create_obj(Arc::clone(&clue_def), cx.controller, Zone::Library);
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
