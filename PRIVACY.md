# Privacy

Bowerbird has no account, collects no statistics and shows no ads of its own.

## What is kept, and where

Everything the app keeps is in a `data` folder beside the program:

- your settings, tiles, trophies, timers and boards,
- older versions of notes you changed, so every change can be undone,
- small copies of pictures, and the words read from your PDFs and pictures so the search finds them,
- in `data/web`, what websites you use inside the app keep, including sign-ins,
- `crash.log`, if the app has ever stopped unexpectedly.

Your notes stay in their own folder.

## What it connects to

By itself:

- **easylist.to**, once a week, for the lists of ads and trackers to block. Settings > Websites turns this off.
- **The project's release page**, at the start, only if you switch on "Tell me about new versions".

When you use it:

- **Websites** you open, search or play from, as in any browser. Pages are drawn by Microsoft's WebView2, which checks addresses with
  Microsoft SmartScreen.
- **The site of a web address you paste into a note**, for the name of that page.
- **Google**, when you ask for an answer card (your question) or translate a piece of the screen (the words in it).
- **Your own network**, for Send to phone: one file is offered at an address with a long random part, only while its code is on the screen, and only
  to devices on the home network.

## What stays on your computer

Reading words in pictures and PDFs, and voice commands, are done by Windows itself. Voice commands listen only after you press the key, for a few
seconds, and only for a list of phrases. Nothing is recorded or kept.

Signing in with your Firefox accounts copies cookies from Firefox into the app's own `data/web` folder, only for the sites you choose.

## Removing it

Delete the program and its `data` folder. If you installed it, remove it from Windows' list of apps first.
