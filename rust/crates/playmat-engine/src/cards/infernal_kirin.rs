//! Infernal Kirin: "Whenever you cast a Spirit or Arcane spell, target player reveals their hand and discards all
//! cards with that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InfernalKirin.InfernalKirinEffect", apply)];

/// Reveals target player's hand and makes them discard every card with the triggering spell's mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let spell = cx.item.targets.iter().flatten().find_map(|t| match t {
        Target::Obj(o) => Some(*o),
        _ => None,
    })?;
    let cmc = if let Some(si) = game
        .stack
        .iter()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    {
        let def = game.item_def(si);
        def.cost.mana_value() + (si.x.max(0) as u32) * def.cost.x
    } else {
        let ob = game.obj(spell);
        let def = ob.lki_def.as_ref().unwrap_or(&ob.def);
        def.cost.mana_value() + (ob.cast_x.max(0) as u32) * def.cost.x
    };
    let target_player = cx.legal.iter().flatten().find_map(|t| match t {
        Target::Player(p) => Some(*p),
        _ => None,
    })?;
    let hand = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let cards: Vec<(ObjId, Zone)> = hand.iter().map(|&c| (c, Zone::Hand)).collect();
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards,
    });
    let to_discard: Vec<ObjId> =
        hand.into_iter().filter(|&c| game.obj(c).def.mana_value() == cmc).collect();
    for &c in &to_discard {
        discard_card(game, target_player, c);
    }
    if !to_discard.is_empty() {
        game.discarded_cards();
    }
    Some(())
}
