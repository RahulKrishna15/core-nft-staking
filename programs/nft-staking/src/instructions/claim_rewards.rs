use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Mint, Token, TokenAccount},
};

use crate::{
    rewards,
    state::{Config, StakeRecord, CONFIG_SEED, STAKE_SEED},
};

#[derive(Accounts)]
pub struct ClaimRewards<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    #[account(
        mut,
        has_one = owner,
        seeds = [STAKE_SEED, stake_record.asset.as_ref()],
        bump = stake_record.bump,
    )]
    pub stake_record: Account<'info, StakeRecord>,

    #[account(mut, address = config.reward_mint)]
    pub reward_mint: Account<'info, Mint>,

    #[account(
        init_if_needed,
        payer = owner,
        associated_token::mint = reward_mint,
        associated_token::authority = owner,
    )]
    pub owner_rewards: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

/// Pays what the NFT has earned so far. The NFT stays staked and frozen.
pub fn handler(ctx: Context<ClaimRewards>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let amount = ctx
        .accounts
        .stake_record
        .pending(ctx.accounts.config.reward_per_second, now)?;

    ctx.accounts.stake_record.last_claim = now;

    rewards::pay(
        &ctx.accounts.token_program,
        &ctx.accounts.reward_mint,
        &ctx.accounts.owner_rewards,
        &ctx.accounts.config,
        amount,
    )
}
