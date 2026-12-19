//! Strax, Sontaran Nurse: "Grenades! - {2}, {T}, Sacrifice an artifact: Choose a player at random. When you do,
//! Strax fights another target creature that player controls."

use super::*;
use crate::card::TargetDef;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("StraxSontaranNurse.StraxSontaranNurseEffect", apply)];

/// Picks a player in range at random, informs players, and queues a reflexive triggered ability having Strax fight
/// another target creature that player controls. (In 2-player games `Pred::Controller` pins that exact seat.)
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|k| (you + k) % n).filter(|&p| !game.player(p).lost).collect();
    if players.is_empty() {
        return Some(());
    }
    let idx = if players.len() > 1 { game.rng.next_int_bound(players.len() as i32) as usize } else { 0 };
    let chosen = players[idx];
    log::inform(game, format!("{} has been chosen at random", log::player(chosen)));
    let who = if chosen == you { "you" } else { "opponent" };
    let filter = Filter::of(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Another,
        Pred::Controller { who: who.into() },
    ]);
    let name = if chosen == 0 { "A" } else { "B" };
    let delayed = Delayed {
        rule: format!("{{this}} fights target another creature controlled by {name}."),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::FightTargetSourceEffect],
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
    Some(())
}
