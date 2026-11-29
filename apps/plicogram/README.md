# Plicogram

A Plico desktop client for Telegram. Sign in with an existing account, browse and filter loaded chats, load message history, and send text. TDLib handles the session and local cache.

## Preview

From the workspace root:

```sh
cargo run --locked -p plicogram -- --demo
```

Demo conversations and messages stay in memory. The demo does not require TDLib or Telegram credentials.

## Connect a Telegram account

1. Get the application API ID and API hash from [Telegram's API development tools](https://my.telegram.org).
2. Download the TDLib 1.8.61 archive for your OS and architecture from the [tdlib-rs release](https://github.com/FedericoBruzzone/tdlib-rs/releases/tag/v1.4.0), or build TDLib using [upstream instructions](https://github.com/tdlib/td#building). Extract the native library and keep its dependencies available to the system loader.
3. Run Plicogram with the path to the library.

   ```sh
   cargo run --locked -p plicogram -- --tdlib /path/to/tdlib/lib/libtdjson.so
   ```

   Use `libtdjson.dylib` on macOS or `tdjson.dll` on Windows. The app also checks next to its executable, then the system loader on Linux and macOS. The Linux prebuilt library needs OpenSSL and the LLVM C++ runtime, ABI library and unwinder. Use your distribution's packages if the loader reports a missing dependency.

4. Enter the API credentials, phone number and code. Enter the two-step verification password or email code if Telegram requests it.

The app saves manually entered API credentials in its platform configuration directory. You can also supply `PLICOGRAM_API_ID` and `PLICOGRAM_API_HASH` as environment variables. TDLib stores its session and message cache in the platform app data directory. Treat that directory as private.

The client currently handles text messaging for an existing Telegram account. Other message types appear as a caption or placeholder. Account registration, media downloads, voice and video calls are outside this version.
