use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Mint, Token, TokenAccount},
};
use mpl_core::instructions::BurnV1CpiBuilder;

use crate::{
    core_cpi::{set_frozen, set_total_staked},
    error::StakingError,
    rewards,
    state::{Config, StakeRecord, CONFIG_SEED, STAKE_SEED},
};

#[derive(Accounts)]
pub struct BurnStakedNft<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    /// CHECK: checked against the config
    #[account(mut, address = config.collection @ StakingError::CollectionMismatch)]
    pub collection: UncheckedAccount<'info>,

    /// CHECK: must be the asset that was staked
    #[account(mut, address = stake_record.asset)]
    pub asset: UncheckedAccount<'info>,

    #[account(
        mut,
        close = owner,
        has_one = owner,
        seeds = [STAKE_SEED, asset.key().as_ref()],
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

    /// CHECK: the Metaplex Core program
    #[account(address = mpl_core::ID)]
    pub core_program: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

/// Burns the staked NFT with the program's burn delegate and pays the earned rewards
/// plus the one-time burn reward.
pub fn handler(ctx: Context<BurnStakedNft>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let config = &ctx.accounts.config;
    let earned = ctx
        .accounts
        .stake_record
        .pending(config.reward_per_second, now)?;
    let amount = earned
        .checked_add(config.burn_reward)
        .ok_or(StakingError::Overflow)?;

    let core_program = ctx.accounts.core_program.to_account_info();
    let asset = ctx.accounts.asset.to_account_info();
    let collection = ctx.accounts.collection.to_account_info();
    let owner = ctx.accounts.owner.to_account_info();
    let system_program = ctx.accounts.system_program.to_account_info();
    let config_info = config.to_account_info();
    let seeds: &[&[u8]] = &[CONFIG_SEED, &[config.bump]];

    // A frozen asset cannot be burned, so thaw it first.
    set_frozen(
        &core_program,
        &asset,
        &collection,
        &owner,
        &config_info,
        &system_program,
        false,
        &[seeds],
    )?;

    BurnV1CpiBuilder::new(&core_program)
        .asset(&asset)
        .collection(Some(&collection))
        .payer(&owner)
        .authority(Some(&config_info))
        .system_program(Some(&system_program))
        .invoke_signed(&[seeds])?;

    rewards::pay(
        &ctx.accounts.token_program,
        &ctx.accounts.reward_mint,
        &ctx.accounts.owner_rewards,
        &ctx.accounts.config,
        amount,
    )?;

    let config = &mut ctx.accounts.config;
    config.total_staked = config
        .total_staked
        .checked_sub(1)
        .ok_or(StakingError::Overflow)?;

    set_total_staked(
        &core_program,
        &collection,
        &owner,
        &config.to_account_info(),
        &system_program,
        config.total_staked,
        &[seeds],
    )
}
