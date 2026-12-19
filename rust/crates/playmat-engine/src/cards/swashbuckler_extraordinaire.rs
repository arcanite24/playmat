//! Swashbuckler Extraordinaire: "Whenever you attack, you may sacrifice one or more Treasures. When you do, up to that
//! many target creatures gain double strike until end of turn."

use super::*;
use crate::card::{Duration, Pred, TargetDef};
use crate::state::Delayed;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SwashbucklerExtraordinaire.SwashbucklerExtraordinaireEffect", apply)];

/// Lets the controller sacrifice any number of Treasures they control; if at least one is sacrificed, fires a
/// reflexive trigger giving up to that many target creatures double strike until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let treasures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_subtype(id, "Treasure"))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &treasures, &treasures, 0, usize::MAX, &rule)?;
    let chosen: Vec<ObjId> =
        chosen.into_iter().filter(|&id| game.obj(id).zone == Zone::Battlefield).collect();
    if chosen.is_empty() {
        return Some(());
    }
    let count = chosen.len();
    for perm in chosen {
        if game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    let delayed = Delayed {
        rule: "Up to that many target creatures gain double strike until end of turn.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::GainAbilityTargetEffect {
            ability: Box::new(AbilityDef::DoubleStrikeAbility),
            duration: Duration::EndOfTurn,
        }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetPermanent {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
            min: 0,
            max: count,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
