//! Recon Craft Theta: "When Recon Craft Theta enters the battlefield, create a 0/0 blue Alien creature token. Put a
//! +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ReconCraftTheta.ReconCraftThetaEffect", apply).tokens(&["Alien00Token"])];

/// Creates a 0/0 blue Alien creature token (respecting token replacements), then puts a +1/+1 counter on each token
/// created.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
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
    let mut created = Vec::new();
    for _ in 0..n {
        let token_def = made_token(game, token_controller, def.clone());
        let id = game.create_obj(token_def, token_controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, token_controller, false);
        if d.stopped() {
            return None;
        }
        created.push((id, game.obj(id).zcc));
    }
    for (tid, tzcc) in created {
        if game.obj(tid).zone == Zone::Battlefield && game.obj(tid).zcc == tzcc {
            add_counters_by(game, tid, "+1/+1", 1, Some(you));
        }
    }
    Some(())
}
