//! Hans Eriksson: "Whenever Hans Eriksson attacks, reveal the top card of your library. If it's a creature card, put
//! it onto the battlefield tapped and attacking defending player or a planeswalker they control. Otherwise, put that
//! card into your hand. When you put a creature card onto the battlefield this way, it fights {this}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HansEriksson.HansErikssonEffect", apply)];

/// Reveals the top card, puts a creature card onto the battlefield tapped and attacking (with a reflexive fight
/// trigger), or puts a noncreature card into hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(card) = game.player(controller).library.first().copied() else { return Some(()) };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if !game.has_type(card, CardType::Creature) {
        game.move_to(card, Zone::Hand);
        return Some(());
    }
    enter_battlefield(game, d, card, controller, false);
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let defending = cx.player(0).unwrap_or_else(|| game.opponent(controller));
    let pws: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            let o = game.obj(*id);
            !o.phased_out && o.controller == defending && game.has_type(*id, CardType::Planeswalker)
        })
        .collect();
    let (defender, pw) = if pws.is_empty() {
        (defending, None)
    } else {
        let prev_choosing = game.choosing_player;
        game.choosing_player = true;
        let q = Query::Target { players: vec![defending], objs: pws.clone(), required: true };
        let chosen = loop {
            match ask(game, d, controller, &q) {
                Answer::Player(p) if p == defending => break (defending, None),
                Answer::Obj(o) if pws.contains(&o) => {
                    let pw_zcc = game.obj(o).zcc;
                    break (defending, Some((o, pw_zcc)));
                }
                Answer::Stop => {
                    game.choosing_player = prev_choosing;
                    return None;
                }
                _ => {}
            }
            if d.stopped() {
                game.choosing_player = prev_choosing;
                return None;
            }
        };
        game.choosing_player = prev_choosing;
        chosen
    };
    sneak_enters(game, card, controller, defender, pw);
    let card_zcc = game.obj(card).zcc;
    let delayed = Delayed {
        rule: "When you put a creature card onto the battlefield this way, it fights {this}.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::FightTargetSourceEffect],
        source_zcc: cx.source.1,
        fixed: vec![(card, card_zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), controller) });
    Some(())
}
