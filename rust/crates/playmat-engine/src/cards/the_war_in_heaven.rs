//! The War in Heaven: "III -- Choose up to three target creature cards with total mana value 8 or less in your
//! graveyard. Return each of them to the battlefield with a necrodermis counter on it. They're artifacts in addition to
//! their other types."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheWarInHeaven.TheWarInHeavenEffect", apply),
    Handler::target(
        "TheWarInHeaven.TheWarInHeavenTarget",
        "new TargetCardInYourGraveyard(0, 3, StaticFilters.FILTER_CARD_CREATURE, false)",
        can_target,
    ),
];

/// Enforces total mana value 8 or less across the already-chosen targets and `id`.
fn can_target(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let mut total = game.obj(id).def.mana_value();
    for t in &game.chosen_before {
        if let Target::Obj(o) = t {
            if *o != id {
                total += game.obj(*o).def.mana_value();
            }
        }
    }
    total <= 8
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for card in cx.objs(0) {
        if game.obj(card).zone != Zone::Graveyard {
            continue;
        }
        if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield {
            add_counters_by(game, card, "necrodermis", 1, Some(you));
            let e = EffectDef::AddCardTypeTargetEffect {
                types: vec![CardType::Artifact],
                duration: Duration::WhileOnBattlefield,
            };
            cx.run_on(game, d, &[e], vec![Target::Obj(card)]);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
