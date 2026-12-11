#![allow(dead_code, clippy::result_large_err)]

use {
    anchor_lang::{
        error::ERROR_CODE_OFFSET,
        prelude::Pubkey,
        solana_program::{clock::Clock, instruction::Instruction, system_program},
        InstructionData, ToAccountMetas,
    },
    anchor_spl::associated_token::get_associated_token_address,
    litesvm::{
        types::{FailedTransactionMetadata, TransactionMetadata},
        LiteSVM,
    },
    mpl_core::{
        accounts::{BaseAssetV1, BaseCollectionV1},
        fetch_plugin, fetch_plugins,
        instructions::{CreateCollectionV2Builder, CreateV2Builder, TransferV1Builder},
        types::{Attributes, DataState, PluginType},
    },
    nft_staking::{error::StakingError, state::Config},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

pub type TxResult = Result<TransactionMetadata, FailedTransactionMetadata>;

pub const REWARD_PER_SECOND: u64 = 10;
pub const BURN_REWARD: u64 = 1_000;
pub const DAY: i64 = 86_400;

pub struct Env {
    pub svm: LiteSVM,
    pub admin: Keypair,
    pub collection: Keypair,
    pub reward_mint: Keypair,
    pub config: Pubkey,
}

pub fn new_svm() -> LiteSVM {
    let mut svm = LiteSVM::new();
    let staking = include_bytes!(concat!(
        env!("CARGO_TARGET_TMPDIR"),
        "/../deploy/nft_staking.so"
    ));
    svm.add_program(nft_staking::id(), staking).unwrap();
    // The Core program is not built into LiteSVM, so it is loaded from a devnet dump.
    let core = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/mpl_core_program.so"
    ));
    svm.add_program(mpl_core::ID, core).unwrap();
    svm.set_sysvar(&Clock {
        unix_timestamp: 1_700_000_000,
        ..Clock::default()
    });
    svm
}

pub fn funded(svm: &mut LiteSVM) -> Keypair {
    let kp = Keypair::new();
    svm.airdrop(&kp.pubkey(), 100_000_000_000).unwrap();
    kp
}

pub fn send(
    svm: &mut LiteSVM,
    ixs: &[Instruction],
    payer: &Keypair,
    extra: &[&Keypair],
) -> TxResult {
    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(ixs, Some(&payer.pubkey()), &blockhash);
    let mut signers: Vec<&Keypair> = vec![payer];
    signers.extend_from_slice(extra);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &signers[..]).unwrap();
    let res = svm.send_transaction(tx);
    svm.expire_blockhash();
    res
}

pub fn now(svm: &LiteSVM) -> i64 {
    svm.get_sysvar::<Clock>().unix_timestamp
}

pub fn advance(svm: &mut LiteSVM, seconds: i64) {
    let mut clock = svm.get_sysvar::<Clock>();
    clock.unix_timestamp += seconds;
    svm.set_sysvar(&clock);
}

pub fn config_pda() -> Pubkey {
    Pubkey::find_program_address(&[b"config"], &nft_staking::id()).0
}

pub fn stake_pda(asset: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"stake", asset.as_ref()], &nft_staking::id()).0
}

// ---------- program instructions ----------

pub fn initialize_ix(env: &Env) -> Instruction {
    Instruction::new_with_bytes(
        nft_staking::id(),
        &nft_staking::instruction::Initialize {
            reward_per_second: REWARD_PER_SECOND,
            burn_reward: BURN_REWARD,
            name: "Staked Apes".to_string(),
            uri: "https://example.com/collection.json".to_string(),
        }
        .data(),
        nft_staking::accounts::Initialize {
            admin: env.admin.pubkey(),
            collection: env.collection.pubkey(),
            config: env.config,
            reward_mint: env.reward_mint.pubkey(),
            core_program: mpl_core::ID,
            token_program: anchor_spl::token::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

pub fn stake_ix(env: &Env, owner: &Pubkey, asset: &Pubkey) -> Instruction {
    Instruction::new_with_bytes(
        nft_staking::id(),
        &nft_staking::instruction::Stake {}.data(),
        nft_staking::accounts::Stake {
            owner: *owner,
            config: env.config,
            collection: env.collection.pubkey(),
            asset: *asset,
            stake_record: stake_pda(asset),
            core_program: mpl_core::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

pub fn claim_ix(env: &Env, owner: &Pubkey, asset: &Pubkey) -> Instruction {
    Instruction::new_with_bytes(
        nft_staking::id(),
        &nft_staking::instruction::ClaimRewards {}.data(),
        nft_staking::accounts::ClaimRewards {
            owner: *owner,
            config: env.config,
            stake_record: stake_pda(asset),
            reward_mint: env.reward_mint.pubkey(),
            owner_rewards: rewards_account(env, owner),
            token_program: anchor_spl::token::ID,
            associated_token_program: anchor_spl::associated_token::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

pub fn unstake_ix(env: &Env, owner: &Pubkey, asset: &Pubkey) -> Instruction {
    Instruction::new_with_bytes(
        nft_staking::id(),
        &nft_staking::instruction::Unstake {}.data(),
        nft_staking::accounts::Unstake {
            owner: *owner,
            config: env.config,
            collection: env.collection.pubkey(),
            asset: *asset,
            stake_record: stake_pda(asset),
            reward_mint: env.reward_mint.pubkey(),
            owner_rewards: rewards_account(env, owner),
            core_program: mpl_core::ID,
            token_program: anchor_spl::token::ID,
            associated_token_program: anchor_spl::associated_token::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

pub fn burn_ix(env: &Env, owner: &Pubkey, asset: &Pubkey) -> Instruction {
    Instruction::new_with_bytes(
        nft_staking::id(),
        &nft_staking::instruction::BurnStakedNft {}.data(),
        nft_staking::accounts::BurnStakedNft {
            owner: *owner,
            config: env.config,
            collection: env.collection.pubkey(),
            asset: *asset,
            stake_record: stake_pda(asset),
            reward_mint: env.reward_mint.pubkey(),
            owner_rewards: rewards_account(env, owner),
            core_program: mpl_core::ID,
            token_program: anchor_spl::token::ID,
            associated_token_program: anchor_spl::associated_token::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

pub fn rewards_account(env: &Env, owner: &Pubkey) -> Pubkey {
    get_associated_token_address(owner, &env.reward_mint.pubkey())
}

// ---------- Core helpers (used to set the scene) ----------

/// Mints a Core asset into `collection` and hands it to `owner`.
pub fn mint_nft(
    svm: &mut LiteSVM,
    admin: &Keypair,
    collection: &Pubkey,
    owner: &Pubkey,
    name: &str,
) -> Keypair {
    let asset = Keypair::new();
    let ix = CreateV2Builder::new()
        .asset(asset.pubkey())
        .collection(Some(*collection))
        .authority(Some(admin.pubkey()))
        .payer(admin.pubkey())
        .owner(Some(*owner))
        .system_program(system_program::ID)
        .data_state(DataState::AccountState)
        .name(name.to_string())
        .uri("https://example.com/nft.json".to_string())
        .instruction();
    send(svm, &[ix], admin, &[&asset]).expect("mint nft");
    asset
}

/// A second collection, to check that foreign NFTs are refused.
pub fn other_collection(svm: &mut LiteSVM, admin: &Keypair) -> Keypair {
    let collection = Keypair::new();
    let ix = CreateCollectionV2Builder::new()
        .collection(collection.pubkey())
        .update_authority(Some(admin.pubkey()))
        .payer(admin.pubkey())
        .system_program(system_program::ID)
        .name("Other".to_string())
        .uri("https://example.com/other.json".to_string())
        .instruction();
    send(svm, &[ix], admin, &[&collection]).expect("create collection");
    collection
}

pub fn core_transfer_ix(
    asset: &Pubkey,
    collection: &Pubkey,
    owner: &Pubkey,
    new_owner: &Pubkey,
) -> Instruction {
    TransferV1Builder::new()
        .asset(*asset)
        .collection(Some(*collection))
        .payer(*owner)
        .authority(Some(*owner))
        .new_owner(*new_owner)
        .instruction()
}

// ---------- reading state back ----------

fn account_info_parts(svm: &LiteSVM, key: &Pubkey) -> (u64, Vec<u8>, Pubkey) {
    let acc = svm.get_account(key).expect("account exists");
    (acc.lamports, acc.data, acc.owner)
}

/// The `total_staked` attribute on the collection, as a number.
pub fn total_staked_attribute(svm: &LiteSVM, collection: &Pubkey) -> u64 {
    let (mut lamports, mut data, owner) = account_info_parts(svm, collection);
    let info = anchor_lang::prelude::AccountInfo::new(
        collection,
        false,
        false,
        &mut lamports,
        &mut data,
        &owner,
        false,
    );
    let (_, attributes, _) =
        fetch_plugin::<BaseCollectionV1, Attributes>(&info, PluginType::Attributes)
            .expect("collection has an attributes plugin");
    let entry = attributes
        .attribute_list
        .iter()
        .find(|a| a.key == "total_staked")
        .expect("total_staked attribute");
    entry.value.parse().unwrap()
}

pub fn asset_owner(svm: &LiteSVM, asset: &Pubkey) -> Pubkey {
    let acc = svm.get_account(asset).expect("asset exists");
    BaseAssetV1::from_bytes(&acc.data).unwrap().owner
}

/// Plugin types currently on the asset.
pub fn asset_plugins(svm: &LiteSVM, asset: &Pubkey) -> Vec<PluginType> {
    let acc = svm.get_account(asset).expect("asset exists");
    match fetch_plugins(&acc.data) {
        Ok(records) => records.into_iter().map(|r| r.plugin_type).collect(),
        Err(_) => vec![],
    }
}

pub fn is_frozen(svm: &LiteSVM, asset: &Pubkey) -> bool {
    let (mut lamports, mut data, owner) = account_info_parts(svm, asset);
    let info = anchor_lang::prelude::AccountInfo::new(
        asset,
        false,
        false,
        &mut lamports,
        &mut data,
        &owner,
        false,
    );
    let (_, plugin, _) = fetch_plugin::<BaseAssetV1, mpl_core::types::FreezeDelegate>(
        &info,
        PluginType::FreezeDelegate,
    )
    .expect("asset has a freeze delegate");
    plugin.frozen
}

pub fn config(svm: &LiteSVM, key: &Pubkey) -> Config {
    use anchor_lang::AccountDeserialize;
    let acc = svm.get_account(key).expect("config exists");
    Config::try_deserialize(&mut acc.data.as_slice()).unwrap()
}

pub fn reward_balance(svm: &LiteSVM, env: &Env, owner: &Pubkey) -> u64 {
    match svm.get_account(&rewards_account(env, owner)) {
        Some(acc) => u64::from_le_bytes(acc.data[64..72].try_into().unwrap()),
        None => 0,
    }
}

// ---------- assertions ----------

pub fn assert_staking_error(res: TxResult, expected: StakingError) {
    let err = res.expect_err("transaction should have failed");
    let code = ERROR_CODE_OFFSET + expected as u32;
    let dbg = format!("{:?}", err.err);
    assert!(
        dbg.contains(&format!("Custom({code})")),
        "expected {expected:?} (Custom({code})), got {dbg}\nlogs: {:#?}",
        err.meta.logs
    );
}

/// Anchor's own constraint errors, e.g. 2001 for has_one.
pub fn assert_anchor_code(res: TxResult, code: u32) {
    let err = res.expect_err("transaction should have failed");
    let dbg = format!("{:?}", err.err);
    assert!(
        dbg.contains(&format!("Custom({code})")),
        "expected Custom({code}), got {dbg}\nlogs: {:#?}",
        err.meta.logs
    );
}

// ---------- scene setup ----------

/// Program deployed, collection and reward mint created through `initialize`.
pub fn setup() -> Env {
    let mut svm = new_svm();
    let admin = funded(&mut svm);
    let mut env = Env {
        svm,
        admin,
        collection: Keypair::new(),
        reward_mint: Keypair::new(),
        config: config_pda(),
    };
    let ix = initialize_ix(&env);
    let admin = Keypair::try_from(env.admin.to_bytes().as_slice()).unwrap();
    send(
        &mut env.svm,
        &[ix],
        &admin,
        &[
            &env.collection.insecure_clone(),
            &env.reward_mint.insecure_clone(),
        ],
    )
    .expect("initialize");
    env
}

/// A user with an NFT in the staking collection.
pub fn user_with_nft(env: &mut Env, name: &str) -> (Keypair, Keypair) {
    let user = funded(&mut env.svm);
    let admin = env.admin.insecure_clone();
    let nft = mint_nft(
        &mut env.svm,
        &admin,
        &env.collection.pubkey(),
        &user.pubkey(),
        name,
    );
    (user, nft)
}
