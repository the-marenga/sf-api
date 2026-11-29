#[cfg(feature = "serde")]
extern crate serde;
use chrono::{DateTime, Local};
use log::warn;
use num_derive::FromPrimitive;

use super::*;
use crate::{
    command::*,
    error::SFError,
    gamestate::{ServerTime, rewards::RewardType, *},
    response::Vals,
};

impl ExpeditionsEvent {
    /// Checks if the event has started and not yet ended compared to the
    /// current time
    #[must_use]
    pub fn is_event_ongoing(&self) -> bool {
        let now = Local::now();
        matches!((self.start, self.end), (Some(start), Some(end)) if end > now && start < now)
    }

    /// Expeditions finish after the last timer elapses. That means, this can
    /// happen without any new requests. To make sure you do not access an
    /// expedition, that has elapsed, you access expeditions with this
    #[must_use]
    pub fn active(&self) -> Option<&Expedition> {
        self.active.as_ref().filter(|a| !a.is_finished())
    }

    /// Expeditions finish after the last timer elapses. That means, this can
    /// happen without any new requests. To make sure you do not access an
    /// expedition, that has elapsed, you access expeditions with this
    #[must_use]
    pub fn active_mut(&mut self) -> Option<&mut Expedition> {
        self.active.as_mut().filter(|a| !a.is_finished())
    }

    pub(crate) fn update_event(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        self.start = data.server_time_opt(0, server_time);
        self.end = data.server_time_opt(1, server_time);
        data.ignore(2.., "extra expedition event values");
    }

    pub(crate) fn update_available(&mut self, data: &Vals<'_>) {
        if !data.len().is_multiple_of(8) {
            warn!(
                "Available expeditions have weird size: {data:?} {}",
                data.len()
            );
        }
        let complete = data.len() / 8;
        self.available = (0..complete)
            .map(|idx| {
                AvailableExpedition::parse(&data.window(idx * 8..(idx + 1) * 8))
            })
            .collect();
        data.ignore(complete * 8.., "partial available expedition tail");
    }

    pub(crate) fn update_halftime(
        &mut self,
        data: &Vals<'_>,
    ) -> Result<(), SFError> {
        let raw = data.i64(0)?;
        let halftime_for_boss_id = raw.wrapping_neg();
        let reward_data = data.window(1..data.len());
        let complete = reward_data.len() / 2;
        let mut rewards = Vec::with_capacity(complete);
        for idx in 0..complete {
            let chunk = reward_data.window(idx * 2..(idx + 1) * 2);
            let typ = RewardType::parse(chunk.i64_or(0, 0));
            let amount = chunk.u64_or(1, 0);
            rewards.push(Reward { typ, amount });
        }
        reward_data.ignore(complete * 2.., "odd halftime reward tail");

        let exp = self.active.get_or_insert_default();
        exp.halftime_for_boss_id = halftime_for_boss_id;
        exp.rewards = rewards;
        Ok(())
    }
}

/// Information about the current state of the dice game
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DiceGame {
    /// The amount of dice games you can still play today
    pub remaining: u8,
    /// The next free dice game can be played at this point in time
    pub next_free: Option<DateTime<Local>>,
    /// These are the dices, that are laying on the table after the first
    /// round. The ones you can select to keep from
    pub current_dice: Vec<DiceType>,
    /// Whatever we won in the dice game
    pub reward: Option<DiceReward>,
}
/// A special reward, that will be encountered, or earned by going on this
/// expedition
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum ExpeditionSpecial {
    /// This expedition will have an egg to collect
    Egg = 1,
    /// This expedition will advance a daily task
    DailyTask,
}

/// The amount, that you either won or lost gambling. If the value is negative,
/// you lost
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum GambleResult {
    SilverChange(i64),
    MushroomChange(i32),
}
