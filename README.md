# NFT Staking on Metaplex Core

An Anchor program where holders lock a Metaplex Core NFT to earn reward tokens. The NFT stays in
the holder's wallet and is frozen with the Core **FreezeDelegate** plugin. Staked NFTs can be
burned through the **BurnDelegate** plugin for a one-time bonus, and the collection keeps a live
`total_staked` count in its **Attributes** plugin.

Program id: `46ycHDq9roGgsA76LBFyP9mdwwMUo7sFZ3mpBkx6bRe9`

## Instructions

| Instruction | Who | What it does |
|---|---|---|
| `initialize` | admin | Creates the Core collection (with a `total_staked = 0` attribute), the config PDA and the reward mint. The config PDA is the mint authority and the attribute's plugin authority. |
| `stake` | NFT owner | Adds a FreezeDelegate (frozen) and a BurnDelegate to the asset, both controlled by the config PDA. Opens a stake record and raises `total_staked` by one. |
| `claim_rewards` | NFT owner | Mints the rewards earned since the last claim. The NFT stays staked and frozen. |
| `unstake` | NFT owner | Pays pending rewards, thaws the NFT, removes both plugins, closes the stake record and lowers `total_staked`. |
| `burn_staked_nft` | NFT owner | Thaws and burns the NFT with the burn delegate, pays pending rewards plus the burn reward, closes the stake record and lowers `total_staked`. |

## How it works

- **Rewards:** `reward_per_second` per staked NFT, counted from the stake time or the last claim,
  whichever is later. Rewards are minted, so the config PDA holds the mint authority.
- **Freeze:** the owner adds the plugins at stake time, but names the config PDA as their authority.
  Only the program can thaw the NFT, so the owner cannot transfer it while it is staked.
- **Burn:** Core refuses to burn a frozen asset, so `burn_staked_nft` thaws it first, then burns it
  with the config PDA as the burn delegate.
- **Collection counter:** the `total_staked` attribute on the collection is written by the program on
  every stake, unstake and burn. The config PDA is its plugin authority, so nobody else can change it.
  The same number is kept in the config account.
- **Checks:** the signer must own the asset, the asset must belong to the staking collection, and the
  stake record must belong to the signer (`has_one = owner`).

## Accounts

- `Config` (`["config"]`): admin, collection, reward mint, `reward_per_second`, `burn_reward`, `total_staked`.
- `StakeRecord` (`["stake", asset]`): owner, asset, `staked_at`, `last_claim`.

## Build and test

```
anchor build
cargo test
```

`anchor build` has to run first because the tests load `target/deploy/nft_staking.so`.
LiteSVM does not include the Core program, so the tests load a copy dumped from devnet
(`programs/nft-staking/tests/fixtures`).

## Tests (12)

| Test | Checks |
|---|---|
| initialize_creates_the_collection_with_a_zero_counter | config values, collection attribute starts at 0 |
| stake_freezes_the_nft_and_counts_it_on_the_collection | frozen, both plugins present, still owned by the user, counter is 1 |
| a_staked_nft_cannot_be_transferred | Core rejects a transfer of a frozen NFT |
| only_the_owner_can_stake | someone else cannot stake an NFT they do not own |
| an_nft_from_another_collection_cannot_be_staked | foreign collection rejected |
| claim_rewards_pays_for_time_staked_and_keeps_the_nft_locked | reward equals seconds times rate, NFT still frozen and counted |
| claiming_twice_only_pays_for_the_new_time | second claim pays only the new seconds |
| nobody_else_can_claim_for_a_staker | `has_one` check on the stake record |
| unstake_pays_rewards_and_gives_the_nft_back_unlocked | rewards paid, plugins removed, counter 0, NFT transferable again |
| burn_staked_nft_destroys_it_and_pays_earned_plus_burn_reward | asset burned, earned plus burn reward paid, counter 0 |
| only_the_staker_can_burn_a_staked_nft | non-staker cannot burn, NFT stays frozen |
| the_counter_follows_every_stake_unstake_and_burn | counter goes 2, 1, 0 across stakes, an unstake and a burn |

## Layout

```
programs/nft-staking/
  src/
    lib.rs              entrypoints
    state.rs            Config, StakeRecord
    core_cpi.rs         Metaplex Core calls (freeze, remove plugin, counter)
    rewards.rs          reward minting
    instructions/       one file per instruction
  tests/
    common/mod.rs       test helpers
    staking.rs          the tests above
    fixtures/           Core program dump
```

## Notes

- Core leaves a one-byte account behind after a burn instead of closing it entirely, so the tests
  check for that.
- Rewards are minted on demand, so the reward token has no fixed supply.
