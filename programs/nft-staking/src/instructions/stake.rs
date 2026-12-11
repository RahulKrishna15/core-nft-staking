use anchor_lang::prelude::*;
use mpl_core::{
    accounts::BaseAssetV1,
    instructions::AddPluginV1CpiBuilder,
    types::{BurnDelegate, FreezeDelegate, Plugin, PluginAuthority, UpdateAuthority},
};

use crate::{
    core_cpi::set_total_staked,
    error::StakingError,
    state::{Config, StakeRecord, CONFIG_SEED, STAKE_SEED},
};

#[derive(Accounts)]
pub struct Stake<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Account<'info, Config>,

    /// CHECK: checked against the config
    #[account(mut, address = config.collection @ StakingError::CollectionMismatch)]
    pub collection: UncheckedAccount<'info>,

    /// CHECK: a Core asset, read and validated in the handler
    #[account(mut, owner = mpl_core::ID)]
    pub asset: UncheckedAccount<'info>,

    #[account(
        init,
        payer = owner,
        space = 8 + StakeRecord::INIT_SPACE,
        seeds = [STAKE_SEED, asset.key().as_ref()],
        bump,
    )]
    pub stake_record: Account<'info, StakeRecord>,

    /// CHECK: the Metaplex Core program
    #[account(address = mpl_core::ID)]
    pub core_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<Stake>) -> Result<()> {
    let asset_info = ctx.accounts.asset.to_account_info();
    let core_program = ctx.accounts.core_program.to_account_info();
    let collection = ctx.accounts.collection.to_account_info();
    let owner = ctx.accounts.owner.to_account_info();
    let system_program = ctx.accounts.system_program.to_account_info();
    let config_key = ctx.accounts.config.key();

    {
        let data = asset_info.try_borrow_data()?;
        let base = BaseAssetV1::from_bytes(&data)?;
        require_keys_eq!(base.owner, owner.key(), StakingError::NotAssetOwner);
        require!(
            base.update_authority == UpdateAuthority::Collection(ctx.accounts.config.collection),
            StakingError::WrongCollection
        );
    }

    // Lock the NFT in the owner's wallet. The config PDA holds the freeze key, so the
    // owner cannot move it until unstake.
    AddPluginV1CpiBuilder::new(&core_program)
        .asset(&asset_info)
        .collection(Some(&collection))
        .payer(&owner)
        .authority(Some(&owner))
        .system_program(&system_program)
        .plugin(Plugin::FreezeDelegate(FreezeDelegate { frozen: true }))
        .init_authority(PluginAuthority::Address {
            address: config_key,
        })
        .invoke()?;

    // The burn key also goes to the config PDA, for burn_staked_nft.
    AddPluginV1CpiBuilder::new(&core_program)
        .asset(&asset_info)
        .collection(Some(&collection))
        .payer(&owner)
        .authority(Some(&owner))
        .system_program(&system_program)
        .plugin(Plugin::BurnDelegate(BurnDelegate {}))
        .init_authority(PluginAuthority::Address {
            address: config_key,
        })
        .invoke()?;

    let now = Clock::get()?.unix_timestamp;
    let record = &mut ctx.accounts.stake_record;
    record.owner = owner.key();
    record.asset = asset_info.key();
    record.staked_at = now;
    record.last_claim = now;
    record.bump = ctx.bumps.stake_record;

    let config = &mut ctx.accounts.config;
    config.total_staked = config
        .total_staked
        .checked_add(1)
        .ok_or(StakingError::Overflow)?;

    let seeds: &[&[u8]] = &[CONFIG_SEED, &[config.bump]];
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
