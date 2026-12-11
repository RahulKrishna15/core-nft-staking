mod common;

use {
    anchor_lang::prelude::Pubkey, common::*, mpl_core::types::PluginType,
    nft_staking::error::StakingError, solana_signer::Signer,
};

#[test]
fn initialize_creates_the_collection_with_a_zero_counter() {
    let env = setup();

    let cfg = config(&env.svm, &env.config);
    assert_eq!(cfg.admin, env.admin.pubkey());
    assert_eq!(cfg.collection, env.collection.pubkey());
    assert_eq!(cfg.reward_mint, env.reward_mint.pubkey());
    assert_eq!(cfg.reward_per_second, REWARD_PER_SECOND);
    assert_eq!(cfg.burn_reward, BURN_REWARD);
    assert_eq!(cfg.total_staked, 0);
    assert_eq!(
        total_staked_attribute(&env.svm, &env.collection.pubkey()),
        0
    );
}

#[test]
fn stake_freezes_the_nft_and_counts_it_on_the_collection() {
    let mut env = setup();
    let (user, nft) = user_with_nft(&mut env, "Ape #1");

    let ix = stake_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).expect("stake");

    assert!(is_frozen(&env.svm, &nft.pubkey()));
    let plugins = asset_plugins(&env.svm, &nft.pubkey());
    assert!(plugins.contains(&PluginType::FreezeDelegate));
    assert!(plugins.contains(&PluginType::BurnDelegate));
    // still the user's NFT, just locked
    assert_eq!(asset_owner(&env.svm, &nft.pubkey()), user.pubkey());
    assert_eq!(
        total_staked_attribute(&env.svm, &env.collection.pubkey()),
        1
    );
    assert_eq!(config(&env.svm, &env.config).total_staked, 1);
}

#[test]
fn a_staked_nft_cannot_be_transferred() {
    let mut env = setup();
    let (user, nft) = user_with_nft(&mut env, "Ape #1");
    let ix = stake_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).unwrap();

    let buyer = Pubkey::new_unique();
    let ix = core_transfer_ix(
        &nft.pubkey(),
        &env.collection.pubkey(),
        &user.pubkey(),
        &buyer,
    );
    let res = send(&mut env.svm, &[ix], &user, &[]);

    assert!(res.is_err(), "frozen NFT must not move");
    assert_eq!(asset_owner(&env.svm, &nft.pubkey()), user.pubkey());
}

#[test]
fn only_the_owner_can_stake() {
    let mut env = setup();
    let (_owner, nft) = user_with_nft(&mut env, "Ape #1");
    let thief = funded(&mut env.svm);

    let ix = stake_ix(&env, &thief.pubkey(), &nft.pubkey());
    let res = send(&mut env.svm, &[ix], &thief, &[]);

    assert_staking_error(res, StakingError::NotAssetOwner);
    assert_eq!(
        total_staked_attribute(&env.svm, &env.collection.pubkey()),
        0
    );
}

#[test]
fn an_nft_from_another_collection_cannot_be_staked() {
    let mut env = setup();
    let admin = env.admin.insecure_clone();
    let foreign = other_collection(&mut env.svm, &admin);
    let user = funded(&mut env.svm);
    let nft = mint_nft(
        &mut env.svm,
        &admin,
        &foreign.pubkey(),
        &user.pubkey(),
        "Fake",
    );

    let ix = stake_ix(&env, &user.pubkey(), &nft.pubkey());
    let res = send(&mut env.svm, &[ix], &user, &[]);

    assert_staking_error(res, StakingError::WrongCollection);
}

#[test]
fn claim_rewards_pays_for_time_staked_and_keeps_the_nft_locked() {
    let mut env = setup();
    let (user, nft) = user_with_nft(&mut env, "Ape #1");
    let ix = stake_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).unwrap();

    advance(&mut env.svm, DAY);
    let ix = claim_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).expect("claim");

    assert_eq!(
        reward_balance(&env.svm, &env, &user.pubkey()),
        DAY as u64 * REWARD_PER_SECOND
    );
    // claiming is not unstaking
    assert!(is_frozen(&env.svm, &nft.pubkey()));
    assert_eq!(
        total_staked_attribute(&env.svm, &env.collection.pubkey()),
        1
    );
}

#[test]
fn claiming_twice_only_pays_for_the_new_time() {
    let mut env = setup();
    let (user, nft) = user_with_nft(&mut env, "Ape #1");
    let ix = stake_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).unwrap();

    advance(&mut env.svm, 100);
    let ix = claim_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).unwrap();
    advance(&mut env.svm, 50);
    let ix = claim_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).unwrap();

    assert_eq!(
        reward_balance(&env.svm, &env, &user.pubkey()),
        150 * REWARD_PER_SECOND
    );
}

#[test]
fn nobody_else_can_claim_for_a_staker() {
    let mut env = setup();
    let (user, nft) = user_with_nft(&mut env, "Ape #1");
    let ix = stake_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).unwrap();
    advance(&mut env.svm, 100);

    let other = funded(&mut env.svm);
    let ix = claim_ix(&env, &other.pubkey(), &nft.pubkey());
    let res = send(&mut env.svm, &[ix], &other, &[]);

    assert_anchor_code(res, 2001); // has_one = owner
    assert_eq!(reward_balance(&env.svm, &env, &other.pubkey()), 0);
}

#[test]
fn unstake_pays_rewards_and_gives_the_nft_back_unlocked() {
    let mut env = setup();
    let (user, nft) = user_with_nft(&mut env, "Ape #1");
    let ix = stake_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).unwrap();

    advance(&mut env.svm, 3 * DAY);
    let ix = unstake_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).expect("unstake");

    assert_eq!(
        reward_balance(&env.svm, &env, &user.pubkey()),
        3 * DAY as u64 * REWARD_PER_SECOND
    );
    let plugins = asset_plugins(&env.svm, &nft.pubkey());
    assert!(!plugins.contains(&PluginType::FreezeDelegate));
    assert!(!plugins.contains(&PluginType::BurnDelegate));
    assert_eq!(
        total_staked_attribute(&env.svm, &env.collection.pubkey()),
        0
    );
    assert!(env.svm.get_account(&stake_pda(&nft.pubkey())).is_none());

    // the owner can move it again
    let buyer = Pubkey::new_unique();
    let ix = core_transfer_ix(
        &nft.pubkey(),
        &env.collection.pubkey(),
        &user.pubkey(),
        &buyer,
    );
    send(&mut env.svm, &[ix], &user, &[]).expect("transfer after unstake");
    assert_eq!(asset_owner(&env.svm, &nft.pubkey()), buyer);
}

#[test]
fn burn_staked_nft_destroys_it_and_pays_earned_plus_burn_reward() {
    let mut env = setup();
    let (user, nft) = user_with_nft(&mut env, "Ape #1");
    let ix = stake_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).unwrap();

    advance(&mut env.svm, DAY);
    let ix = burn_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).expect("burn");

    // Core leaves a single zero byte behind (the "uninitialized" marker), not an asset.
    let burned = env.svm.get_account(&nft.pubkey()).expect("account is kept");
    assert_eq!(burned.data, vec![0u8]);
    assert_eq!(
        reward_balance(&env.svm, &env, &user.pubkey()),
        DAY as u64 * REWARD_PER_SECOND + BURN_REWARD
    );
    assert_eq!(
        total_staked_attribute(&env.svm, &env.collection.pubkey()),
        0
    );
    assert_eq!(config(&env.svm, &env.config).total_staked, 0);
    assert!(env.svm.get_account(&stake_pda(&nft.pubkey())).is_none());
}

#[test]
fn only_the_staker_can_burn_a_staked_nft() {
    let mut env = setup();
    let (user, nft) = user_with_nft(&mut env, "Ape #1");
    let ix = stake_ix(&env, &user.pubkey(), &nft.pubkey());
    send(&mut env.svm, &[ix], &user, &[]).unwrap();

    let other = funded(&mut env.svm);
    let ix = burn_ix(&env, &other.pubkey(), &nft.pubkey());
    let res = send(&mut env.svm, &[ix], &other, &[]);

    assert_anchor_code(res, 2001);
    assert!(is_frozen(&env.svm, &nft.pubkey()));
}

#[test]
fn the_counter_follows_every_stake_unstake_and_burn() {
    let mut env = setup();
    let (alice, nft_a) = user_with_nft(&mut env, "Ape #1");
    let (bob, nft_b) = user_with_nft(&mut env, "Ape #2");
    let collection = env.collection.pubkey();

    let ix = stake_ix(&env, &alice.pubkey(), &nft_a.pubkey());
    send(&mut env.svm, &[ix], &alice, &[]).unwrap();
    let ix = stake_ix(&env, &bob.pubkey(), &nft_b.pubkey());
    send(&mut env.svm, &[ix], &bob, &[]).unwrap();
    assert_eq!(total_staked_attribute(&env.svm, &collection), 2);

    advance(&mut env.svm, 10);
    let ix = unstake_ix(&env, &alice.pubkey(), &nft_a.pubkey());
    send(&mut env.svm, &[ix], &alice, &[]).unwrap();
    assert_eq!(total_staked_attribute(&env.svm, &collection), 1);

    let ix = burn_ix(&env, &bob.pubkey(), &nft_b.pubkey());
    send(&mut env.svm, &[ix], &bob, &[]).unwrap();
    assert_eq!(total_staked_attribute(&env.svm, &collection), 0);
}
