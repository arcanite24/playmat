//! Gimli, Mournful Avenger: indestructible while two or more creatures died under your control this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("GimliMournfulAvenger.GimliMournfulAvengerCondition", two_creatures_died),
    Handler::effect("GimliMournfulAvenger.GimliMournfulAvengerEffect", fight_on_third_resolution),
];

fn two_creatures_died(game: &Game, you: Seat, _: ObjId) -> bool {
    game.watch.died.iter().filter(|&&controller| controller == you).count() >= 2
}

fn fight_on_third_resolution(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((index, _)) = cx.item.ability else { return Some(()) };
    let source = cx.source_id();
    let resolutions = game
        .abilities_resolved
        .iter()
        .filter(|entry| entry.0 == source && entry.1 == index && entry.2 == cx.source.1 && entry.3 == game.turn)
        .count();
    if resolutions != 3 {
        return Some(());
    }
    let filter = Filter::of(vec![Pred::Type { t: CardType::Creature }, Pred::Controller { who: "opponent".into() }]);
    let delayed = crate::state::Delayed {
        rule: "When this ability resolves for the third time this turn, Gimli fights up to one target creature you don't control.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::FightTargetSourceEffect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetPermanent {
            filter,
            min: 0,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(source, cx.controller()) });
    Some(())
}
