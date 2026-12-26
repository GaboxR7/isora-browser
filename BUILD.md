# Build and test

How Isora is made, for its owner and for those with the owner's permission: see [LICENSE](LICENSE).

On Windows 11 x86-64 you need:

- [Blood v0.0.21](https://github.com/anomalyco/blood/releases/tag/v0.0.21), with its `bin` on `PATH`, and its source archive unpacked (it brings the `ui` packages).
- LLVM (`winget install LLVM.LLVM`), with its `bin` on `PATH`.
- Visual Studio 2022 Build Tools with the C++ workload and the Windows SDK.
- Rust (`winget install Rustlang.Rustup`).

`tools\build.ps1` copies the sources to a short folder, builds the Rust part and runs a `blood` command there. Change the two folders for yours:

```powershell
powershell -ExecutionPolicy Bypass -File tools\build.ps1 -BloodSource C:\blood-0.0.21 -WorkDir C:\bw build motor.main --release --opt 3 -o C:\bw\motor.exe
```

Then this makes `bin\ISORA.exe`, with its icon, and copies `ISORA.celda.exe` next to it (make the `bin` folder first):

```powershell
powershell -ExecutionPolicy Bypass -File tools\save.ps1 -Built C:\bw\motor.exe
```

## Tests

```powershell
powershell -ExecutionPolicy Bypass -File tools\build.ps1 -BloodSource C:\blood-0.0.21 -WorkDir C:\bw test engine/css engine/dom engine/html engine/page apps/browser apps/motor --all-reaching
```

The Rust ones run from `bridge` with `cargo build --release --bin celda` and then `cargo test --release --lib`.

## Android

An early version, not tried on a telephone yet: Android 9 or later, 64 bits. It needs the NDK r30, the build tools 36.1, the platform of API 36, a JDK 21 and Node.js; `android\build.ps1` says in its first lines how to point to them. You sign it with your own key:

```powershell
keytool -genkeypair -keystore isora.jks -alias isora -keyalg RSA -keysize 4096 -validity 10950
powershell -ExecutionPolicy Bypass -File android\build.ps1 -Key isora.jks -Pass password.txt -Out Isora.apk
```

`apps/movil` is the engine for the telephone, in Blood. The window, in `android/src`, is in Java, because Android only lets its web view be used from there. No Gradle and no other libraries.

## Where things are

- `apps/motor`: the browser, in Blood: window, bar, menus, tabs and pages.
- `engine`: Isora's own engine, in Blood: DOM, CSS, layout.
- `bridge`: the Rust part: the checked calls that Blood makes to WebView2, the closed process (`cell.rs`, `bin/celda.rs`), downloads, settings, texts (`words.rs`).
- `apps/movil` and `android`: the version for Android.
- `apps/browser`: the first version, kept for its tests.
