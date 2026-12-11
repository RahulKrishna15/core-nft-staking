use anchor_lang::prelude::*;

pub mod core_cpi;
pub mod error;
pub mod instructions;
pub mod rewards;
pub mod state;

use instructions::*;

declare_id!("46ycHDq9roGgsA76LBFyP9mdwwMUo7sFZ3mpBkx6bRe9");

#[program]
pub mod nft_staking {
    use super::*;

    pub fn initialize(
        ctx: Context<Initialize>,
        reward_per_second: u64,
        burn_reward: u64,
        name: String,
        uri: String,
    ) -> Result<()> {
        instructions::initialize::handler(ctx, reward_per_second, burn_reward, name, uri)
    }

    pub fn stake(ctx: Context<Stake>) -> Result<()> {
        instructions::stake::handler(ctx)
    }

    pub fn claim_rewards(ctx: Context<ClaimRewards>) -> Result<()> {
        instructions::claim_rewards::handler(ctx)
    }

    pub fn unstake(ctx: Context<Unstake>) -> Result<()> {
        instructions::unstake::handler(ctx)
    }

    pub fn burn_staked_nft(ctx: Context<BurnStakedNft>) -> Result<()> {
        instructions::burn_staked_nft::handler(ctx)
    }
}
