//! Promise of Power: "Create an X/X black Demon creature token with flying, where X is the number of cards in your
//! hand."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PromiseOfPower.PromiseOfPowerEffect", apply).tokens(&["DemonFlyingToken"])];

/// Creates a black Demon token with flying whose power and toughness equal the controller's hand size.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let token = cx.tokens.first()?;
    let mut controller = cx.controller();
    let size = game.player(controller).hand.len() as i32;
    let def = Arc::new(CardDef { power: size, toughness: size, ..token.card() });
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
        let token_def = made_token(game, controller, def.clone());
        let id = game.create_obj(token_def, controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, controller, false);
    }
    Some(())
}
