use anchor_lang::prelude::*;

use crate::error::StakingError;

pub const CONFIG_SEED: &[u8] = b"config";
pub const STAKE_SEED: &[u8] = b"stake";

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub admin: Pubkey,
    pub collection: Pubkey,
    pub reward_mint: Pubkey,
    /// Reward tokens (base units) earned per second by one staked NFT.
    pub reward_per_second: u64,
    /// One-time reward paid when a staked NFT is burned.
    pub burn_reward: u64,
    pub total_staked: u64,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct StakeRecord {
    pub owner: Pubkey,
    pub asset: Pubkey,
    pub staked_at: i64,
    pub last_claim: i64,
    pub bump: u8,
}

impl StakeRecord {
    /// Rewards earned since the last claim.
    pub fn pending(&self, reward_per_second: u64, now: i64) -> Result<u64> {
        let elapsed = now.saturating_sub(self.last_claim).max(0) as u64;
        elapsed
            .checked_mul(reward_per_second)
            .ok_or_else(|| StakingError::Overflow.into())
    }
}
