//! Arcane Bombardment: "Whenever you cast your first instant or sorcery spell each turn, exile an instant or
//! sorcery card at random from your graveyard. Then copy each card exiled with Arcane Bombardment. You may cast any
//! number of the copies without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArcaneBombardment.ArcaneBombardmentEffect", apply)];

/// Exile an instant or sorcery card at random from your graveyard (stopping if there is none, matching Java), mark
/// it as exiled with this source, copy every card still exiled with this source, then let you choose any number of
/// the copies in order to cast without paying their mana costs.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let gy_spells: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.has_type(*c, CardType::Instant) || game.has_type(*c, CardType::Sorcery))
        .collect();
    if gy_spells.is_empty() {
        return Some(());
    }
    let idx = if gy_spells.len() < 2 { 0 } else { game.rng.next_int_bound(gy_spells.len() as i32) as usize };
    let card_to_exile = gy_spells[idx];
    game.move_to(card_to_exile, Zone::Exile);
    if game.obj(card_to_exile).zone == Zone::Exile {
        game.obj_mut(card_to_exile).exiled_with = Some(cx.source);
    }

    let exiled: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|c| game.obj(*c).exiled_with == Some(cx.source))
        .collect();
    let mut copies = Vec::with_capacity(exiled.len());
    for card in exiled {
        let def = game.obj(card).def.clone();
        let copy = game.create_obj(def, you, Zone::Exile);
        Arc::make_mut(&mut game.exile).push(copy);
        game.obj_mut(copy).token = true;
        copies.push(copy);
    }

    if !copies.is_empty() {
        let chosen = choose_cards(game, d, you, &copies, &copies, 0, copies.len(), "cast")?;
        for copy in chosen {
            cast_free_face(game, d, you, copy);
            if d.stopped() {
                return None;
            }
        }
        // Uncast copies cease to exist in exile
        Arc::make_mut(&mut game.exile).retain(|id| !copies.contains(id));
    }
    Some(())
}
