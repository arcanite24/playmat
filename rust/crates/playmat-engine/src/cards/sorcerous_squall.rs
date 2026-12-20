//! Sorcerous Squall: "Target opponent mills nine cards, then you may cast an instant or sorcery spell from that
//! player's graveyard without paying its mana cost. If that spell would be put into a graveyard, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SorcerousSquall.SorcerousSquallEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let gy = game.player(opp).graveyard.clone();
    type CastableParts = Vec<(usize, Arc<CardDef>)>;
    let mut castable: Vec<(ObjId, CastableParts)> = Vec::new();
    for c in gy {
        let full = game.obj(c).def.clone();
        let parts: Vec<(usize, Arc<CardDef>)> = castable_parts(&full)
            .into_iter()
            .filter(|(_, p)| p.is(CardType::Instant) || p.is(CardType::Sorcery))
            .collect();
        if !parts.is_empty() {
            castable.push((c, parts));
        }
    }
    let card = match castable.len() {
        0 => return Some(()),
        1 => castable[0].0,
        _ => {
            let ids: Vec<ObjId> = castable.iter().map(|(c, _)| *c).collect();
            let chosen = choose_cards(game, d, you, &ids, &ids, 0, 1, "card to cast")?;
            match chosen.first() {
                Some(&c) => c,
                None => return Some(()),
            }
        }
    };
    let parts = castable.into_iter().find(|(c, _)| *c == card).map(|(_, p)| p).unwrap_or_default();
    let names: Vec<String> = parts.iter().map(|(_, p)| p.name.clone()).collect();
    let msg = format!("Cast spell without paying its mana cost ({})?", names.join(" or "));
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let full = game.obj(card).def.clone();
    let options = free_cast_choices(&full, &parts);
    let pick = if options.len() == 1 {
        options[0]
    } else {
        match ask(game, d, you, &Query::ChooseAbility { source: card, abilities: options.clone() }) {
            Answer::Ability(o, k) if o == card && options.contains(&k) => k,
            Answer::Stop => return None,
            _ => return Some(()),
        }
    };
    let before = game.clone();
    let o = game.obj_mut(card);
    if !full.room.is_empty() {
        o.adventurer = Some(full.clone());
        o.def = full.room[pick].clone();
        o.room_cast = Some(pick);
    } else if let Some(back) = full.back.clone().filter(|_| pick == 1) {
        o.front = Some(full.clone());
        o.def = back;
    } else if let Some(adventure) = full.adventure.clone().filter(|_| pick == 0) {
        o.adventurer = Some(full.clone());
        o.def = adventure;
    }
    if cast_free(game, d, you, card) {
        game.exile_if_graveyard.push(card);
    } else {
        *game = before;
    }
    if d.stopped() { None } else { Some(()) }
}
