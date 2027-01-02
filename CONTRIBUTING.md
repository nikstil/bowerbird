# Helping with Bowerbird

Thank you for wanting to. Problems, ideas and code are all welcome.

## Problems and ideas

[Open an issue](https://github.com/nikstil/bowerbird/issues/new/choose). Look first whether somebody else has already written about it. For a
problem, the most useful thing is how to see it again.

## Code

1. For anything larger than a fix, open an issue first, so nobody works on something that won't fit.
2. Set up what [Building it](README.md#building-it) lists, then read [DEV.md](DEV.md): it says what each file is for and which rules keep the app fast.
3. Before you send it:

   ```powershell
   cargo fmt
   cargo test
   bash tests/public/run.sh
   ```

   The last one plays the app without a window on made-up notes and leaves pictures in `target/public`.

## What fits, and what doesn't

- **It stays fast.** Nothing is drawn while nothing moves, and nothing slow happens while you wait for the next picture. Long work goes to the side.
- **Your files are yours.** Every change to a note can be undone, files of yours are never overwritten, and notes stay plain Markdown that other programs read.
- **It keeps to itself.** No account, no statistics, nothing sent anywhere that [PRIVACY.md](PRIVACY.md) doesn't list. If that has to change, the list changes with it.
- **Everything works with keyboard, mouse and controller.**
- **No gimmicks.** Nothing that moves only to be noticed.
- **Words are plain.** Say what happens, the way you'd say it to a friend.

What you send in is under the same [MIT licence](LICENSE) as the rest.
