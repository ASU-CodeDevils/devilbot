#!/usr/bin/env bash
set -euo pipefail

rm -rf .cargo resources/.cargo node_modules cdk.out
(cd resources && cargo clean)