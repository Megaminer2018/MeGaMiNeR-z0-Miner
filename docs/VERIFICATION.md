# Verify a release download

To verify a single download, use its matching SHA-256 file as described in the [installation guide](INSTALLATION.md). To verify the full release, download all four archives, their matching `.sha256` files, `release-manifest.json` and `SHA256SUMS` from the same build. Use the source commit supplied independently by the release maintainer. Verify that the release tag resolves to that commit in a clean clone. An annotated tag must be peeled to its commit.

```sh
git fetch origin tag v4.0.1
git rev-parse 'v4.0.1^{commit}'
```

In the checkout, set `COMMIT` to that independently confirmed full hash. Put the downloaded files in a directory named `candidate`. With GitHub CLI installed, run:

```sh
repo=Megaminer2018/MeGaMiNeR-z0-Miner
python3 scripts/release-manifest.py verify candidate 4.0.1 "$COMMIT"
for file in candidate/*; do
  gh attestation verify "$file" --repo "$repo" \
    --signer-workflow "$repo/.github/workflows/release-candidate.yml" \
    --source-digest "$COMMIT" --source-ref refs/heads/main --deny-self-hosted-runners || exit 1
done
```

The manifest checks the complete file list, sizes and SHA-256 values. The attestations identify the build source and workflow. Independent rebuilds can produce different bytes. If either check fails, keep the existing installation and download a verified candidate.
