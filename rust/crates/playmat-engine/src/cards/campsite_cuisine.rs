//! Campsite Cuisine: "Whenever this enchantment or a legendary creature you control enters, create a Food token.
//! Whenever you attack, you may sacrifice X Foods. When you do, up to X target attacking creatures each get +3/+3
//! and gain trample and indestructible until end of turn."

use super::*;
use crate::card::{Duration, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("CampsiteCuisine.CampsiteCuisineEffect", apply)];

/// Lets the controller sacrifice any number of Foods; if at least one is sacrificed, fires the reflexive trigger
/// targeting up to that many attacking creatures.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let foods: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_subtype(id, "Food"))
        .collect();
    let chosen = if foods.is_empty() {
        let _ = ask(game, d, you, &Query::Cards { objs: Vec::new(), required: false });
        if d.stopped() {
            return None;
        }
        Vec::new()
    } else {
        choose_cards_rounds(game, d, you, &foods, 0, foods.len())?
    };
    let mut count = 0usize;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
            if game.obj(id).zone != Zone::Battlefield {
                count += 1;
            }
        }
    }
    if count < 1 {
        return Some(());
    }
    let target = TargetDef::TargetPermanent {
        filter: Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Attacking]),
        min: 0,
        max: count,
        distribute: None,
        x_count: false,
        count: None,
    };
    let effects = vec![
        EffectDef::BoostTargetEffect {
            power: Amount::Fixed(3),
            toughness: Amount::Fixed(3),
            duration: Duration::EndOfTurn,
        },
        EffectDef::GainAbilityTargetEffect {
            ability: Box::new(AbilityDef::TrampleAbility),
            duration: Duration::EndOfTurn,
        },
        EffectDef::GainAbilityTargetEffect {
            ability: Box::new(AbilityDef::IndestructibleAbility),
            duration: Duration::EndOfTurn,
        },
    ];
    let delayed = Delayed {
        rule: "up to X target attacking creatures each get +3/+3 and gain trample and indestructible until end of turn."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects,
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
