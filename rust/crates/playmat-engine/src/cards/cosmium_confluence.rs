//! Cosmium Confluence: mode 2: "Put three +1/+1 counters on a Cave you control. It becomes a 0/0 Elemental creature
//! with haste. It's still a land."

use super::*;
use crate::card::{AbilityDef, Duration, Filter, Pred, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("CosmiumConfluence.CosmiumConfluenceEffect", apply)];

/// Choose a Cave you control (not targeted), put three +1/+1 counters on it, then animate it indefinitely as a 0/0
/// Elemental creature with haste that is still a land
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let filter = Filter::of(vec![Pred::Subtype { s: "Cave".into() }, Pred::Controller { who: "you".into() }]);
    let possible: Vec<ObjId> = matching(game, &filter, you, cx.source_id())
        .into_iter()
        .filter(|o| game.obj(*o).zone == Zone::Battlefield)
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let Some(&cave) = choose_cards(game, d, you, &possible, &possible, 1, 1, "Cave you control")?.first() else {
        return Some(());
    };
    if game.obj(cave).zone != Zone::Battlefield {
        return Some(());
    }
    add_counters_by(game, cave, "+1/+1", 3, Some(you));
    let token = TokenDef {
        types: vec![CardType::Creature],
        subtypes: vec!["Elemental".into()],
        power: 0,
        toughness: 0,
        abilities: vec![AbilityDef::HasteAbility],
        ..Default::default()
    };
    let e = EffectDef::BecomesCreatureTargetEffect {
        token,
        duration: Duration::WhileOnBattlefield,
        lose_abilities: false,
        still_land: true,
        named: None,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(cave)]);
    (!d.stopped()).then_some(())
}
