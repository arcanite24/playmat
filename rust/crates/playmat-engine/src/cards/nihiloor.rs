//! Nihiloor: "Whenever you attack with a creature you don't own, you gain 2 life and that player loses 2 life."

use super::*;
use crate::card::{Cmp, Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Nihiloor.NihiloorControlEffect", apply_control),
    Handler::effect("Nihiloor.NihiloorLoseLifeEffect", apply_lose_life),
];

/// For each opponent, optionally taps an untapped creature you control and queues a reflexive trigger to gain control
/// of a creature that opponent controls with power less than or equal to the tapped creature's power.
fn apply_control(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let opps: Vec<Seat> = (0..game.seats()).filter(|&p| p != you && !game.player(p).lost).collect();
    for _opp in opps {
        let untapped: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                !game.obj(o).phased_out
                    && game.obj(o).controller == you
                    && game.has_type(o, CardType::Creature)
                    && !game.obj(o).tapped
            })
            .collect();
        if untapped.is_empty() {
            continue;
        }
        let chosen = choose_cards_rounds(game, d, you, &untapped, 0, 1)?;
        let Some(&perm) = chosen.first() else {
            continue;
        };
        if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).tapped {
            continue;
        }
        tap_permanent(game, perm);
        let power = game.power_toughness(perm).0;
        let filter = Filter(vec![
            Pred::Type { t: CardType::Creature },
            Pred::Controller { who: "opponent".into() },
            Pred::Power { cmp: Cmp::OrLess, n: power },
        ]);
        let delayed = Delayed {
            rule: "gain control of target creature that player controls with power less than or equal to the tapped creature's power for as long as you control {this}".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::GainControlTargetEffect { duration: "WhileControlled".into() }],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: vec![TargetDef::TargetPermanent {
                filter,
                min: 1,
                max: 1,
                distribute: None,
                x_count: false,
                count: None,
            }],
            condition: None,
        };
        game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}

/// Owner of the attacking creature loses 2 life.
fn apply_lose_life(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else {
        return Some(());
    };
    let owner = game.obj(creature).owner;
    lose_life_by(game, owner, 2, Some(cx.source_id()), false);
    Some(())
}
