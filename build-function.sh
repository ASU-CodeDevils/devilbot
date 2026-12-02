#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")" && pwd)"
kernel="$(uname)"
arch="$(uname -m)"
linker="musl-gcc"

case "${kernel}" in
    Linux)
        printf 'OS: Linux\nArch: %s\n' "${arch}"
        if ! command -v musl-gcc >/dev/null 2>&1; then
            sudo apt-get update
            sudo apt-get install -y build-essential musl-tools
        fi
        if [ "${arch}" = "aarch64" ]; then
            linker="x86_64-linux-gnu-gcc"
            if ! command -v "${linker}" >/dev/null 2>&1; then
                sudo apt-get update
                sudo apt-get install -y gcc-x86-64-linux-gnu
            fi
            export CC_x86_64_unknown_linux_musl="${linker}"
        fi
        printf 'Linker: %s\n' "${linker}"
        ;;

    Darwin)
        if [ "${arch}" = "x86_64" ]; then
            if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = "1" ]; then
                printf 'OS: macOS Apple Silicon under Rosetta (unsupported; run natively on arm64)\n'
                exit 1
            fi
            linker="x86_64-linux-musl-gcc"
            printf 'OS: macOS Intel\nArch: %s\nLinker: %s\n' "${arch}" "${linker}"
            if ! command -v "${linker}" >/dev/null 2>&1; then
                brew install FiloSottile/musl-cross/musl-cross
            fi
        elif [ "${arch}" = "arm64" ]; then
            linker="x86_64-unknown-linux-gnu-gcc"
            printf 'OS: macOS Apple Silicon\nArch: %s\nLinker: %s\n' "${arch}" "${linker}"
            if ! command -v "${linker}" >/dev/null 2>&1; then
                brew tap messense/macos-cross-toolchains
                brew install x86_64-unknown-linux-gnu
            fi
            export CC_x86_64_unknown_linux_musl="${linker}"
        fi
        ;;

    *)
        printf 'Unsupported system: %s %s\n' "${kernel}" "${arch}" >&2
        exit 1
        ;;
esac

echo "Adding rustup target x86_64-unknown-linux-musl..."
rustup target add x86_64-unknown-linux-musl

echo "Writing resources/.cargo/config.toml..."
mkdir -p "${ROOT_DIR}/resources/.cargo"
cat > "${ROOT_DIR}/resources/.cargo/config.toml" <<EOF
[target.x86_64-unknown-linux-musl]
linker = "${linker}"
EOF

echo "Building Rust Lambda bootstrap binary..."
(
    cd "${ROOT_DIR}/resources"
    cargo build --release --target x86_64-unknown-linux-musl
    mkdir -p target/x86_64-unknown-linux-musl/release/lambda
    cp target/x86_64-unknown-linux-musl/release/bootstrap target/x86_64-unknown-linux-musl/release/lambda/
)

echo "Installing npm dependencies and building CDK app..."
(
    cd "${ROOT_DIR}"
    npm install
    npm run build
)
