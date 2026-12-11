use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token};
use mpl_core::{
    instructions::CreateCollectionV2CpiBuilder,
    types::{PluginAuthority, PluginAuthorityPair},
};

use crate::{
    core_cpi::total_staked_plugin,
    error::StakingError,
    state::{Config, CONFIG_SEED},
};

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    /// The new collection. Created here, so it must sign with a fresh keypair.
    #[account(mut)]
    pub collection: Signer<'info>,

    #[account(
        init,
        payer = admin,
        space = 8 + Config::INIT_SPACE,
        seeds = [CONFIG_SEED],
        bump,
    )]
    pub config: Account<'info, Config>,

    #[account(
        init,
        payer = admin,
        mint::decimals = 6,
        mint::authority = config,
    )]
    pub reward_mint: Account<'info, Mint>,

    /// CHECK: the Metaplex Core program
    #[account(address = mpl_core::ID)]
    pub core_program: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler(
    ctx: Context<Initialize>,
    reward_per_second: u64,
    burn_reward: u64,
    name: String,
    uri: String,
) -> Result<()> {
    require!(
        reward_per_second > 0 && burn_reward > 0,
        StakingError::InvalidConfig
    );

    let config = &mut ctx.accounts.config;
    config.admin = ctx.accounts.admin.key();
    config.collection = ctx.accounts.collection.key();
    config.reward_mint = ctx.accounts.reward_mint.key();
    config.reward_per_second = reward_per_second;
    config.burn_reward = burn_reward;
    config.total_staked = 0;
    config.bump = ctx.bumps.config;

    // The collection starts with a total_staked attribute set to 0. The config PDA is the
    // plugin authority, so only this program can change the number later.
    CreateCollectionV2CpiBuilder::new(&ctx.accounts.core_program.to_account_info())
        .collection(&ctx.accounts.collection.to_account_info())
        .update_authority(Some(&ctx.accounts.admin.to_account_info()))
        .payer(&ctx.accounts.admin.to_account_info())
        .system_program(&ctx.accounts.system_program.to_account_info())
        .name(name)
        .uri(uri)
        .plugins(vec![PluginAuthorityPair {
            plugin: total_staked_plugin(0),
            authority: Some(PluginAuthority::Address {
                address: ctx.accounts.config.key(),
            }),
        }])
        .invoke()?;

    Ok(())
}
