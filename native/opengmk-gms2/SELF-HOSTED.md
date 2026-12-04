# ZERO Native: dedicated self-hosted runner

Both native preflight and diagnostic APK workflows now require the repository runner labels `self-hosted, linux, x64, zero-native`. No hosted-runner fallback is configured.

## Host requirements

A dedicated Ubuntu 24.04 x86-64 VM (local or cloud), preferably 4+ vCPU, 16 GiB RAM and 80 GiB free disk. These are recommendations, not validated minima. The host must stay online while jobs run. No physical GPU is needed for the existing software Vulkan CI checks. A physical Android device is still needed for real GPU tests.

GitHub does not bill compute minutes for standard self-hosted runners, but the cloud VM provider may bill compute, storage, or traffic. Do not expose the runner publicly or use a shared/untrusted host.

## Configure a clean machine

Run the following on the dedicated VM as a normal user with sudo access:

```bash
sudo apt-get update
sudo apt-get install -y build-essential curl git ca-certificates unzip zip python3 python3-venv pkg-config openjdk-17-jdk gcc-aarch64-linux-gnu qemu-user mesa-vulkan-drivers libvulkan1 gh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
source "$HOME/.cargo/env"
rustup toolchain install 1.99.0 --profile minimal
cargo --version
```

In the private repository, open Settings > Actions > Runners > New self-hosted runner, choose Linux and x64. Use the download and checksum commands shown by GitHub. When running its config command, append `--labels zero-native`. Keep the one-time registration token private. Run `./run.sh` to start the listener. For persistent operation, follow GitHub's service installation instructions after checking PATH includes Cargo and the account has appropriate noninteractive sudo permissions for the existing package-install steps. Run only trusted branch code; the existing CI requires sudo, so isolate the machine from personal files and credentials.

The Android setup action installs SDK tooling; the workflows install their pinned SDK/NDK packages. Ensure enough free disk space and internet access. The private reference audit uses the existing reference download and temporary work directories; never publish imported game data.

Once the runner is online, a push changing native sources triggers preflight, while a change to the probe triggers the APK workflow. An APK remains a diagnostic probe, not a playable port. Until the runner is online, jobs cannot execute.

Docs: https://docs.github.com/en/actions/how-tos/manage-runners/self-hosted-runners/add-runners
