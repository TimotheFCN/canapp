# Canapp for Android

One app for Android TV, Google TV, phones and tablets, from Android 8. Kotlin,
Compose and Media3, with a client generated from `packages/api`.

You need JDK 21 and the Android SDK, with `ANDROID_HOME` set. From this folder:

```sh
./gradlew installDebug      # on the connected device or emulator
./gradlew ktfmtFormat
./gradlew assembleRelease   # not signed
```

`pnpm check:android`, from the root, runs the checks and tests.

To try it with pretend channels and films, start `pnpm dev`, then
`adb reverse tcp:5180 tcp:5180`, and give the app the address `127.0.0.1:5180`.

[How it looks and behaves](../../docs/web-app.md)
