//! Preston Garvey, Minuteman: "At the beginning of combat on your turn, create a green Aura enchantment token named
//! Settlement attached to up to one target land you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PrestonGarveyMinuteman.PrestonGarveyMinutemanEffect", apply).tokens(&["SettlementToken"])];

/// Creates a Settlement Aura token entering attached to the targeted land.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.obj(0)?;
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let token = cx.tokens.first()?;
    let mut controller = cx.controller();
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
        let token_def = made_token(game, controller, def.clone());
        let id = game.create_obj(token_def, controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        if game.obj(target).zone == Zone::Battlefield {
            let zcc = game.obj(target).zcc;
            game.attach_entering = Some((id, target, zcc));
        }
        enter_battlefield(game, d, id, controller, false);
        if game.attach_entering.is_some_and(|(a, _, _)| a == id) {
            game.attach_entering = None;
        }
    }
    Some(())
}
