# Pool configuration

## Choose a pool

Use one row for your rig. Select **Z0 QPoW** on the operator’s site. A pool may offer other Z0 algorithms with different ports. For discovery URLs beginning with `https://`, the miner reads the QPoW connection details from the pool and connects over QUIC (UDP). For a `stratum+tcp://` URL, include the port shown.

| Pool | Recommended main connection (HiveOS **Pool URL**) | Wallet or account | HiveOS **Pass** |
| --- | --- | --- | --- |
| Official Z0 | `https://pool.z0.network` | Register your Z0 payout address with the official pool. Use its worker ID, or enter the full Z0 payout address for registration. | Leave empty |
| miners.science | `https://miners.science/z0` (PPLNS) | Use your long Z0 payout address for pool registration, or the matching short address issued by the pool. | Leave empty |
| AriaPool | `https://z0.ariabrain.com` (PPLNS) | Register your payout address with Aria and use its worker ID, or supply your full address for registration on this site. | Leave empty |
| InnovPool | `https://z0.innovpool.com` (PPLNS) | Register your payout address with InnovPool and use its worker ID, or supply your full address for registration on this site. | Leave empty |
| Rabid Pool | `stratum+tcp://z0.rabidmining.com:23335` (GPU) | Register your Z0 payout address with Rabid. Enter the **Rabid-issued worker ID** as the wallet value. | `x` |
| HimPool | `stratum+tcp://eu.himpool.com:1582` (proportional, EU) | Use the short Z0 payout address corresponding to your wallet. Confirm that your wallet reports this short address as registered and payable on Z0 mainnet before relying on payouts. | `x` |

PPLNS pays according to recent shares when the pool finds a block. For a first setup, keep the listed payout mode and let the pool assign share difficulty. A larger difficulty can mean a longer wait between accepted shares. Confirm credited work on the selected operator’s dashboard. Pool fees, payout minimums and region availability are set by the operator.

### Enter the settings in HiveOS

1. In your flight sheet, choose **Custom** and open **Setup Miner Config**. Set **Miner name** to `megaminer-z0` and use the HiveOS archive URL for the installed release.
2. Set the flight-sheet wallet to the address or ID required by your pool. Set **Wallet and worker template** to `%WAL%.%WORKER_NAME%`. HiveOS replaces both placeholders. Use a short worker name such as `rig1` and append it only once.
3. Paste the exact **Pool URL** from the table. Leave **Hash algorithm** unselected, enter the listed **Pass**, and set **Extra config arguments** to `--algorithm Z0`.
4. Apply the flight sheet. Look for a pool job followed by an **ACCEPTED user** entry. Check the same wallet and worker on the pool dashboard. Account-wide counters and rolling time windows can update later than the miner.

### Standalone examples

On Linux, open the extracted folder and run `export LD_LIBRARY_PATH="$PWD/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"` before using the executable directly. The supplied `start-miner.sh` handles this for the default account launcher. Windows loads the bundled DLLs from the extracted folder.

Replace the address with your full Z0 payout address. The registration request goes to the selected operator. The same flags work with `.\z0-miner.exe` on Windows.

```sh
./z0-miner --pool-site https://miners.science/z0 --address YOUR_FULL_Z0_ADDRESS --rig rig1
```

For HimPool, use the short address with the worker name and its QPoW port:

```sh
./z0-miner --pool stratum+tcp://eu.himpool.com:1582 --account YOUR_SHORT_Z0_ADDRESS.rig1 --password x
```

### Troubleshooting

- **Connected but no jobs:** Check the full URL, port and selected coin. Discovery needs HTTPS access and outbound UDP to the advertised QPoW lane. The two plaintext Stratum examples need outbound TCP to their listed ports.
- **Login declined:** Check the account format in the table. Rabid issues its own worker ID. A worker ID issued by a different operator can refer to a different account. Use the pool mining password in **Pass**; keep account passwords and wallet keys private.
- **Unexpected pool job algorithm on HimPool:** Check that the installed release supports the `qpow-poseidon2` job format and that the port belongs to Z0 QPoW.
- **Accepted shares but no balance:** Check registration, wallet, worker, payout mode and the operator’s crediting window. An accepted share records work; payment depends on the pool’s rules.

## Connection options


The default Z0 route uses the official pool website to discover its QPoW lane. Use a registered official account for that route.

For an independent operator offering the Z0 QUIC protocol, enter the operator's discovery URL and its issued account. A solo URL can include a path. The miner requests `/api/config` under that path. An explicit QUIC address requires the operator's own certificate pin, token and account.

```sh
./z0-miner --pool-site https://POOL_SITE/solo/WORKER_ID --account WORKER_ID.rig1
./z0-miner --pool HOST:PORT --pool-cert-sha256 OPERATOR_PIN --token-file /path/to/operator-token --account WORKER_ID.rig1
```

On Windows, run `.\z0-miner.exe` with the same arguments. In HiveOS, put the discovery URL in **Pool URL**, the operator-issued account in **Wallet and worker template**, and leave **Pass** empty for QUIC discovery.

For a Stratum operator, the scheme identifies plaintext TCP (`stratum+tcp`) or TLS (`stratum+ssl`). Use these schemes for operators offering the QPoW JSON-line login, job and submit protocol. Bare host:port selects QUIC. The miner uses the selected endpoint for the entire user session and checks the server certificate on TLS connections. Enter the account format and mining password required by the selected operator. TCP sends both as plaintext.

| HiveOS field | Rabid GPU value |
| --- | --- |
| Miner name | `megaminer-z0` |
| Pool URL | `stratum+tcp://z0.rabidmining.com:23335` |
| Wallet and worker template | `YOUR_RABID_WORKER_ID.rig1` |
| Pass | `x` |
| Extra config arguments | `--algorithm Z0` |

Linux example:

```sh
./z0-miner --pool stratum+tcp://z0.rabidmining.com:23335 --account YOUR_RABID_WORKER_ID.rig1 --password x
```

Windows example:

```powershell
.\z0-miner.exe --pool stratum+tcp://z0.rabidmining.com:23335 --account YOUR_RABID_WORKER_ID.rig1 --password x
```

Use the worker ID issued by the selected pool. A share acknowledgment confirms a submission. Check the pool's worker dashboard for credited work. The 2% mainnet fee uses a separate developer login on the selected pool, transport and port. For supported routes, the miner registers the developer payout with that operator and checks the worker ID through its lookup API. The miner resumes your account if it cannot verify the mapping or connect the developer session. Failed connection time earns no developer time. Your pool password stays on your user session. Aria solo discovers the developer’s lane through a separate worker-specific URL. On HimPool, user mining continues throughout the session because the miner has no verified developer registration service for that endpoint. Direct connections without a verified registration service use the same fallback.
