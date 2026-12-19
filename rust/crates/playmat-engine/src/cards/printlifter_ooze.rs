//! Printlifter Ooze: "Whenever Printlifter Ooze or another creature you control is turned face up, create a 0/0 green
//! Ooze creature token with trample. The token enters with X +1/+1 counters on it, where X is the number of other
//! creatures you control."

use super::*;
use crate::card::CounterDef;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PrintlifterOoze.PrintlifterOozeEffect", apply).tokens(&["OozeTrampleToken"])];

/// Creates a 0/0 green Ooze token with trample entering with +1/+1 counters equal to creatures you already control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let token = cx.tokens.first()?;
    let mut controller = cx.controller();
    let x_val = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == controller && game.has_type(id, CardType::Creature))
        .count() as i32;
    let def = Arc::new(token.card());
    let mut n = token_copies(game, controller, &def) as i32;
    if n > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
        let mut ev = cards::Event {
            amount: n,
            target: Some(cx.source_id()),
            combat: def.is(CardType::Creature),
            ..cards::Event::new(cards::EventType::CreateToken, controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            n = 0;
        } else {
            n = ev.amount.max(0);
            controller = ev.player;
        }
    }
    if n > 0 {
        token_image(game, token, cx.source_id());
    }
    for _ in 0..n {
        let mut token_def = made_token(game, controller, def.clone());
        if x_val > 0 {
            Arc::make_mut(&mut token_def).abilities.push(AbilityDef::EntersBattlefieldAbility {
                effects: vec![EffectDef::AddCountersSourceEffect {
                    counter: CounterDef { name: "+1/+1".into(), amount: x_val },
                    amount: None,
                }],
                condition: None,
                optional: false,
                rule: String::new(),
            });
        }
        let id = game.create_obj(token_def, controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, controller, false);
    }
    Some(())
}
