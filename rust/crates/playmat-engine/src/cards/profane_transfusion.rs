//! Profane Transfusion: "You create an X/X colorless Phyrexian Horror artifact creature token, where X is the
//! difference between those players' life totals."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ProfaneTransfusion.ProfaneTransfusionEffect", apply).tokens(&["PhyrexianRebirthHorrorToken"])];

/// Creates a Phyrexian Horror token whose power and toughness equal the absolute life difference of the two targets.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let players: Vec<Seat> = cx
        .legal
        .first()
        .map(|ts| ts.iter().filter_map(|t| if let Target::Player(p) = t { Some(*p) } else { None }).collect())
        .unwrap_or_default();
    if players.len() < 2 {
        return Some(());
    }
    let diff = (game.player(players[0]).life - game.player(players[1]).life).abs();
    let token = cx.tokens.first()?;
    let mut controller = cx.controller();
    let def = Arc::new(CardDef { power: diff, toughness: diff, ..token.card() });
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
