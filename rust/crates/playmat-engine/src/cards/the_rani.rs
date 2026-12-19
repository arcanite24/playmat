//! The Rani: "Whenever The Rani enters the battlefield or attacks, create a red Aura enchantment token named Mark of
//! the Rani attached to another target creature. That token has enchant creature and \"Enchanted creature gets +2/+2
//! and is goaded.\""

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TheRani.TheRaniEffect", apply).tokens(&["MarkOfTheRaniToken"])];

/// Creates a Mark of the Rani Aura token attached to the targeted creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let target_zcc = game.obj(target).zcc;
    let def = Arc::new(token.card());
    let mut token_controller = you;
    let mut n = token_copies(game, you, &def) as i32;
    if n > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
        let mut ev = cards::Event {
            amount: n,
            target: Some(src),
            combat: def.is(CardType::Creature),
            ..cards::Event::new(cards::EventType::CreateToken, you)
        };
        if cards::replace_event(game, &mut ev, 0) {
            n = 0;
        } else {
            n = ev.amount.max(0);
            token_controller = ev.player;
        }
    }
    if n > 0 {
        token_image(game, token, src);
    }
    for _ in 0..n {
        let token_def = made_token(game, token_controller, def.clone());
        let id = game.create_obj(token_def, token_controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        game.attach_entering = Some((id, target, target_zcc));
        enter_battlefield(game, d, id, token_controller, false);
        if game.attach_entering.is_some_and(|(a, _, _)| a == id) {
            game.attach_entering = None;
        }
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
