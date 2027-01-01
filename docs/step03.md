# Windows and Linux save exchange

Run `cargo test --locked --test exchange -- --nocapture` for the local check. It uses the seed 4 campaign from Step 01, saves after 26 hours during the closure and includes an order at H35. Frames 0 through 72 contain the full canonical JSON state before play and after each hour.

The native build jobs set `KESTREL_EXCHANGE=export` and upload `target/exchange/save.json` and `trace.json` as a separate Replay artifact per OS. Two new jobs check out the same commit, download only the other system's artifact into that directory, and set `KESTREL_EXCHANGE=verify`. Run the same command with that environment variable to verify a manually downloaded foreign artifact.

Verification rejects the wrong producer, unexpected commands or an invalid save. It independently simulates the trace from the seed, checks the encoded state at each hour and compares the resumed game to that uninterrupted run through H72. The test also edits the score in an otherwise valid save and requires the loader to reject it. This checks consistency with the recorded orders. It cannot authenticate the origin of a save.

Both exchange jobs passed in [run 53155082444](https://github.com/undht/WorldWideWar/actions/runs/53155082444) at 6f798f5. A local pass alone only covers one operating system.
