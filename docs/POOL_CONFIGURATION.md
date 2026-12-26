# Pool configuration

The default Z0 route uses the official pool website to discover its QPoW lane. Use a registered official account for that route.

For an independent operator offering the Z0 QUIC protocol, enter the operator's discovery URL and its issued account. A solo URL can include a path. The miner requests `/api/config` under that path. An explicit QUIC address requires the operator's own certificate pin, token and account.

```sh
./z0-miner --pool-site https://POOL_SITE/solo/WORKER_ID --account WORKER_ID.rig1
./z0-miner --pool HOST:PORT --pool-cert-sha256 OPERATOR_PIN --token-file /path/to/operator-token --account WORKER_ID.rig1
```

On Windows, run `.\z0-miner.exe` with the same arguments. In HiveOS, put the discovery URL in **Pool URL**, the operator-issued account in **Wallet and worker template**, and leave **Pass** empty for QUIC discovery.

For a Stratum operator, the scheme identifies plaintext TCP (`stratum+tcp`) or TLS (`stratum+ssl`). Use these schemes for operators offering the QPoW JSON-line login, job and submit protocol. Bare host:port selects QUIC. The miner uses the selected endpoint for the entire user session and checks the server certificate on TLS connections. Only enter a pool-issued worker ID and that pool’s mining password. TCP sends both as plaintext.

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

Use the worker ID issued by the selected pool. A share acknowledgment confirms a submission. Check the pool's worker dashboard for credited work. The 2% mainnet fee uses a separate developer login on the selected pool, transport and port. For supported routes, the miner registers the developer payout with that operator and checks the worker ID through its lookup API. The miner resumes your account if it cannot verify the mapping or connect the developer session. Failed connection time earns no developer time. Your pool password stays on your user session. Aria solo discovers the developer’s lane through a separate worker-specific URL. Direct connections without a verified registration service continue mining for your account.
