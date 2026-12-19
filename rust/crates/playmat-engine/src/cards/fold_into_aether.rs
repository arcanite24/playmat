//! Fold into Aether: "Counter target spell. If that spell is countered this way, its controller may put a creature
//! card from their hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FoldIntoAether.FoldIntoAetherEffect", apply)];

/// Counters the target spell; if it is countered, offers its controller the option to put a creature card from their
/// hand onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack || cant_be_countered(game, spell) {
        return Some(());
    }
    let spell_ctrl = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell)
        .map(|i| i.controller)
        .unwrap_or_else(|| game.obj(spell).controller);
    note_countered(game, spell, cx.source_id(), cx.controller());
    Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
    game.move_to(spell, Zone::Graveyard);
    let creatures: Vec<ObjId> = game
        .player(spell_ctrl)
        .hand
        .iter()
        .copied()
        .filter(|c| game.obj(*c).def.is(CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, spell_ctrl, "Put a creature card from your hand in play?")? {
        return Some(());
    }
    let chosen = choose_cards(game, d, spell_ctrl, &creatures, &creatures, 1, 1, "put onto the battlefield")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            put_onto_battlefield(game, d, card, spell_ctrl);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
