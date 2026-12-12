#[cfg(feature = "serde")]
extern crate serde;
use chrono::{DateTime, Local};
use log::warn;
use num_derive::FromPrimitive;
use num_traits::FromPrimitive;

use super::*;
use crate::{error::SFError, gamestate::ServerTime, response::Vals};

/// The wheels Dr. Abawuwu offers. The basic and the basic plus wheel are
/// mutually exclusive, while the winter wheel only exists during the christmas
/// event
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum WheelType {
    Basic = 0,
    BasicPlus,
    Advanced,
    Winter,
    WinterSpecial,
    #[default]
    Unknown = 245,
}

impl WheelType {
    /// Parses a wheel type
    pub(crate) fn parse(raw: u32) -> WheelType {
        Self::from_u32(raw).unwrap_or_else(|| {
            warn!("There might be a new wheel type -> {raw}");
            Self::Unknown
        })
    }
}

/// The resource you want to spend to spin a wheel. Note, that not every wheel
/// accepts every payment
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum WheelTurnType {
    None = 0,
    Mushroom,
    Token,
    VideoAd,
    Free,
    Subscription,
}

/// The spin state of one of the wheels you can currently see
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WheelActiveState {
    /// The amount of times you have spun this wheel today already
    pub turns_today: u8,
    /// The amount of times you have ever spun this wheel
    pub turns_total: u32,
    /// The next time you can spin this wheel for free. This is `None` for
    /// wheels without a free turn
    pub next_free_turn: Option<DateTime<Local>>,
}

impl WheelActiveState {
    /// Parses the `wheel_type/state` pair of one active entry
    pub(crate) fn parse(
        data: &Vals<'_>,
        server_time: ServerTime,
    ) -> (WheelType, WheelActiveState) {
        let wheel_type = WheelType::parse(data.u32_or(0, u32::MAX));
        let state = WheelActiveState {
            turns_today: data.u8_or(1, 0),
            turns_total: data.u32_or(2, 0),
            next_free_turn: data.server_time_opt(3, server_time),
        };
        (wheel_type, state)
    }
}

/// The resource that is used to spin a specific wheel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WheelResource {
    /// The kind of resource this wallet holds
    pub resource_type: WheelResourceType,
    /// The amount of the resource you own
    pub amount: u32,
}

impl WheelResource {
    /// Parses the `wheel_type/resource` pair of one resource wallet
    pub(crate) fn parse(data: &Vals<'_>) -> (WheelType, WheelResource) {
        let wheel_type = WheelType::parse(data.u32_or(0, u32::MAX));
        let resource = WheelResource {
            resource_type: WheelResourceType::parse(data.u32_or(1, 0)),
            amount: data.u32_or(2, 0),
        };
        (wheel_type, resource)
    }
}

/// The resource a wheel is paid with
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u32)]
pub enum WheelResourceType {
    /// Lucky coins, used by the classic wheels
    LuckyCoins = 5,
    /// The event token of the winter wheel
    Snowflakes = 53,
    /// An id that this version does not know about yet
    Unknown(u32),
}

impl WheelResourceType {
    /// Parses a resource type
    pub(crate) fn parse(raw: u32) -> WheelResourceType {
        match raw {
            5 => Self::LuckyCoins,
            53 => Self::Snowflakes,
            x => {
                warn!("There might be a new wheel resource type -> {x}");
                Self::Unknown(x)
            }
        }
    }
}

/// The raw `wheelresult` of the last spin, before it has been paired with the
/// configuration of the spun wheel via [`Wheel::take_result`](Wheel::take_result)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct RawWheelResult {
    /// The index of the field the wheel stopped on. This indexes into the
    /// `rewards` of the configuration of the spun wheel
    wheel_index: usize,
    /// The amount of the reward you have won
    amount: i64,
}

impl RawWheelResult {
    pub(crate) fn parse(data: &Vals<'_>) -> Result<RawWheelResult, SFError> {
        let result = RawWheelResult {
            wheel_index: data.usize(0)?,
            amount: data.i64(1)?,
        };
        Ok(result)
    }
}

/// The thing you won from spinning a wheel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WheelResult {
    /// The reward behind the field the wheel stopped on
    pub reward: WheelConfigReward,
    /// The amount of the reward you have won
    pub amount: i64,
}

/// The reward behind a field of a wheel, resolved from the wheel
/// configuration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum WheelRewardKind {
    Mushrooms,
    Gold,
    Wood,
    Stone,
    Arcane,
    Metal,
    Souls,
    PetFruit,
    Experience,
    EpicItem,
    /// Switches the event wheel to its special wheel for a free bonus spin.
    /// The special wheel type is carried in [`WheelConfigReward::value`](WheelConfigReward::value)
    ChangeWheel,
    Item,
    Unknown(u32),
}

impl WheelRewardKind {
    #[must_use]
    pub(crate) fn from_id(id: u32) -> Self {
        match id {
            3 => Self::Mushrooms,
            4 => Self::Gold,
            6 => Self::Wood,
            7 => Self::Stone,
            8 => Self::Arcane,
            9 => Self::Metal,
            10 => Self::Souls,
            23 => Self::PetFruit,
            24 => Self::Experience,
            36 => Self::EpicItem,
            52 => Self::ChangeWheel,
            56 => Self::Item,
            x => Self::Unknown(x),
        }
    }
}

/// One reward you can win on a field of a wheel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WheelConfigReward {
    /// The kind of reward behind this field
    pub reward: WheelRewardKind,
    /// A parameter sent alongside the reward. For
    /// [`WheelRewardKind::ChangeWheel`] this is the wheel type to switch to,
    /// for the other rewards it seems to be the reward tier. The actual amount
    /// of a win is carried by the `wheelresult`, so this can be ignored for
    /// most purposes
    pub value: u32,
}

impl WheelConfigReward {
    /// For [`WheelRewardKind::ChangeWheel`] rewards, the wheel the event
    /// wheel switches to for the bonus spin
    #[must_use]
    pub fn change_wheel_target(&self) -> Option<WheelType> {
        if self.reward == WheelRewardKind::ChangeWheel {
            WheelType::from_u32(self.value)
        } else {
            None
        }
    }
}

/// The static configuration of one of the wheels. Only sent in response to
/// `WheelOfFortuneEnter` with `request_config` set
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WheelConfigEntry {
    /// The maximum amount of turns you can spin this wheel per day. `0` seems
    /// to mean "no fixed limit"
    pub max_turns: u32,
    /// The price in wheel tokens for one spin of this wheel
    pub token_price: u32,
    /// The price in mushrooms for one spin of this wheel
    pub mushrooms_price: u32,
    /// The time this wheel disappears again. Only set for event wheels
    pub event_end: Option<DateTime<Local>>,
    /// One entry per field of the wheel
    pub rewards: Vec<WheelConfigReward>,
}

/// Everything known about one of the wheels. Aspects the server has not sent
/// (yet) are `None`
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WheelEntry {
    /// The spin state of the wheel, while it is currently visible
    pub active: Option<WheelActiveState>,
    /// The resource wallet used to spin this wheel, if it needs one
    pub resource: Option<WheelResource>,
    /// The static configuration of the wheel, if it has been fetched already
    pub config: Option<WheelConfigEntry>,
}

impl Wheel {
    /// Updates the state of all wheels from the `wheelsactive` key
    pub(crate) fn update_active(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        let _count = data.usize_or(0, 0);
        let complete_len = data.len().saturating_sub(1) / 4 * 4;
        for (_, entry) in &mut self.wheels {
            entry.active = None;
        }

        for chunk in data.window(1..1 + complete_len).chunks(4) {
            let (wheel_type, state) =
                WheelActiveState::parse(&chunk, server_time);
            self.entry_mut(wheel_type).active = Some(state);
        }
    }

    /// Updates the wheel resources from the `wheelsresource` key
    pub(crate) fn update_resources(&mut self, data: &Vals<'_>) {
        let complete_len = data.len() / 3 * 3;
        for (_, entry) in &mut self.wheels {
            entry.resource = None;
        }
        for chunk in data.window(0..complete_len).chunks(3) {
            let (wheel_type, resource) = WheelResource::parse(&chunk);
            self.entry_mut(wheel_type).resource = Some(resource);
        }
    }

    /// Updates the wheel configurations from the `wheelsconfig` key
    pub(crate) fn update_config(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        let count = data.usize_or(0, 0);
        for (_, entry) in &mut self.wheels {
            entry.config = None;
        }
        let mut offset = 1;
        for _ in 0..count {
            let remaining = data.len().saturating_sub(offset);
            if remaining < 6 {
                warn!(
                    "truncated wheel config: {remaining} values left for the \
                     fixed prefix"
                );
                break;
            }
            let chunk = data.window(offset..offset + 6);
            let wheel_type = WheelType::parse(chunk.u32_or(0, u32::MAX));
            let announced_fields = chunk.u32_or(1, 0);
            let mut config = WheelConfigEntry {
                max_turns: chunk.u32_or(2, 0),
                token_price: chunk.u32_or(3, 0),
                mushrooms_price: chunk.u32_or(4, 0),
                event_end: chunk.server_time_opt(5, server_time),
                rewards: Vec::new(),
            };
            offset += 6;

            let available = remaining.saturating_sub(6) / 2;
            let fields = usize::try_from(announced_fields).unwrap_or(0);
            if fields > available {
                warn!(
                    "truncated wheel config rewards: {fields} announced, \
                     {available} present"
                );
            }
            let reward_end = offset + fields.min(available) * 2;
            config.rewards = data
                .window(offset..reward_end)
                .chunks(2)
                .map(|pair| WheelConfigReward {
                    reward: WheelRewardKind::from_id(pair.u32_or(0, 0)),
                    value: pair.u32_or(1, 0),
                })
                .collect();
            offset = reward_end;

            self.entry_mut(wheel_type).config = Some(config);
        }
    }

    /// Stores the raw result of spinning a wheel from the `wheelresult` key
    pub(crate) fn update_result(
        &mut self,
        data: &Vals<'_>,
    ) -> Result<(), SFError> {
        self.result = Some(RawWheelResult::parse(data)?);
        Ok(())
    }

    /// Everything known about a specific wheel
    #[must_use]
    pub fn entry(&self, wheel_type: WheelType) -> Option<&WheelEntry> {
        self.wheels
            .iter()
            .find(|(typ, _)| *typ == wheel_type)
            .map(|(_, entry)| entry)
    }

    /// The entry of a specific wheel, creating an empty one for wheels that
    /// have not been seen before
    fn entry_mut(&mut self, wheel_type: WheelType) -> &mut WheelEntry {
        if !self.wheels.iter().any(|(typ, _)| *typ == wheel_type) {
            self.wheels.push((wheel_type, WheelEntry::default()));
        }
        let Some((_, entry)) =
            self.wheels.iter_mut().find(|(typ, _)| *typ == wheel_type)
        else {
            unreachable!("a wheel entry was just pushed")
        };
        entry
    }

    /// Returns the result of the last spin, resolved against the static
    /// configuration of `wheel_type`, and clears it. Since the `wheelresult`
    /// response does not repeat which wheel was spun, the spun wheel type is
    /// only known to the caller. The configuration has to be fetched first
    /// via `WheelOfFortuneEnter` with `request_config` set. Until the result
    /// can be resolved, it is kept, so calling this again after fetching the
    /// configuration still works
    pub fn take_result(
        &mut self,
        wheel_type: WheelType,
    ) -> Option<WheelResult> {
        let raw = self.result.as_ref()?;
        let wheel_index = raw.wheel_index;
        let amount = raw.amount;
        let Some(reward) = self
            .entry(wheel_type)
            .and_then(|entry| entry.config.as_ref())
            .and_then(|config| config.rewards.get(wheel_index))
            .copied()
        else {
            warn!(
                "wheel result has no configured reward (wheel {wheel_type:?}, \
                 field {wheel_index})"
            );
            return None;
        };
        self.result = None;
        Some(WheelResult { reward, amount })
    }
}

impl Task {
    /// The amount of tasks you have collected
    #[must_use]
    pub fn is_completed(&self) -> bool {
        self.current >= self.target
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Local};

    use super::*;

    fn server_time() -> ServerTime {
        ServerTime::default()
    }

    fn local(timestamp: i64) -> DateTime<Local> {
        DateTime::from_timestamp(timestamp, 0)
            .unwrap()
            .naive_utc()
            .and_local_timezone(Local)
            .latest()
            .unwrap()
    }

    #[test]
    fn active_entries_parse_full_and_after_spin() {
        let mut wheel = Wheel::default();

        let full = Vals::from("2/0/0/0/1795881465/3/0/0/0");
        wheel.update_active(&full, server_time());
        full.assert_all_read();
        assert_eq!(wheel.wheels.len(), 2);
        let basic = wheel.entry(WheelType::Basic).unwrap();
        let basic_active = basic.active.unwrap();
        assert_eq!(basic_active.turns_today, 0);
        assert_eq!(basic_active.next_free_turn, Some(local(1_795_881_465)));
        let winter = wheel.entry(WheelType::Winter).unwrap();
        let winter_active = winter.active.unwrap();
        assert_eq!(winter_active.turns_total, 0);
        assert_eq!(winter_active.next_free_turn, None);

        let spun = Vals::from("1/2/1/1/1795878835");
        wheel.update_active(&spun, server_time());
        spun.assert_all_read();
        // The previously seen wheels keep their (now empty) entries
        assert_eq!(wheel.wheels.len(), 3);
        assert!(wheel.entry(WheelType::Basic).unwrap().active.is_none());
        let advanced = wheel.entry(WheelType::Advanced).unwrap();
        let active = advanced.active.unwrap();
        assert_eq!(active.turns_today, 1);
        assert_eq!(active.turns_total, 1);
    }

    #[test]
    fn resources_parse_single_and_multiple_triples() {
        let mut wheel = Wheel::default();

        let single = Vals::from("3/53/24");
        wheel.update_resources(&single);
        single.assert_all_read();
        assert_eq!(wheel.wheels.len(), 1);
        assert_eq!(
            wheel.entry(WheelType::Winter).unwrap().resource,
            Some(WheelResource {
                resource_type: WheelResourceType::Snowflakes,
                amount: 24,
            })
        );

        let multiple = Vals::from("0/5/10/3/53/24");
        wheel.update_resources(&multiple);
        multiple.assert_all_read();
        assert_eq!(wheel.wheels.len(), 2);
        let basic = wheel.entry(WheelType::Basic).unwrap();
        assert_eq!(
            basic.resource,
            Some(WheelResource {
                resource_type: WheelResourceType::LuckyCoins,
                amount: 10,
            })
        );
    }

    #[test]
    fn result_parses_and_resolves_via_take_result() {
        let mut wheel = Wheel::default();
        let data = Vals::from(
            "1/3/8/0/1/0/1799279940/4/1/8/1/10/1/52/4/7/1/6/1/9/1/3/1",
        );
        wheel.update_config(&data, server_time());

        let raw = Vals::from("6/748");
        wheel.update_result(&raw).unwrap();
        raw.assert_all_read();

        let result = wheel.take_result(WheelType::Winter).unwrap();
        assert_eq!(result.reward.reward, WheelRewardKind::Metal);
        assert_eq!(result.amount, 748);
        // The result is consumed by taking it
        assert!(wheel.take_result(WheelType::Winter).is_none());

        assert!(wheel.update_result(&Vals::from("bad")).is_err());
    }

    #[test]
    fn take_result_keeps_unresolvable_results_until_configured() {
        let mut wheel = Wheel::default();

        // Without a fetched configuration nothing can be resolved and the
        // result is kept
        let raw = Vals::from("6/748");
        wheel.update_result(&raw).unwrap();
        assert!(wheel.take_result(WheelType::Winter).is_none());

        // Once the configuration arrives, the kept result resolves
        let data = Vals::from(
            "1/3/8/0/1/0/1799279940/4/1/8/1/10/1/52/4/7/1/6/1/9/1/3/1",
        );
        wheel.update_config(&data, server_time());
        let result = wheel.take_result(WheelType::Winter).unwrap();
        assert_eq!(result.reward.reward, WheelRewardKind::Metal);
        assert_eq!(result.amount, 748);

        // An index beyond the fields of the wheel cannot be resolved either
        wheel.update_result(&Vals::from("8/1")).unwrap();
        assert!(wheel.take_result(WheelType::Winter).is_none());
    }

    #[test]
    fn config_parses_all_five_wheels_of_a_real_response() {
        let mut wheel = Wheel::default();
        let raw = "5/0/10/20/10/1/0/6/0/7/0/24/0/4/0/56/0/3/1/6/1/7/1/24/1/4/\
                   1/1/10/20/10/1/0/52/2/7/0/24/0/4/0/56/0/52/2/6/1/7/1/24/1/\
                   4/1/2/10/20/10/1/0/3/1/6/1/7/1/24/1/4/1/56/0/55/0/10/1/24/\
                   0/8/0/3/8/0/1/0/1799279940/4/1/8/1/10/1/52/4/7/1/6/1/9/1/3/\
                   1/4/4/0/1/0/1799279940/36/0/23/1/3/1/4/1";
        let data = Vals::from(raw);
        wheel.update_config(&data, server_time());
        data.assert_all_read();

        assert_eq!(wheel.wheels.len(), 5);
        let basic = wheel
            .entry(WheelType::Basic)
            .unwrap()
            .config
            .as_ref()
            .unwrap();
        assert_eq!(basic.max_turns, 20);
        assert_eq!(basic.token_price, 10);
        assert_eq!(basic.mushrooms_price, 1);
        assert_eq!(basic.event_end, None);
        assert_eq!(basic.rewards.len(), 10);
        assert_eq!(basic.rewards[0].reward, WheelRewardKind::Wood);
        assert_eq!(basic.rewards[0].value, 0);

        let winter = wheel
            .entry(WheelType::Winter)
            .unwrap()
            .config
            .as_ref()
            .unwrap();
        assert_eq!(winter.max_turns, 0);
        assert_eq!(winter.token_price, 1);
        assert_eq!(winter.event_end, Some(local(1_799_279_940)));
        assert_eq!(winter.rewards.len(), 8);
        assert_eq!(winter.rewards[3].value, 4);

        let special = wheel
            .entry(WheelType::WinterSpecial)
            .unwrap()
            .config
            .as_ref()
            .unwrap();
        assert_eq!(special.rewards.len(), 4);
        assert_eq!(special.rewards[0].reward, WheelRewardKind::EpicItem);
    }

    #[test]
    fn config_handles_truncated_reward_lists() {
        let mut wheel = Wheel::default();

        let truncated = Vals::from("1/0/10/20/10/1/0/6/0/7/0");
        wheel.update_config(&truncated, server_time());
        truncated.assert_all_read();
        assert_eq!(wheel.wheels.len(), 1);
        let basic = wheel
            .entry(WheelType::Basic)
            .unwrap()
            .config
            .as_ref()
            .unwrap();
        // Two of the ten announced rewards are present
        assert_eq!(basic.rewards.len(), 2);

        let empty = Vals::from("");
        wheel.update_config(&empty, server_time());
        empty.assert_all_read();
        // A config response replaces every previously known configuration
        assert!(wheel.entry(WheelType::Basic).unwrap().config.is_none());
    }

    #[test]
    fn wheel_type_maps_known_and_unknown_ids() {
        assert_eq!(WheelType::from_u32(0), Some(WheelType::Basic));
        assert_eq!(WheelType::from_u32(1), Some(WheelType::BasicPlus));
        assert_eq!(WheelType::from_u32(2), Some(WheelType::Advanced));
        assert_eq!(WheelType::from_u32(3), Some(WheelType::Winter));
        assert_eq!(WheelType::from_u32(4), Some(WheelType::WinterSpecial));
        assert_eq!(WheelType::from_u32(99), None);
    }

    #[test]
    fn reward_kinds_map_verified_ids() {
        // All ids verified against live server responses
        assert_eq!(WheelRewardKind::from_id(3), WheelRewardKind::Mushrooms);
        assert_eq!(WheelRewardKind::from_id(4), WheelRewardKind::Gold);
        assert_eq!(WheelRewardKind::from_id(6), WheelRewardKind::Wood);
        assert_eq!(WheelRewardKind::from_id(7), WheelRewardKind::Stone);
        assert_eq!(WheelRewardKind::from_id(8), WheelRewardKind::Arcane);
        assert_eq!(WheelRewardKind::from_id(9), WheelRewardKind::Metal);
        assert_eq!(WheelRewardKind::from_id(10), WheelRewardKind::Souls);
        assert_eq!(WheelRewardKind::from_id(23), WheelRewardKind::PetFruit);
        assert_eq!(WheelRewardKind::from_id(24), WheelRewardKind::Experience);
        assert_eq!(WheelRewardKind::from_id(36), WheelRewardKind::EpicItem);
        assert_eq!(WheelRewardKind::from_id(52), WheelRewardKind::ChangeWheel);
        assert_eq!(WheelRewardKind::from_id(56), WheelRewardKind::Item);
        assert_eq!(
            WheelRewardKind::from_id(999),
            WheelRewardKind::Unknown(999)
        );
    }

    #[test]
    fn resource_types_map_verified_ids() {
        // Both ids verified against live server responses
        assert_eq!(WheelResourceType::parse(5), WheelResourceType::LuckyCoins);
        assert_eq!(WheelResourceType::parse(53), WheelResourceType::Snowflakes);
        assert_eq!(
            WheelResourceType::parse(99),
            WheelResourceType::Unknown(99)
        );
    }

    #[test]
    fn winter_config_rewards_resolve_to_kinds_and_targets() {
        let mut wheel = Wheel::default();
        // Winter section of a real `wheelsconfig` response
        let data = Vals::from(
            "1/3/8/0/1/0/1799279940/4/1/8/1/10/1/52/4/7/1/6/1/9/1/3/1",
        );
        wheel.update_config(&data, server_time());
        data.assert_all_read();

        let winter = wheel
            .entry(WheelType::Winter)
            .unwrap()
            .config
            .as_ref()
            .unwrap();
        assert_eq!(winter.rewards.len(), 8);
        assert_eq!(winter.rewards[0].reward, WheelRewardKind::Gold);
        assert_eq!(winter.rewards[1].reward, WheelRewardKind::Arcane);
        assert_eq!(winter.rewards[2].reward, WheelRewardKind::Souls);
        assert_eq!(winter.rewards[3].reward, WheelRewardKind::ChangeWheel);
        assert_eq!(winter.rewards[4].reward, WheelRewardKind::Stone);
        assert_eq!(winter.rewards[5].reward, WheelRewardKind::Wood);
        assert_eq!(winter.rewards[6].reward, WheelRewardKind::Metal);
        assert_eq!(winter.rewards[7].reward, WheelRewardKind::Mushrooms);

        // The change wheel reward switches to the gingerbread wheel
        assert_eq!(
            winter.rewards[3].change_wheel_target(),
            Some(WheelType::WinterSpecial)
        );
        assert_eq!(winter.rewards[0].change_wheel_target(), None);
    }

    #[test]
    fn event_wheel_flip_sequence_and_lookups() {
        let mut wheel = Wheel::default();

        // Both event wheel configurations are known before the spins
        let config = Vals::from(
            "2/3/8/0/1/0/1799279940/4/1/8/1/10/1/52/4/7/1/6/1/9/1/3/14/4/0/1/\
             0/1799279940/36/",
        );
        wheel.update_config(&config, server_time());
        config.assert_all_read();

        // A snowflake wallet for the winter wheel and the lucky coins of the
        // classic wheel
        let resources = Vals::from("0/5/12/3/53/24");
        wheel.update_resources(&resources);
        resources.assert_all_read();
        assert_eq!(
            wheel.entry(WheelType::Winter).unwrap().resource,
            Some(WheelResource {
                resource_type: WheelResourceType::Snowflakes,
                amount: 24,
            })
        );

        // Landing on the change wheel field flips the active event wheel to
        // the special (gingerbread) wheel and moves the token wallet with it
        let switched = Vals::from("2/0/2/2/1797033601/4/0/0/0");
        wheel.update_active(&switched, server_time());
        let flipped_resources = Vals::from("0/5/12/4/53/23");
        wheel.update_resources(&flipped_resources);
        flipped_resources.assert_all_read();
        assert!(wheel.entry(WheelType::Winter).unwrap().active.is_none());
        assert!(wheel.entry(WheelType::Winter).unwrap().resource.is_none());
        let special = wheel.entry(WheelType::WinterSpecial).unwrap();
        assert_eq!(special.active.unwrap().turns_today, 0);
        assert_eq!(
            special.resource,
            Some(WheelResource {
                resource_type: WheelResourceType::Snowflakes,
                amount: 23,
            })
        );

        // The configuration of the flipped away wheel survives, so the result
        // of the spin can still be resolved
        wheel.update_result(&Vals::from("3/4")).unwrap();
        let result = wheel.take_result(WheelType::Winter).unwrap();
        assert_eq!(result.reward.reward, WheelRewardKind::ChangeWheel);
        assert_eq!(
            result.reward.change_wheel_target(),
            Some(WheelType::WinterSpecial)
        );

        // The gingerbread spin flips the wheel back to the winter wheel
        let switched_back = Vals::from("2/0/2/2/1797033601/3/1/1/0");
        wheel.update_active(&switched_back, server_time());
        switched_back.assert_all_read();
        assert!(
            wheel
                .entry(WheelType::WinterSpecial)
                .unwrap()
                .active
                .is_none()
        );
        let winter = wheel.entry(WheelType::Winter).unwrap();
        assert_eq!(winter.active.as_ref().unwrap().turns_today, 1);
        // The gingerbread spin is free, so the wallet just moves back
        let moved_back = Vals::from("0/5/12/3/53/23");
        wheel.update_resources(&moved_back);
        assert!(
            wheel
                .entry(WheelType::WinterSpecial)
                .unwrap()
                .resource
                .is_none()
        );
        assert!(wheel.entry(WheelType::Winter).unwrap().resource.is_some());
    }
}
