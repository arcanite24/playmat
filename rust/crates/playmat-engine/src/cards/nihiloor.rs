//! Nihiloor: "When Nihiloor enters, for each opponent, tap up to one untapped creature you control. When you do, gain
//! control of target creature that player controls with power less than or equal to the tapped creature's power for as
//! long as you control Nihiloor."

use super::*;
use crate::card::{Cmp, TargetDef};
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("Nihiloor.NihiloorControlEffect", apply)];

/// For each opponent, offers to tap up to one untapped creature you control; when one is tapped, queues a reflexive
/// triggered ability to gain control of a target creature an opponent controls with power at most the tapped
/// creature's power while you control Nihiloor. (In 2-player games this targets that exact opponent's creatures;
/// `Filter` cannot pin a specific opponent seat in multiplayer.)
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    for _opp in game.opponents_of(you) {
        let untapped: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                game.obj(o).controller == you && !game.obj(o).tapped && game.has_type(o, CardType::Creature)
            })
            .collect();
        let chosen = choose_cards(game, d, you, &untapped, &untapped, 0, 1, "")?;
        let Some(&perm) = chosen.first() else {
            continue;
        };
        if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).tapped {
            continue;
        }
        tap(game, perm);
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
