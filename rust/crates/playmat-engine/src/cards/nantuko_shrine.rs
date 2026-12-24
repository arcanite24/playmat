//! Nantuko Shrine: "Whenever a player casts a spell, that player creates X 1/1 green Squirrel creature tokens, where
//! X is the number of cards in all graveyards with the same name as that spell."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("NantukoShrine.NantukoShrineEffect", apply).tokens(&["SquirrelToken"])];

/// Counts cards in all living players' graveyards sharing the cast spell's name, and has that spell's controller
/// create that many 1/1 green Squirrel tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let spell = cx
        .item
        .cast_spell
        .or_else(|| cx.item.targets.iter().flatten().find_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None }));
    let Some(spell) = spell else { return Some(()) };
    let spell_item = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none());
    let (caster, name) = if let Some(si) = spell_item {
        (si.controller, game.obj(spell).name().to_string())
    } else {
        let o = game.obj(spell);
        let n = o.lki_def.as_ref().unwrap_or(&o.def).name.clone();
        (o.controller, n)
    };
    if name.is_empty() {
        return Some(());
    }
    let mut count = 0i32;
    let seats = game.seats();
    for offset in 0..seats {
        let p = (caster + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        count += game.player(p).graveyard.iter().filter(|&&c| game.obj(c).def.name == name).count() as i32;
    }
    if count > 0 {
        if let Some(tok) = cx.tokens.first() {
            let e = EffectDef::CreateTokenEffect {
                token: tok.clone(),
                amount: Amount::Fixed(count),
                tapped_and_attacking: false,
                tapped: false,
                attacking: false,
                sacrifice_at_end_of_combat: false,
                sacrifice_at_next_end_step: false,
                haste_until_end_of_turn: false,
                also: None,
                additional_tokens: Vec::new(),
                attach_source: None,
            };
            cx.run_as(game, d, &[e], caster);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
