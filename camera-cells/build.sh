#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p build
clang++ -std=c++17 -O2 -Wall -Wextra -Werror -fsanitize=address,undefined camera_cells.cpp test.cpp -o build/test_camera_cells
./build/test_camera_cells
: "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to installed NDK}"
cc="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang++"
"$cc" -std=c++17 -O2 -fno-exceptions -fno-rtti -fvisibility=hidden -fPIC -shared -Wl,--no-undefined,-z,max-page-size=16384,-soname,libzs_camera_cells.so camera_cells.cpp -o build/libzs_camera_cells.so
readelf -h build/libzs_camera_cells.so
sha256sum build/libzs_camera_cells.so
