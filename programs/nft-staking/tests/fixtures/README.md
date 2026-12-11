# Fixtures

`mpl_core_program.so` is the Metaplex Core program, dumped from devnet:

```
solana program dump CoREENxT6tW1HoK8ypY1SxRMZTcVPm7R94rH4PZNhX7d mpl_core_program.so --url devnet
```

LiteSVM does not ship Core, so the tests load this file at the Core program id.
