//! Dollhouse of Horrors: "{1}, {T}, Exile a creature card from your graveyard: Create a token that's a copy of the
//! exiled card, except it's a 0/0 Construct artifact in addition to its other types and it has 'This creature gets
//! +1/+1 for each Construct you control.' It gains haste until end of turn. Activate only as a sorcery."

use super::*;
use crate::card::{Amount, Duration, Filter, Pred, Value};

pub const HANDLERS: &[Handler] = &[Handler::effect("DollhouseOfHorrors.DollhouseOfHorrorsEffect", apply)];

/// Token copy of the card exiled to pay the cost: 0/0 Construct artifact in addition to its other types, with the
/// static +1/+1 per Construct you control ability, and haste until end of turn
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = cx.item.cost_exiled.first() else { return Some(()) };
    let constructs = Amount::Of(Value::Permanents {
        filter: Filter::of(vec![
            Pred::Subtype { s: "Construct".into() },
            Pred::Controller { who: "you".into() },
        ]),
    });
    let mods = |def: &mut CardDef| {
        if !def.types.contains(&CardType::Artifact) {
            def.types.push(CardType::Artifact);
        }
        if !def.subtypes.iter().any(|s| s == "Construct") {
            def.subtypes.push("Construct".into());
        }
        def.remove_pt_cda();
        def.power = 0;
        def.toughness = 0;
        def.abilities.push(AbilityDef::SimpleStaticAbility {
            effects: vec![EffectDef::BoostSourceEffect {
                power: constructs.clone(),
                toughness: constructs.clone(),
                duration: Duration::WhileOnBattlefield,
            }],
            graveyard: false,
            rule: "This creature gets +1/+1 for each Construct you control.".into(),
        });
    };
    let made = token_copy_modified(game, d, card, you, 1, &mods);
    if d.stopped() {
        return None;
    }
    for t in made {
        if game.obj(t).zone == Zone::Battlefield {
            grant(game, t, &AbilityDef::HasteAbility);
        }
    }
    Some(())
}
