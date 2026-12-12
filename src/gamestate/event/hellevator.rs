#[cfg(feature = "serde")]
extern crate serde;

use chrono::{DateTime, Local};
use num_derive::FromPrimitive;

use crate::{
    gamestate::{ServerTime, unlockables::HabitatType},
    response::Vals,
};

/// Information about the Hellevator event on the server. If it is active, you
/// can get more detailed info via `active()`
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HellevatorEvent {
    /// The time the hellevator event was enabled at
    pub start: Option<DateTime<Local>>,
    /// The time the hellevator event will be disabled at
    pub end: Option<DateTime<Local>>,
    /// The time at which you will no longer be able to collect things for the
    /// hellevator
    pub collect_time_end: Option<DateTime<Local>>,
    /// Contains the hellevator. This can be some(x), even if the event is not
    /// going, so you should use the `active()` functions to get this
    pub(crate) active: Option<Hellevator>,
}

#[derive(Debug)]
/// The status of the Hellevator event.
pub enum HellevatorStatus<'a> {
    /// The event is ongoing, but you have to send a `HellevatorEnter` command
    /// to start using it
    NotEntered,
    /// The event is currently not available
    NotAvailable,
    /// The event has ended, but you can still claim the final reward
    RewardClaimable,
    /// A reference to the
    Active(&'a Hellevator),
}

impl HellevatorEvent {
    pub(crate) fn update_time(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        self.start = data.server_time_opt(0, server_time);
        self.end = data.server_time_opt(1, server_time);
        data.ignore(2, "unknown event time value");
        self.collect_time_end = data.server_time_opt(3, server_time);
        data.ignore(4..data.len(), "extra event time values");
    }

    /// Checks if the event has started and not yet ended compared to the
    /// current time
    #[must_use]
    pub fn is_event_ongoing(&self) -> bool {
        let now = Local::now();
        matches!((self.start, self.end), (Some(start), Some(end)) if end > now && start < now)
    }

    /// If the Hellevator event is active, this returns a reference to the
    /// Information about it. Note that you still need to check the level >= 10
    /// requirement yourself
    #[must_use]
    pub fn status(&self) -> HellevatorStatus<'_> {
        match self.active.as_ref() {
            None => HellevatorStatus::NotAvailable,
            Some(h) if !self.is_event_ongoing() => {
                if let Some(cend) = self.collect_time_end
                    && !h.has_final_reward
                    && Local::now() < cend
                {
                    return HellevatorStatus::RewardClaimable;
                }
                HellevatorStatus::NotAvailable
            }
            Some(h) if h.current_floor == 0 => HellevatorStatus::NotEntered,
            Some(h) => HellevatorStatus::Active(h),
        }
    }
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about the player's current Hellevator run and guild raid state.
pub struct Hellevator {
    /// The number of key cards currently available. One card generates every
    /// 30 minutes up to a cap of 15.
    pub key_cards: u32,
    /// The current floor the player is on.
    pub current_floor: u32,
    /// The total points (Hell Tokens) earned in the current Hellevator run.
    pub points: u32,
    /// Whether the final reward chest has been claimed via
    /// [`Command::HellevatorClaimFinal`](crate::command::Command::HellevatorClaimFinal).
    pub has_final_reward: bool,

    /// Guild points (Hell Tokens) earned today.
    pub guild_points_today: u32,
    /// The current rank of the player's guild. See
    /// [`Command::HellevatorViewGuildRanking`](crate::command::Command::HellevatorViewGuildRanking)
    /// to refresh or view it.
    pub guild_rank: u32,
    /// The current solo/player rank in the Hellevator event.
    pub player_rank: u32,
    /// Information about each plain (group of 50 floors) in the guild raid.
    /// Attack a plain with
    /// [`Command::HellevatorJoinHellAttack`](crate::command::Command::HellevatorJoinHellAttack).
    pub guild_raid_floors: Vec<HellevatorRaidFloor>,

    /// The time at which signups for the guild raid begin.
    pub guild_raid_signup_start: DateTime<Local>,
    /// The time at which the guild raid battle begins.
    pub guild_raid_start: DateTime<Local>,
    /// Rewards obtained from defeating monsters in the Hellevator.
    pub monster_rewards: Vec<HellevatorMonsterReward>,

    /// The highest floor the player has reached.
    pub own_best_floor: u32,
    /// The three treats currently available in the Hellevator shop. Purchase
    /// with
    /// [`Command::HellevatorBuy`](crate::command::Command::HellevatorBuy) or
    /// reroll
    /// with [`Command::HellevatorRefreshShop`](crate::command::Command::HellevatorRefreshShop).
    pub shop_items: [HellevatorShopTreat; 3],

    /// The treat currently active and granting a buff, if any.
    pub current_treat: Option<HellevatorShopTreat>,

    /// The time when the next free key card will be generated (every 30
    /// minutes up to the 15-card cap).
    pub next_card_generated: Option<DateTime<Local>>,
    /// The time of the next daily reset for the Hellevator (resets current
    /// floor downwards by 20 at midnight server time).
    pub next_reset: Option<DateTime<Local>>,
    /// The date when the player started contributing to the guild in this
    /// event.
    pub start_contrib_date: Option<DateTime<Local>>,

    /// Daily rewards earned yesterday. Claim with
    /// [`Command::HellevatorClaimDailyYesterday`](crate::command::Command::HellevatorClaimDailyYesterday).
    pub rewards_yesterday: Option<HellevatorDailyReward>,
    /// Daily rewards available today. Claim with
    /// [`Command::HellevatorClaimDaily`](crate::command::Command::HellevatorClaimDaily).
    pub rewards_today: Option<HellevatorDailyReward>,
    /// Daily rewards projected for the next day.
    pub rewards_next: Option<HellevatorDailyReward>,

    /// The active daily treat bonus buff (e.g. extra weapon damage added from
    /// day 2 onwards), if any.
    pub daily_treat_bonus: Option<HellevatorTreatBonus>,

    /// The monster currently encountered on this floor, if any. Fight with
    /// [`Command::HellevatorFight`](crate::command::Command::HellevatorFight).
    pub current_monster: Option<HellevatorMonster>,

    /// Hellevator points (Hell Tokens) earned today.
    pub earned_today: u32,
    /// Hellevator points (Hell Tokens) earned yesterday.
    pub earned_yesterday: u32,

    pub(crate) brackets: Vec<u32>,
    pub(crate) player_brackets: Vec<u32>,
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A daily treat bonus active during the Hellevator event.
pub struct HellevatorTreatBonus {
    /// The position at which the item is worn
    pub typ: HellevatorTreatBonusType,
    /// The strength or amount of the bonus.
    pub amount: u32,
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A monster encountered on a Hellevator floor.
pub struct HellevatorMonster {
    /// All the monsters, that the player has seen already. I have only checked
    pub id: i64,
    /// The level of this pet, or 0 if not yet unlocked.
    pub level: u32,
    /// The position at which the item is worn
    pub typ: HellevatorMonsterElement,
}

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Hash, FromPrimitive)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Elemental damage type of a Hellevator monster.
pub enum HellevatorMonsterElement {
    /// Fire element (Luck).
    Fire = 1,
    /// Cold element.
    Cold = 2,
    /// Lightning element.
    Lightning = 3,
    #[default]
    /// Unknown or unclassified element.
    Unknown = 240,
}

impl HellevatorMonster {
    pub(crate) fn parse(data: &Vals<'_>) -> Option<Self> {
        let Ok(id) = data.i64(0) else {
            data.ignore_all("empty or malformed monster id");
            return None;
        };

        let level = data.u32_or(1, 0);
        let typ = data.enum_opt(2).unwrap_or_default();
        data.ignore(3..data.len(), "extra monster values");
        Some(Self { id, level, typ })
    }
}

impl HellevatorTreatBonus {
    pub(crate) fn parse(data: &Vals<'_>) -> Option<Self> {
        if data.len() < 2 {
            data.ignore_all("incomplete hellevator treat bonus");
            return None;
        }

        let typ = data.enum_opt(0).unwrap_or_default();
        let amount = data.u32_or(1, 0);
        data.ignore(2..data.len(), "extra treat bonus values");
        Some(Self { typ, amount })
    }
}

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Hash, FromPrimitive)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The type of Hellevator daily treat bonus.
pub enum HellevatorTreatBonusType {
    /// Bonus percentage damage against monsters.
    ExtraDamage = 14,
    #[default]
    /// An unknown bonus type.
    Unknown = 240,
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A reward granted for defeating a Hellevator monster.
pub struct HellevatorMonsterReward {
    /// The position at which the item is worn
    pub typ: HellevatorMonsterRewardTyp,
    /// The amount of the reward.
    pub amount: u64,
}

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The category of reward dropped by a Hellevator monster.
pub enum HellevatorMonsterRewardTyp {
    /// Hellevator event points (Hell Tokens).
    Points,
    /// Beer / thirst tickets.
    Tickets,
    /// Premium currency (mushrooms).
    Mushrooms,
    /// Gold/silver currency.
    Silver,
    /// Lucky coins for the wheel of fortune.
    LuckyCoin,
    /// Fortress wood resource.
    Wood,
    /// Fortress stone resource.
    Stone,
    /// Blacksmith arcane splinters resource.
    Arcane,
    /// Blacksmith metal resource.
    Metal,
    /// Underworld souls resource.
    Souls,
    /// Pet food fruit of a specific habitat.
    Fruit(HabitatType),

    #[default]
    /// An unknown reward type.
    Unknown,
}

impl HellevatorMonsterRewardTyp {
    pub(crate) fn parse(data: i64) -> HellevatorMonsterRewardTyp {
        match data {
            1 => HellevatorMonsterRewardTyp::Points,
            2 => HellevatorMonsterRewardTyp::Tickets,
            3 => HellevatorMonsterRewardTyp::Mushrooms,
            4 => HellevatorMonsterRewardTyp::Silver,
            5 => HellevatorMonsterRewardTyp::LuckyCoin,
            6 => HellevatorMonsterRewardTyp::Wood,
            7 => HellevatorMonsterRewardTyp::Stone,
            8 => HellevatorMonsterRewardTyp::Arcane,
            9 => HellevatorMonsterRewardTyp::Metal,
            10 => HellevatorMonsterRewardTyp::Souls,
            11 => HellevatorMonsterRewardTyp::Fruit(HabitatType::Shadow),
            12 => HellevatorMonsterRewardTyp::Fruit(HabitatType::Light),
            13 => HellevatorMonsterRewardTyp::Fruit(HabitatType::Earth),
            14 => HellevatorMonsterRewardTyp::Fruit(HabitatType::Fire),
            15 => HellevatorMonsterRewardTyp::Fruit(HabitatType::Water),

            _ => HellevatorMonsterRewardTyp::Unknown,
        }
    }
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// State of a plain (50-floor section) in the Hellevator guild raid.
pub struct HellevatorRaidFloor {
    pub(crate) today: i64,
    pub(crate) yesterday: i64,

    /// The Hellevator points (Hell Tokens) rewarded for clearing this plain.
    pub point_reward: u32,
    /// The silver rewarded for clearing this plain.
    pub silver_reward: u64,

    /// Names of guild members assigned to this plain today.
    pub today_assigned: Vec<String>,
    /// Names of guild members assigned to this plain yesterday.
    pub yesterday_assigned: Vec<String>,
}

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Hash, FromPrimitive)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The kinds of treats available in the Hellevator shop.
pub enum HellevatorTreatType {
    /// Chocolate chilli pepper treat.
    ChocolateChilliPepper = 1,
    /// Peppermint chocolate treat.
    PeppermintChocolate = 2,
    /// Electroshock treat.
    Electroshock = 3,
    /// Chill ice cream treat.
    ChillIceCream = 4,
    /// Crackling chewing gum treat.
    CracklingChewingGum = 5,
    /// Peppermint chewing gum treat.
    PeppermintChewingGum = 6,
    /// Beer biscuit treat.
    BeerBiscuit = 7,
    /// Ginger bread heart treat.
    GingerBreadHeart = 8,
    /// Fortune cookie treat.
    FortuneCookie = 9,
    /// Canned spinach treat.
    CannedSpinach = 10,
    /// Stone biscuit treat.
    StoneBiscuit = 11,
    /// Organic granola bar treat.
    OrganicGranolaBar = 12,
    /// Chocolate gold coin treat.
    ChocolateGoldCoin = 13,
    #[default]
    /// An unknown treat type.
    Unknown = 230,
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A treat available for purchase in the Hellevator shop or currently active.
///
/// Can be purchased via
/// [`Command::HellevatorBuy`](crate::command::Command::HellevatorBuy).
pub struct HellevatorShopTreat {
    /// Whether this treat is a special / premium offer.
    pub is_special: bool,
    /// The position at which the item is worn
    pub typ: HellevatorTreatType,
    /// Price in key cards or mushrooms.
    pub price: u32,
    /// Duration of the effect in floors (stacks up to 24 floors).
    pub duration: u32,
    /// The strength or magnitude of the treat's effect.
    pub effect_strength: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Daily rewards available from the Hellevator based on guild performance.
pub struct HellevatorDailyReward {
    // TODO: What is the purpose of these fields?
    pub(crate) start_level: u16,
    pub(crate) end_level: u16,

    /// Number of gold chests rewarded.
    pub gold_chests: u16,
    /// Amount of silver rewarded.
    pub silver: u64,

    /// Number of fortress chests rewarded.
    pub fortress_chests: u16,
    /// Amount of wood rewarded.
    pub wood: u64,
    /// Amount of stone rewarded.
    pub stone: u64,

    /// Number of blacksmith chests rewarded.
    pub blacksmith_chests: u16,
    /// The amount of arcane splinters resource currently stored.
    pub arcane: u64,
    /// The amount of metal resource currently stored.
    pub metal: u64,
}

impl HellevatorDailyReward {
    /// Returns `true` if the daily reward can be claimed
    #[must_use]
    pub fn claimable(&self) -> bool {
        self.gold_chests > 0
            || self.fortress_chests > 0
            || self.blacksmith_chests > 0
    }

    pub(crate) fn parse(data: &Vals<'_>) -> Option<HellevatorDailyReward> {
        if data.len() < 10 {
            data.ignore_all("incomplete hellevator daily reward");
            return None;
        }

        let reward = HellevatorDailyReward {
            start_level: data.u16_or(0, 0),
            end_level: data.u16_or(1, 0),
            gold_chests: data.u16_or(2, 0),
            silver: data.u64_or(5, 0),
            fortress_chests: data.u16_or(3, 0),
            wood: data.u64_or(6, 0),
            stone: data.u64_or(7, 0),
            blacksmith_chests: data.u16_or(4, 0),
            arcane: data.u64_or(8, 0),
            metal: data.u64_or(9, 0),
        };
        data.ignore(10..data.len(), "extra daily reward values");
        Some(reward)
    }
}
