# Safety

Only the newest version gets fixes.

## If you found something

If it could put people at risk, for example a web page or a file that makes the app do something it shouldn't, please don't write the details into a
public issue. Use [Report a vulnerability](https://github.com/nikstil/bowerbird/security) on the Security page if it's offered there. Otherwise open an
issue that only says you found something, without how it works, and we'll find a private way to talk.

## Good to know

- **The program isn't signed**, so Windows warns when you start it for the first time. Only download it from
  [this project's releases](https://github.com/nikstil/bowerbird/releases). They're built by GitHub from the code you see here, and
  `gh attestation verify Bowerbird.exe --repo nikstil/bowerbird` checks that.
- **Updates** are only looked for if you switch that on, and only come from that same page.
- **Web pages** are shown by Microsoft's WebView2, which Windows keeps up to date, each in a process of its own.
- **PDFs** are read in a second process, so a broken file can't take the app down.
