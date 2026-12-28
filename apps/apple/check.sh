#!/bin/sh
# Formatting, a build for each kind of device, and the tests. They run on the
# simulator named in CANAPP_SIMULATOR (its UDID), or on the first iPhone there is.
set -eu
cd "$(dirname "$0")"

xcrun swift-format lint --strict --recursive Canapp Tests

canapp() {
  xcodebuild "$@" -quiet -scheme Canapp ARCHS=arm64 CODE_SIGNING_ALLOWED=NO
}
canapp build -destination 'generic/platform=tvOS Simulator' -derivedDataPath build/tv
simulator=${CANAPP_SIMULATOR:-$(xcrun simctl list devices available | sed -nE '/iPhone/s/.*\(([0-9A-F-]{36})\).*/\1/p' | head -1)}
canapp test -destination "id=$simulator" -derivedDataPath build
