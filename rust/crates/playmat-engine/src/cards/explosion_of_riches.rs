//! Explosion of Riches: "Draw a card, then each other player may draw a card. Whenever a card is drawn this way,
//! Explosion of Riches deals 5 damage to target opponent chosen at random from among your opponents."

use super::*;

const DAMAGE_HANDLER: &str = "ExplosionOfRiches.ExplosionOfRichesDamageEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ExplosionOfRiches.ExplosionOfRichesEffect", apply),
    Handler::effect(DAMAGE_HANDLER, deal_five),
];

/// Controller draws a card and each other player may draw one; each card drawn queues a reflexive 5-damage trigger.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let seats = game.seats();
    let mut cards_drawn = 0u32;
    for k in 0..seats {
        let seat = (you + k) % seats;
        if game.player(seat).lost {
            continue;
        }
        if seat != you && !choose_use(game, d, seat, "Draw a card?")? {
            continue;
        }
        let before = game.player(seat).drawn;
        draw(game, seat, 1);
        cards_drawn += game.player(seat).drawn.saturating_sub(before);
    }
    for _ in 0..cards_drawn {
        let opps: Vec<Seat> = (0..seats)
            .filter(|&s| {
                s != you
                    && !game.player(s).lost
                    && (!game.player_has(s, &AbilityDef::HexproofAbility)
                        || ignore_hexproof(game, you, Target::Player(s)))
                    && !game.player_has(s, &AbilityDef::ShroudAbility)
                    && !game.player_protected_from(s, src)
            })
            .collect();
        if opps.is_empty() {
            continue;
        }
        let idx = if opps.len() > 1 { game.rng.next_int_bound(opps.len() as i32) as usize } else { 0 };
        let opp = opps[idx];
        let effect: EffectDef = serde_json::from_value(serde_json::json!({
            "class": "CardEffect",
            "handler": DAMAGE_HANDLER,
            "args": [opp.to_string()],
        }))
        .ok()?;
        let delayed = Delayed {
            rule: "{this} deals damage to target opponent chosen at random.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![effect],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}

/// Deals 5 damage to the randomly chosen opponent stored in `args[0]`.
fn deal_five(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(raw) = cx.args.first() else { return Some(()) };
    let Ok(opp) = raw.parse::<Seat>() else { return Some(()) };
    if game.player(opp).lost {
        return Some(());
    }
    deal_damage(game, cx.source_id(), Target::Player(opp), 5, false);
    Some(())
}
