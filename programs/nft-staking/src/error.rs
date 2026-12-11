use anchor_lang::prelude::*;

#[error_code]
pub enum StakingError {
    #[msg("Reward rate and burn reward must be greater than zero")]
    InvalidConfig,
    #[msg("The signer does not own this asset")]
    NotAssetOwner,
    #[msg("The asset does not belong to the staking collection")]
    WrongCollection,
    #[msg("The collection account does not match the config")]
    CollectionMismatch,
    #[msg("Arithmetic overflow")]
    Overflow,
}
