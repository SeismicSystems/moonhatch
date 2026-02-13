# pump-rand (Moonhatch)

Token launchpad DApp on Seismic — lets users create, trade, and graduate meme coins with confidential on-chain state. Coins start on a bonding curve and "graduate" to a Uniswap V2 DEX after reaching 1 ETH threshold. Uses Seismic shielded types (`suint256`, `saddress`) for private balances and per-address tracking.

## What This Does

- **PumpRand contract**: Factory that creates `PumpCoin` tokens with bonding-curve mechanics, manages graduation, and deploys liquidity to a SushiSwap/Uniswap V2 fork
- **Rust server** (Axum): REST API + WebSocket server on `:3000` — serves coin data, handles image uploads to S3, pushes real-time trade updates
- **Rust listener**: Subscribes to on-chain events (CoinCreated, WeiInUpdated, CoinGraduated, DeployedToDex) via alloy pubsub, writes to Postgres, notifies server via Unix socket
- **React frontend** (Vite): Wallet-connected UI with RainbowKit, real-time price charts (lightweight-charts), coin browsing/creation

## Prerequisites

| Tool           | Version | Install                                                                                                                        |
| -------------- | ------- | ------------------------------------------------------------------------------------------------------------------------------ |
| Bun            | 1.2+    | `curl -fsSL https://bun.sh/install \| bash`                                                                                    |
| Rust (stable)  | 1.91+   | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh`                                                              |
| Rust (nightly) | any     | `rustup toolchain install nightly`                                                                                             |
| PostgreSQL     | 14+     | macOS: `brew install postgresql@16` / Linux: `sudo apt install postgresql`                                                     |
| Diesel CLI     | 2.x     | `cargo install diesel_cli --no-default-features --features postgres`                                                           |
| Seismic tools  | latest  | `curl -fsSL https://raw.githubusercontent.com/SeismicSystems/seismic-foundry/seismic/sfoundryup/install \| bash && sfoundryup` |

Seismic tools install to `~/.seismic/bin/` and provide: `sforge`, `sanvil`, `ssolc`, `reth`.

## Build

### Frontend (verified working)

```bash
bun install                # install all workspace dependencies
bun run web:build          # typecheck + vite production build
```

Output: `packages/web/dist/`

### Contracts

```bash
bun run contract:build     # sforge build
```

> **Known issue**: The current `ssolc` (0.8.31-develop) rejects `saddress` as mapping keys in `PumpCoin.sol:14`. This contract requires a newer Seismic compiler that permits shielded types in mapping keys. The compiled ABIs are checked into `contracts/abis/` so frontend development is unblocked.

### Rust backend

```bash
cargo build                # debug build → target/debug/{server,listener}
cargo build --release      # release build → target/release/{server,listener}
```

> **Known issue**: The `Cargo.toml` pins `seismic-alloy` at rev `23845ba` which has been force-pushed away from the remote. Fresh `cargo build` fails with "revision not found". Existing cached builds in `target/` still work. To unblock: update the rev in `Cargo.toml` `[patch.crates-io]` to a current commit from `SeismicSystems/seismic-alloy`.

## Test

### Rust

```bash
cargo test                               # all tests
cargo test --package pump test_calldata  # specific test
```

Only one test exists: `crates/pump/src/contract/coin.rs::test_calldata` — tests ABI encoding for contract calls.

### Solidity

```bash
cd contracts && sforge test              # all tests
sforge test --match-test <name>          # specific test
```

Test files: `contracts/test/PumpRand.t.sol`, `contracts/test/SushiSwap.t.sol`

> Blocked by same ssolc compiler issue as contract build (see above).

### Frontend

```bash
bun run web:typecheck      # TypeScript type checking
bun run web:lint           # ESLint
```

Both verified passing.

## Lint / Format

```bash
bun run check              # all: rust fmt check + web typecheck + web lint

# Individual
bun run rust:fmt           # format Rust (requires nightly)
bun run rust:fmt:check     # check Rust formatting only
bun run web:lint           # ESLint on frontend
bun run web:typecheck      # TypeScript type checking
```

## Database

PostgreSQL with Diesel ORM. Schema in `crates/pump/src/db/schema.rs` (auto-generated).

**Tables**: `coins`, `pools`, `pool_prices`, `trades`

```bash
bun run db:migrate         # apply pending migrations
bun run db:revert          # revert last migration
bun run db:reset           # drop all + re-migrate
bun run db:shell           # psql shell (reads DATABASE_URL from .env)
```

Migrations live in `crates/pump/migrations/`. The `diesel.toml` configures schema output to `crates/pump/src/db/schema.rs`.

## Local Development

### Environment setup

Copy an env template to `.env`:

```bash
bun run env:local:anvil    # cp .env.local-anvil .env (local Anvil node)
bun run env:devnet         # cp .env.devnet .env (devnet)
```

Required variables in `.env`:

- `DATABASE_URL` — Postgres connection string
- `RPC_URL` — Blockchain RPC endpoint (e.g. `http://localhost:8545`)
- `VITE_CHAIN_ID` — Chain ID for contract ABI resolution
- `DEPLOYER_PRIVATE_KEY` — Private key for contract deployment

### Full local stack

```bash
bun dev:local              # start anvil (with state) + server + listener + web dev
bun dev:local:reset        # fresh anvil + db reset + contract deploy + server + listener + web dev
```

This runs `packages/processes/src/main.ts` which spawns all processes and handles cleanup on Ctrl+C. The listener starts with a 5-second delay to let the server initialize first.

### Individual services

```bash
sanvil --state ~/.anvil               # local blockchain node
bun run server:dev                     # cargo run --bin server (port 3000)
bun run listener:dev                   # cargo run --bin listener
bun run web:dev                        # vite dev server (port 5173)
```

### Contract workflow

```bash
bun run contract:build                 # compile with sforge
bun run contract:deploy                # build + deploy + extract ABIs + addresses
bun run contract:abis:copy             # copy ABIs to frontend (needs VITE_CHAIN_ID in .env)
```

## Project Layout

```
crates/
  pump/                    Shared library: DB models, contract ABIs, client abstractions
    src/client/            Alloy provider wrappers (HTTP, WS, block, pool, contract_address)
    src/contract/          Contract interaction (pump, coin, pair, factory, dex)
    src/db/                Diesel models, schema, pool management
    src/error/             Error types (PumpError, ListenerError)
    migrations/            7 Diesel migrations (coins, pools, pool_prices, trades, hidden_coins)
  server/                  Axum HTTP/WS server binary
    src/http.rs            REST handlers (CRUD coins, upload, verify, deploy, sync)
    src/ws.rs              WebSocket handler for real-time updates
    src/sock.rs            Unix socket listener (receives events from listener)
    src/state.rs           AppState: S3 client, DB pool, PumpClient, WS broadcast
  listener/                Blockchain event listener binary
    src/handler.rs         Event handling (CoinCreated, WeiInUpdated, etc.)
    src/sock.rs            Unix socket sender (notifies server of events)
packages/
  web/                     React frontend (Vite + Tailwind v4 + MUI + RainbowKit)
    src/pages/             Home, Coins, HowItWorks, NotFound
    src/hooks/             useCoinSearch, useContract, useFetchCoin, usePumpClient
    src/api/               HTTP client, WebSocket client, Redux dispatch
    src/store/             Redux Toolkit (slice + store)
    src/types/             Coin, Contract, Trade, Filter, Update types
    src/abis/              Generated contract ABIs (copied from contracts/abis/)
  processes/               Dev orchestrator — spawns anvil, server, listener, web
contracts/
  src/pump/                PumpRand.sol (factory), PumpCoin.sol (token with shielded balances)
  src/dex/                 UniswapV2 fork (Factory, Router, Pair, ERC20, WETH9)
  src/token/               Interfaces (ISRC20, IPumpCoin, SafeSRC20)
  test/                    PumpRand.t.sol, SushiSwap.t.sol
  script/                  PumpRand.s.sol (deployment script)
  abis/                    Generated ABIs organized by chain ID
deploy/                    Production configs (nginx.conf, supervisor.conf)
scripts/                   sync.py — chain data synchronization
```

## Code Style

### Rust (`rustfmt.toml` — requires nightly)

- Granular crate-level imports (`imports_granularity = "Crate"`)
- Max small heuristics, 100-char comment width with wrapping
- Vertical trailing commas, field init shorthand
- Format code in doc comments

### TypeScript/React (`.prettierrc.json` + `eslint.config.js`)

- No semicolons, single quotes, 2-space indent, 80-char print width
- Import sorting: external types → scoped types → local types → external → scoped → local
- ESLint: typescript-eslint recommended + react-hooks + react-refresh
- Tailwind CSS v4 with `@tailwindcss/vite` plugin

### Solidity

- Foundry standard formatting (`sforge fmt`)

## Architecture Notes

- **Server ↔ Listener IPC**: Unix domain socket (`listener.sock` at workspace root). Listener serializes `ListenerUpdate` enums as JSON, server deserializes and broadcasts to WebSocket clients.
- **Web3 stack**: Custom Seismic forks of Alloy (seismic-alloy, seismic-alloy-core) patched via `[patch.crates-io]` in workspace `Cargo.toml`.
- **CORS**: Server allows `http://localhost:5173` (Vite dev server).
- **Production deploy**: Nginx reverse-proxies `/api/` to server on `:3000`, serves static frontend from `/var/www/html`. Supervisord manages server + listener processes.

## Troubleshooting

| Problem                                                                                     | Fix                                                                                                                                                                                                                          |
| ------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `cargo build` fails: "revision 23845ba not found" for seismic-alloy                         | The pinned git rev was force-pushed away. Update revs in `Cargo.toml` `[patch.crates-io]` to current commits from `SeismicSystems/seismic-alloy` and `seismic-alloy-core`. Existing cached binaries in `target/` still work. |
| `sforge build` fails: "Shielded types are not allowed as mapping keys" on `PumpCoin.sol:14` | Requires a newer `ssolc` that supports `saddress` as mapping keys. Current `ssolc` (0.8.31-develop) does not. ABIs are pre-generated in `contracts/abis/`.                                                                   |
| `sforge test` fails with same compiler error                                                | Same root cause as above. Tests cannot run until ssolc is updated.                                                                                                                                                           |
| `bun run contract:abis:copy` fails                                                          | Ensure `.env` is set with correct `VITE_CHAIN_ID`. Run `bun run env:local:anvil` first.                                                                                                                                      |
| Server won't start: "DATABASE_URL must be set"                                              | Create `.env` at workspace root with `DATABASE_URL=postgres://...`. Use `bun run env:local:anvil`.                                                                                                                           |
| Server won't start: "Must set RPC_URL"                                                      | Same — ensure `RPC_URL` is in `.env` and points to a running node.                                                                                                                                                           |
| `diesel migration run` fails                                                                | Ensure PostgreSQL is running and `DATABASE_URL` is correct. Install diesel CLI: `cargo install diesel_cli --no-default-features --features postgres`.                                                                        |
| `bun run rust:fmt` fails                                                                    | Requires nightly toolchain: `rustup toolchain install nightly`.                                                                                                                                                              |
| Listener disconnects / stream ends                                                          | Normal when the blockchain node restarts. Listener exits and supervisord (prod) or manual restart needed.                                                                                                                    |
| `web:build` warns about chunk sizes                                                         | Harmless. Large chunks are from wallet libraries (RainbowKit, WalletConnect).                                                                                                                                                |
