//! Thin wrappers around the Metaplex Core calls this program makes.

use anchor_lang::prelude::*;
use mpl_core::{
    instructions::{
        RemovePluginV1CpiBuilder, UpdateCollectionPluginV1CpiBuilder, UpdatePluginV1CpiBuilder,
    },
    types::{Attribute, Attributes, FreezeDelegate, Plugin, PluginType},
};

pub const TOTAL_STAKED_KEY: &str = "total_staked";

pub fn total_staked_plugin(total: u64) -> Plugin {
    Plugin::Attributes(Attributes {
        attribute_list: vec![Attribute {
            key: TOTAL_STAKED_KEY.to_string(),
            value: total.to_string(),
        }],
    })
}

/// Writes the new `total_staked` value to the collection's Attributes plugin.
/// The config PDA is the plugin authority, so it signs.
pub fn set_total_staked<'info>(
    core_program: &AccountInfo<'info>,
    collection: &AccountInfo<'info>,
    payer: &AccountInfo<'info>,
    config: &AccountInfo<'info>,
    system_program: &AccountInfo<'info>,
    total: u64,
    signer_seeds: &[&[&[u8]]],
) -> Result<()> {
    UpdateCollectionPluginV1CpiBuilder::new(core_program)
        .collection(collection)
        .payer(payer)
        .authority(Some(config))
        .system_program(system_program)
        .plugin(total_staked_plugin(total))
        .invoke_signed(signer_seeds)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
/// Freezes or thaws an asset. Only the freeze delegate (the config PDA) can do this.
pub fn set_frozen<'info>(
    core_program: &AccountInfo<'info>,
    asset: &AccountInfo<'info>,
    collection: &AccountInfo<'info>,
    payer: &AccountInfo<'info>,
    config: &AccountInfo<'info>,
    system_program: &AccountInfo<'info>,
    frozen: bool,
    signer_seeds: &[&[&[u8]]],
) -> Result<()> {
    UpdatePluginV1CpiBuilder::new(core_program)
        .asset(asset)
        .collection(Some(collection))
        .payer(payer)
        .authority(Some(config))
        .system_program(system_program)
        .plugin(Plugin::FreezeDelegate(FreezeDelegate { frozen }))
        .invoke_signed(signer_seeds)?;
    Ok(())
}

/// Removes a plugin from the asset. The owner signs.
pub fn remove_plugin<'info>(
    core_program: &AccountInfo<'info>,
    asset: &AccountInfo<'info>,
    collection: &AccountInfo<'info>,
    owner: &AccountInfo<'info>,
    system_program: &AccountInfo<'info>,
    plugin_type: PluginType,
) -> Result<()> {
    RemovePluginV1CpiBuilder::new(core_program)
        .asset(asset)
        .collection(Some(collection))
        .payer(owner)
        .authority(Some(owner))
        .system_program(system_program)
        .plugin_type(plugin_type)
        .invoke()?;
    Ok(())
}
