//! Dimension X Pizzasaur: "When this creature enters, put two +1/+1 counters on target creature. When you do, destroy
//! up to one target creature with mana value less than or equal to the number of counters among permanents you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DimensionXPizzasaur.DimensionXPizzasaurEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    if add_counters_by(game, target, "+1/+1", 2, Some(controller)) <= 0 {
        return Some(());
    }
    let counters: i32 = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| {
            let o = game.obj(*p);
            o.controller == controller && !o.phased_out
        })
        .flat_map(|p| game.obj(p).counters.iter().map(|(_, n)| (*n).max(0)))
        .sum();
    let filter = Filter::of(vec![Pred::Type { t: CardType::Creature }, Pred::Mv { cmp: Cmp::OrLess, n: counters }]);
    let delayed = Delayed {
        rule: format!("destroy up to one target creature with mana value {counters} or less."),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DestroyTargetEffect],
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
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), controller) });
    Some(())
}
