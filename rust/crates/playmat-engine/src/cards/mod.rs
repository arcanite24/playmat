//! Per-card handlers (docs/rust/Engine.md, "Per-card handlers"): Rust written by hand for a class a card file
//! declares for itself (`EtaliPrimalStormEffect`), one file per card under `src/cards/`.
//!
//! A handler file is a child module of `rules`, so it can call the rules' own helpers (`deal_damage`,
//! `choose_cards`, `put_onto_battlefield`, `apply_each_effect`…) with `use super::*;`. It declares
//!
//! ```ignore
//! pub const HANDLERS: &[Handler] = &[Handler::effect("EtaliPrimalStorm.EtaliPrimalStormEffect", apply)];
//! ```
//!
//! naming the Java class it stands for as `OuterCardClass.InnerClass` (or the class alone for one in the framework).
//! `build.rs` lists every file here, so adding a card never touches a shared file, and `rust/tools/transpile.py`
//! reads the same names: a card whose class has a handler gets `{"class": "CardEffect", "handler": …}` (or a
//! condition's `{"c": "card", …}`, a value's `{"v": "card", …}`, a predicate's `{"p": "card", …}`) in cards.json. A name cards.json uses that no file
//! registers leaves the card out of the engine, as any JSON this build doesn't know does.

// a handler's `use super::*;` brings in the rules, their helpers and imports with this module's own items
#[allow(unused_imports)]
use super::*;
use crate::card::{EffectDef, Filter, TokenDef};
use crate::decide::Decider;
use crate::state::{Game, ObjId, Seat, StackItem, Target};
use std::collections::HashMap;
use std::sync::OnceLock;

/// What a one-shot effect handler gets: the resolving spell or ability, its targets that are still legal (one group
/// per target of the ability, in order), the source with its zone-change count as the ability was put on the stack,
/// the Java constructor's arguments as their source text (most classes have none), and what the transpiler made of
/// the Java the handler asked for (`Handler::tokens`, `effects`, `filters`), in the order it was asked.
#[allow(dead_code)]
pub(crate) struct EffectCx<'a> {
    pub item: &'a StackItem,
    pub legal: &'a [Vec<Target>],
    pub source: (ObjId, u32),
    pub args: &'a [String],
    pub tokens: &'a [TokenDef],
    pub effects: &'a [EffectDef],
    pub filters: &'a [Filter],
}

#[allow(dead_code)] // a kit for the handlers: not every handler uses every part
impl EffectCx<'_> {
    /// the ability's controller (Java's `source.getControllerId()`)
    pub fn controller(&self) -> Seat {
        self.item.controller
    }

    /// the source object (Java's `source.getSourceId()`)
    pub fn source_id(&self) -> ObjId {
        self.source.0
    }

    /// the objects of target group `i` that are still legal (Java's target pointer, for the first group)
    pub fn objs(&self, i: usize) -> Vec<ObjId> {
        self.legal
            .get(i)
            .map(|ts| ts.iter().filter_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None }).collect())
            .unwrap_or_default()
    }

    /// the first object of target group `i`, if it's still legal
    pub fn obj(&self, i: usize) -> Option<ObjId> {
        self.objs(i).first().copied()
    }

    /// the first player of target group `i`
    pub fn player(&self, i: usize) -> Option<Seat> {
        self.legal.get(i)?.iter().find_map(|t| if let Target::Player(p) = t { Some(*p) } else { None })
    }

    /// the first target of group `i`, player or object
    pub fn target(&self, i: usize) -> Option<Target> {
        self.legal.get(i)?.first().copied()
    }

    /// The source is still the permanent that put this ability on the stack
    pub fn source_on_battlefield(&self, game: &Game) -> bool {
        let o = game.obj(self.source.0);
        o.zone == crate::state::Zone::Battlefield && o.zcc == self.source.1
    }

    /// Java argument `i` as a number (`new XEffect(2)`)
    pub fn arg_int(&self, i: usize) -> Option<i32> {
        self.args.get(i)?.trim().parse().ok()
    }

    /// Java argument `i`, an int or a `DynamicValue` the transpiler made an `Amount` of (the "amount" argument
    /// kind), worked out now for the controller with the ability's X
    pub fn arg_amount(&self, game: &Game, i: usize) -> Option<i32> {
        let a: crate::card::Amount = serde_json::from_str(self.args.get(i)?).ok()?;
        Some(game.value(&a, self.controller(), self.source_id(), self.item.x))
    }

    /// Engine effects, as if they were the ability's own from here on: the same targets, source and controller.
    /// The way to reuse what cards.json can already say (`CreateTokenEffect`, `DestroyTargetEffect`…) inside a
    /// handler. Effects that need JSON-only data are built with `serde_json::from_value`.
    pub fn run(&self, game: &mut Game, d: &mut dyn Decider, effects: &[EffectDef]) {
        super::apply_each_effect(game, d, self.item, effects, self.legal, self.source);
    }

    /// `run` as if `seat` controlled the ability ("that player creates a token", "its controller draws")
    pub fn run_as(&self, game: &mut Game, d: &mut dyn Decider, effects: &[EffectDef], seat: Seat) {
        let item = StackItem { controller: seat, ..self.item.clone() };
        super::apply_each_effect(game, d, &item, effects, self.legal, self.source);
    }

    /// `token.putOntoBattlefield(amount, game, source, controller)`: `CreateTokenEffect` for the controller
    pub fn create_tokens(&self, game: &mut Game, d: &mut dyn Decider, token: &TokenDef, amount: i32) {
        let e = EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount: crate::card::Amount::Fixed(amount),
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
        self.run(game, d, &[e]);
    }

    /// `run` with other target groups (a `FixedTarget`: the effect acts on these instead of the ability's targets)
    pub fn run_on(&self, game: &mut Game, d: &mut dyn Decider, effects: &[EffectDef], targets: Vec<Target>) {
        super::apply_each_effect(game, d, self.item, effects, &[targets], self.source);
    }
}

/// A one-shot effect: `OneShotEffect.apply`. None when the decider stopped (return at once: `?` on the rules' asks).
pub(crate) type EffectFn = fn(&mut Game, &mut dyn Decider, &EffectCx) -> Option<()>;
/// A `Condition.apply`, for the source's controller `you`
pub(crate) type ConditionFn = fn(&Game, Seat, ObjId) -> bool;
/// A `DynamicValue.calculate`, for the source's controller `you`, with the ability's X
pub(crate) type ValueFn = fn(&Game, Seat, ObjId, i32) -> i32;
/// A triggered ability class's own check (`checkTrigger` beyond its event, or `checkInterveningIfClause`), on the
/// waiting trigger: its source, controller, and what the event set (`targets` for a target pointer, `entering`).
/// Checked as it goes on the stack and again as it resolves.
pub(crate) type TriggerFn = fn(&Game, &StackItem) -> bool;
/// The check of a trigger class whose base trigger says all of it (a "one or more" batch whose `checkEvent` the
/// base's filter and zones are: `getFilteredEvents(…)` isn't empty)
pub(crate) fn any_batch(_: &Game, _: &StackItem) -> bool {
    true
}

/// A filter's `Predicate.apply` (an `ObjectSourcePlayerPredicate`'s too): whether `id` passes, for "you" (the
/// filter's source's controller, or the player choosing targets) and the filter's source. While targets are chosen,
/// `game.chosen_before` has the ability's earlier targets (Java's `input.getSource().getTargets()`).
pub(crate) type PredicateFn = fn(&Game, Seat, Option<ObjId>, ObjId) -> bool;

#[allow(dead_code)]
pub(crate) enum Hook {
    Effect(EffectFn),
    Condition(ConditionFn),
    Value(ValueFn),
    Trigger(TriggerFn),
    /// the static kinds (`card_statics.rs`): a continuous effect in a layer, a replacement effect, a cost change, a
    /// restriction, a rule-modifying effect, an as-though effect
    Continuous(Continuous),
    Replacement(Replacement),
    Cost(CostMod),
    Restriction(Restriction),
    Requirement(RequirementHook),
    Rule(Rule),
    AsThough(AsThough),
    Predicate(PredicateFn),
    KeepsMana(KeepsManaFn),
    /// a mana ability's mana (`ManaEffect.getNetMana` and `produceMana`): `AbilityDef::CardManaAbility`
    Mana(ManaFns),
    /// a custom cost's `canPay` and `pay` (`CostImpl`): `CostDef::CardCost`
    PayCost(PayCostFns),
    /// what conditional mana can be spent on (a card's `ConditionalManaBuilder`: its `ConditionalMana`'s
    /// conditions): `ConditionalManaAbility::spend`
    Spend(SpendFn),
}

/// What a custom cost handler gets (`CostImpl.canPay` / `pay`)
#[allow(dead_code)]
pub(crate) struct PayCostCx<'a> {
    pub seat: Seat,
    pub source: ObjId,
    pub args: &'a [String],
    pub filters: &'a [Filter],
}

pub(crate) type CanPayCostFn = fn(&Game, &PayCostCx) -> bool;
pub(crate) type PayCostFn = fn(&mut Game, &mut dyn Decider, &PayCostCx) -> Option<bool>;

pub(crate) struct PayCostFns {
    pub can_pay: CanPayCostFn,
    pub pay: PayCostFn,
}

/// A cards.json reference to a custom cost handler (`CostDef::CardCost`), checked as the card loads
#[derive(Clone, Copy)]
pub struct PayCostHandler(&'static str, &'static PayCostFns);

impl PayCostHandler {
    pub fn java(&self) -> &'static str {
        self.0
    }

    pub(crate) fn fns(&self) -> &'static PayCostFns {
        self.1
    }
}

impl std::fmt::Debug for PayCostHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl PartialEq for PayCostHandler {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<'de> serde::Deserialize<'de> for PayCostHandler {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        match find(&name) {
            Some(Handler { java, hook: Hook::PayCost(f), .. }) => Ok(PayCostHandler(java, f)),
            Some(_) => Err(serde::de::Error::custom(format!("card handler {name} isn't a cost one"))),
            None => Err(serde::de::Error::custom(format!("no card handler {name}"))),
        }
    }
}

/// What a spend handler gets (`ConditionalMana.apply(game, source)`): who pays, the source that made the mana,
/// and what's paid for: a spell (`on` on the stack, or a card being checked as castable) or an ability of `on`
/// (`ability`; `index` its place among `on`'s abilities when it's an activated ability or a special action the
/// engine numbers: equip, turning face up, unlocking a door, plot, foretell)
#[allow(dead_code)]
pub(crate) struct SpendCx {
    pub seat: Seat,
    pub source: ObjId,
    pub on: ObjId,
    pub ability: bool,
    pub index: Option<usize>,
}

#[allow(dead_code)]
impl SpendCx {
    /// Java's `source instanceof SpellAbility`: a spell is being paid for
    pub fn spell(&self) -> bool {
        !self.ability
    }

    /// the ability paid for, when the engine numbers it
    pub fn ability_def<'g>(&self, game: &'g Game) -> Option<&'g crate::card::AbilityDef> {
        self.index.and_then(|i| game.obj(self.on).def.abilities.get(i))
    }
}

/// `ConditionalMana.apply`: whether the mana can be spent on what's paid for
pub(crate) type SpendFn = fn(&Game, &SpendCx) -> bool;

/// What a mana handler's functions get: who activates it, its source, the effect's constructor arguments as their
/// text and what the transpiler made of the filters it asked for, and (producing) what's still unpaid, for the
/// color choices that pick themselves while paying
#[allow(dead_code)]
pub(crate) struct ManaCx<'a> {
    pub seat: Seat,
    pub source: ObjId,
    pub args: &'a [String],
    pub filters: &'a [Filter],
    pub unpaid: &'a crate::card::ManaCost,
}

#[allow(dead_code)]
impl ManaCx<'_> {
    /// `filters[i].match(object, controller, source, game)`
    pub fn matches(&self, game: &Game, i: usize, id: ObjId) -> bool {
        self.filters.get(i).is_some_and(|f| game.filter_matches(f, self.seat, Some(self.source), id))
    }

    /// how many permanents of filter `i` are on the battlefield
    pub fn count(&self, game: &Game, i: usize) -> usize {
        game.battlefield.iter().filter(|o| self.matches(game, i, **o)).count()
    }
}

/// `getNetMana` while checking what's playable: the mana it could make, each color's amount an alternative (one
/// of `[n; 5]`: n of any one color); nothing, it isn't a source now
pub(crate) type NetManaFn = fn(&Game, &ManaCx) -> crate::card::Mana;
/// `produceMana`, asking its choices; None when the decider stopped
pub(crate) type ProduceManaFn = fn(&mut Game, &mut dyn Decider, &ManaCx) -> Option<crate::card::Mana>;

pub(crate) struct ManaFns {
    pub net: NetManaFn,
    pub produce: ProduceManaFn,
}

/// A cards.json reference to a mana handler (`AbilityDef::CardManaAbility`), checked as the card loads
#[derive(Clone, Copy)]
pub struct ManaHandler(&'static str, &'static ManaFns);

impl ManaHandler {
    pub fn java(&self) -> &'static str {
        self.0
    }

    pub(crate) fn fns(&self) -> &'static ManaFns {
        self.1
    }
}

impl std::fmt::Debug for ManaHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl PartialEq for ManaHandler {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<'de> serde::Deserialize<'de> for ManaHandler {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        match find(&name) {
            Some(Handler { java, hook: Hook::Mana(f), .. }) => Ok(ManaHandler(java, f)),
            Some(_) => Err(serde::de::Error::custom(format!("card handler {name} isn't a mana one"))),
            None => Err(serde::de::Error::custom(format!("no card handler {name}"))),
        }
    }
}

/// One Java class written in Rust
#[allow(dead_code)] // `tokens`, `effects` and `filters` are the transpiler's
pub(crate) struct Handler {
    /// `OuterCardClass.InnerClass` for a class a card file declares, else the class's name
    pub java: &'static str,
    pub hook: Hook,
    /// Java the transpiler translates for the handler, read from this declaration in the handler's file (so keep
    /// each a plain string literal): token classes (`"FrogLizardToken"`), effect expressions
    /// (`"new DiscardTargetEffect(1)"`) and filter expressions (`"StaticFilters.FILTER_PERMANENT_CREATURE"`, or a
    /// filter the card file declares). They reach the handler as `EffectCx::tokens`, `effects` and `filters`.
    pub tokens: &'static [&'static str],
    pub effects: &'static [&'static str],
    pub filters: &'static [&'static str],
    /// a trigger handler's framework trigger, as Java (`"new EntersBattlefieldAllTriggeredAbility(…)"`): the
    /// transpiler translates it and adds the handler as its `check`
    pub base: &'static str,
    /// how the transpiler passes each constructor argument (`card_handlers.py`): "text" as written,
    /// "library_target" (a `TargetCardInLibrary`: "min max" in `cx.args`, its filter after the declared `filters`),
    /// "filter" (translated, after the declared `filters`), "ability" (translated, after the declared `abilities`)
    /// or "counter_type" (`CounterType.M1M1` as the engine's counter name, "-1/-1"); the rest in `card_handlers.py`
    pub args: &'static [&'static str],
    /// abilities in Java for a static handler (`"FirstStrikeAbility.getInstance()"`): `StaticCx::abilities`
    pub abilities: &'static [&'static str],
    /// a static handler whose ability works in every zone (`new SimpleStaticAbility(Zone.ALL, …)`: "this spell costs
    /// {2} less", "you can't cast this spell unless …"), so its card's own spell sees it from the hand too
    pub any_zone: bool,
    /// a resolving static's `init` (`Handler::on_start`): what it points at from then on
    pub start: Option<StartFn>,
    /// a resolving static whose class lasts `Duration.UntilYourNextTurn` (its constructor's, not an argument)
    pub until_your_next_turn: bool,
    /// a resolving static whose class lasts until its own check ends it (`Duration.WhileControlled`), kept past the
    /// turn's cleanup (`Handler::lasting`)
    pub lasting: bool,
    /// a trigger class's `getRule` adding what it triggered with, on the stack (`Handler::stack_info`)
    pub stack_info: Option<StackInfoFn>,
}

/// What a trigger's rule text gains on the stack (The Skullspore Nexus's "<br><br><i>Total power: 6</i>")
pub(crate) type StackInfoFn = fn(&Game, &StackItem) -> String;

#[allow(dead_code)]
impl Handler {
    const fn new(java: &'static str, hook: Hook) -> Handler {
        Handler {
            java,
            hook,
            tokens: &[],
            effects: &[],
            filters: &[],
            base: "",
            args: &[],
            abilities: &[],
            any_zone: false,
            start: None,
            until_your_next_turn: false,
            lasting: false,
            stack_info: None,
        }
    }

    pub const fn effect(java: &'static str, f: EffectFn) -> Handler {
        Handler::new(java, Hook::Effect(f))
    }

    pub const fn condition(java: &'static str, f: ConditionFn) -> Handler {
        Handler::new(java, Hook::Condition(f))
    }

    pub const fn value(java: &'static str, f: ValueFn) -> Handler {
        Handler::new(java, Hook::Value(f))
    }

    pub const fn predicate(java: &'static str, f: PredicateFn) -> Handler {
        Handler::new(java, Hook::Predicate(f))
    }

    /// a card's own `Target` class (a `TargetPermanent` or `TargetCardInYourGraveyard` with its own `canTarget`):
    /// `base` is the framework target it extends, in Java (`"new TargetPermanent(2, 2, …, false)"`), and `f` its
    /// `canTarget` beyond the base's filter, a predicate the transpiler adds to that filter. While its targets are
    /// chosen, `game.chosen_before` has the ability's earlier targets and then this target's own chosen so far
    /// (Java's `this.getTargets()`); checked on its own (as it resolves), it has none.
    pub const fn target(java: &'static str, base: &'static str, f: PredicateFn) -> Handler {
        let mut h = Handler::new(java, Hook::Predicate(f));
        h.base = base;
        h
    }

    /// a triggered ability class: `base` is the framework trigger it extends, in Java (`Handler::base`)
    pub const fn trigger(java: &'static str, base: &'static str, f: TriggerFn) -> Handler {
        let mut h = Handler::new(java, Hook::Trigger(f));
        h.base = base;
        h
    }

    pub const fn tokens(mut self, tokens: &'static [&'static str]) -> Handler {
        self.tokens = tokens;
        self
    }

    pub const fn effects(mut self, effects: &'static [&'static str]) -> Handler {
        self.effects = effects;
        self
    }

    pub const fn filters(mut self, filters: &'static [&'static str]) -> Handler {
        self.filters = filters;
        self
    }

    pub const fn args(mut self, args: &'static [&'static str]) -> Handler {
        self.args = args;
        self
    }

    pub const fn abilities(mut self, abilities: &'static [&'static str]) -> Handler {
        self.abilities = abilities;
        self
    }

    /// its static ability works in every zone (`Handler::any_zone`)
    pub const fn in_any_zone(mut self) -> Handler {
        self.any_zone = true;
        self
    }

    /// what a resolving static chooses as it starts (`ContinuousEffect.init`: "a source of your choice"), kept as
    /// its targets
    pub const fn on_start(mut self, f: StartFn) -> Handler {
        self.start = Some(f);
        self
    }

    /// a resolving static whose class's own duration is `Duration.UntilYourNextTurn` (Elspeth Conquers Death's
    /// chapter II): it lasts until its controller's next turn, as one with that `Duration` argument does
    pub const fn until_your_next_turn(mut self) -> Handler {
        self.until_your_next_turn = true;
        self
    }

    /// a resolving static whose class's duration ends by its handler's own check (`Duration.WhileControlled`:
    /// Extraction Specialist's "for as long as you control {this}"): it outlasts the turn
    pub const fn lasting(mut self) -> Handler {
        self.lasting = true;
        self
    }

    /// a trigger class whose `getRule` shows what it triggered with, after its rule text on the stack
    pub const fn stack_info(mut self, f: StackInfoFn) -> Handler {
        self.stack_info = Some(f);
        self
    }

    /// `YouDontLoseManaEffect`: the kinds of a player's mana the pool keeps as steps and phases end
    pub const fn keeps_mana(java: &'static str, f: KeepsManaFn) -> Handler {
        Handler::new(java, Hook::KeepsMana(f))
    }

    /// a `ManaEffect` (or a card's own mana ability class): its `getNetMana` and its `produceMana`
    pub const fn mana(java: &'static str, net: NetManaFn, produce: ProduceManaFn) -> Handler {
        Handler::new(java, Hook::Mana(ManaFns { net, produce }))
    }

    /// a `ConditionalManaBuilder` (its conditional mana's conditions): what the mana can be spent on
    pub const fn spend(java: &'static str, f: SpendFn) -> Handler {
        Handler::new(java, Hook::Spend(f))
    }

    /// a `ContinuousEffect` in a layer: the objects it `affects`, and what it does to them there
    pub const fn continuous(java: &'static str, affects: AffectsFn, layer: Layer) -> Handler {
        Handler::new(java, Hook::Continuous(Continuous { affects, layer, also: &[] }))
    }

    /// a continuous handler's other layers, for the objects it `affects` (a class whose `hasLayer` is more than one)
    pub const fn and_layers(mut self, layers: &'static [Layer]) -> Handler {
        if let Hook::Continuous(c) = &mut self.hook {
            c.also = layers;
        }
        self
    }

    /// a `ReplacementEffect`: the events it checks (`checksEventType`), its `applies` and its `replaceEvent`
    pub const fn replacement(
        java: &'static str,
        events: &'static [EventType],
        applies: ReplacesFn,
        replace: ReplaceFn,
    ) -> Handler {
        Handler::new(java, Hook::Replacement(Replacement { events, applies, replace, replace_d: None }))
    }

    /// a `ReplacementEffect` whose `replaceEvent` can prompt a `Decider` (skipped at non-Decider sites)
    pub const fn replacement_d(
        java: &'static str,
        events: &'static [EventType],
        applies: ReplacesFn,
        replace_d: ReplaceDFn,
    ) -> Handler {
        fn noop(_: &mut Game, _: &StaticCx, _: &mut Event) -> bool {
            false
        }
        Handler::new(
            java,
            Hook::Replacement(Replacement { events, applies, replace: noop, replace_d: Some(replace_d) }),
        )
    }

    /// a `RequirementEffect`: the permanents it `applies` to, and what they must do
    pub const fn requirement(java: &'static str, applies: AffectsFn, require: &'static [Require]) -> Handler {
        Handler::new(java, Hook::Requirement(RequirementHook { applies, require }))
    }

    /// a `CostImpl`: its `canPay` and `pay`
    pub const fn pay_cost(java: &'static str, can_pay: CanPayCostFn, pay: PayCostFn) -> Handler {
        Handler::new(java, Hook::PayCost(PayCostFns { can_pay, pay }))
    }

    /// a `CostModificationEffect` of a `CostModificationType`: its `applies` to a spell or ability, and its `apply`,
    /// which changes the mana cost
    pub const fn cost(java: &'static str, kind: CostKind, applies: CostAppliesFn, apply: CostApplyFn) -> Handler {
        Handler::new(java, Hook::Cost(CostMod { kind, applies, apply }))
    }

    /// a `RestrictionEffect`: the permanents it `applies` to, and what they can't do
    pub const fn restriction(java: &'static str, applies: AffectsFn, restrict: &'static [Restrict]) -> Handler {
        Handler::new(java, Hook::Restriction(Restriction { applies, restrict }))
    }

    /// a `ContinuousRuleModifyingEffect`: what it stops
    pub const fn rule(java: &'static str, rule: Rule) -> Handler {
        Handler::new(java, Hook::Rule(rule))
    }

    /// an `AsThoughEffect`
    pub const fn as_though(java: &'static str, as_though: AsThough) -> Handler {
        Handler::new(java, Hook::AsThough(as_though))
    }
}

// (outside `src/cards/`, where every file is a card's)
#[path = "../card_statics.rs"]
mod statics;
pub(crate) use statics::*;

include!(concat!(env!("OUT_DIR"), "/card_handlers.rs"));

/// The handler registered for a Java class (`OuterCardClass.InnerClass`)
pub(crate) fn find(java: &str) -> Option<&'static Handler> {
    static BY_NAME: OnceLock<HashMap<&'static str, &'static Handler>> = OnceLock::new();
    BY_NAME
        .get_or_init(|| {
            let mut m = HashMap::new();
            for h in ALL.iter().flat_map(|hs| hs.iter()) {
                assert!(m.insert(h.java, h).is_none(), "two card handlers for {}", h.java);
            }
            m
        })
        .get(java)
        .copied()
}

/// A cards.json reference to a handler, checked as the card loads: an unknown name, or a handler of another kind,
/// makes the card's JSON fail (and the card is left out of the engine)
macro_rules! handler_ref {
    ($name:ident, $hook:ident, $f:ty, $what:literal) => {
        #[derive(Clone, Copy)]
        pub struct $name(&'static str, $f);

        impl $name {
            pub fn java(&self) -> &'static str {
                self.0
            }

            pub(crate) fn f(&self) -> $f {
                self.1
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let name = String::deserialize(d)?;
                match find(&name) {
                    Some(Handler { java, hook: Hook::$hook(f), .. }) => Ok($name(java, *f)),
                    Some(_) => Err(serde::de::Error::custom(format!("card handler {name} isn't {}", $what))),
                    None => Err(serde::de::Error::custom(format!("no card handler {name}"))),
                }
            }
        }
    };
}

handler_ref!(EffectHandler, Effect, EffectFn, "an effect");
handler_ref!(ConditionHandler, Condition, ConditionFn, "a condition");
handler_ref!(ValueHandler, Value, ValueFn, "a value");
handler_ref!(TriggerHandler, Trigger, TriggerFn, "a trigger");
handler_ref!(PredicateHandler, Predicate, PredicateFn, "a predicate");
handler_ref!(SpendHandler, Spend, SpendFn, "a mana condition");

#[cfg(test)]
mod tests {
    /// `PLAYMAT_CHECK_CARDS=<cards json>`: every card in it loads (a handler's card, transpiled on its own with
    /// `transpile.py --pool <names> --out <json>`)
    #[test]
    fn check_cards_load() {
        let Ok(path) = std::env::var("PLAYMAT_CHECK_CARDS") else { return };
        let text = std::fs::read_to_string(&path).unwrap();
        let (db, errors) = crate::card::CardDb::load_json(&text).unwrap();
        assert!(errors.is_empty(), "cards that don't load: {errors:#?}");
        eprintln!("{} cards load", db.len());
    }

    /// every handler's Java name is unique and well formed, `_` allowed for enum constants such as `GAINED_AND_LOST`
    /// (`find` asserts uniqueness as it builds its map)
    #[test]
    fn handler_names_are_unique() {
        for h in super::ALL.iter().flat_map(|hs| hs.iter()) {
            assert!(h.java.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_'), "{}", h.java);
            // (by name: a `const` slice may be copied at each use, so its address says nothing)
            assert_eq!(super::find(h.java).map(|f| f.java), Some(h.java));
        }
    }
}
