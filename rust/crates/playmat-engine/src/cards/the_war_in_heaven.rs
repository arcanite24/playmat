//! The War in Heaven: "III -- Choose up to three target creature cards with total mana value 8 or less in your
//! graveyard. Return each of them to the battlefield with a necrodermis counter on it. They're artifacts in addition to
//! their other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheWarInHeaven.TheWarInHeavenEffect", apply)];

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
