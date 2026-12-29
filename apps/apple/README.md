# Canapp for Apple devices

One app for iPhone, iPad and Apple TV, from iOS 26 and tvOS 26. Swift, SwiftUI and
AVPlayer, without other libraries, with a client generated from `packages/api`.

You need Xcode 27. Open `Canapp.xcodeproj` and run it on a simulator, or, from this
folder:

```sh
xcodebuild -scheme Canapp -destination 'generic/platform=iOS Simulator' \
  ARCHS=arm64 CODE_SIGNING_ALLOWED=NO -derivedDataPath build build
xcrun swift-format format -i -r Canapp Tests
```

`pnpm check:apple`, from the root, checks the formatting, builds for Apple TV, and
runs the tests on an iPhone simulator, or on the one whose UDID is in
`CANAPP_SIMULATOR`.

To try it with pretend channels and films, start `pnpm dev`, and give the app the
address `127.0.0.1:5180`. A simulator shares the network of the Mac.

The ID of the app and the team that signs it are in `Config/Canapp.xcconfig`. A real
device needs both.

- `App/`: who is signed in, and moving between pages
- `Pages/`, `UI/`: what is shown
- `Player/`: `Theatre` is what is on, `Playback` one title, `Reel` one stream
- `Data/`, `API/`: what the server says, and in which words. `Downloads` is what is on
  the device, `Courier` has the system bring it

[How it looks and behaves](../../docs/web-app.md) ·
[How it plays](../../docs/streaming.md#how-a-stream-reaches-the-apple-apps) ·
[How it downloads](../../docs/streaming.md#downloads)
