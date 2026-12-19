//! Spelltwine: "Exile target instant or sorcery card from your graveyard and target instant or sorcery card from an
//! opponent's graveyard. Copy those cards. Cast the copies if able without paying their mana costs. Exile
//! Spelltwine."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Spelltwine.SpelltwineEffect", apply)];

/// Exiles the two targeted instant or sorcery cards, copies them in exile, and casts both copies without paying
/// their mana costs in the controller's chosen order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let card_one = cx.obj(0).filter(|&c| game.obj(c).zone == Zone::Graveyard);
    let card_two = cx.obj(1).filter(|&c| game.obj(c).zone == Zone::Graveyard);
    if let Some(c) = card_one {
        game.move_to(c, Zone::Exile);
    }
    if let Some(c) = card_two {
        game.move_to(c, Zone::Exile);
    }
    let mut cast_one_after = true;
    if let Some(c1) = card_one {
        let name1 = game.obj(c1).name().to_string();
        let msg = format!("Cast the copy of {name1} first?");
        if choose_use(game, d, you, &msg)? {
            let def = game.obj(c1).lki_def.clone().unwrap_or_else(|| game.obj(c1).def.clone());
            let copy = game.create_obj(def, you, Zone::Exile);
            game.obj_mut(copy).token = true;
            Arc::make_mut(&mut game.exile).push(copy);
            cast_allowed_with(game, d, you, copy, true);
            if d.stopped() {
                return None;
            }
            cast_one_after = false;
        }
    }
    if let Some(c2) = card_two {
        let def = game.obj(c2).lki_def.clone().unwrap_or_else(|| game.obj(c2).def.clone());
        let copy = game.create_obj(def, you, Zone::Exile);
        game.obj_mut(copy).token = true;
        Arc::make_mut(&mut game.exile).push(copy);
        cast_allowed_with(game, d, you, copy, true);
        if d.stopped() {
            return None;
        }
    }
    if let Some(c1) = card_one {
        if cast_one_after {
            let def = game.obj(c1).lki_def.clone().unwrap_or_else(|| game.obj(c1).def.clone());
            let copy = game.create_obj(def, you, Zone::Exile);
            game.obj_mut(copy).token = true;
            Arc::make_mut(&mut game.exile).push(copy);
            cast_allowed_with(game, d, you, copy, true);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
