# Mandy's voice, as Sunline uses it

From https://github.com/JoJohanse/mandy-total-replace at commit
`afe5953b47b27f98fe01b43fbdb20d5b021283db`, GPL-3.0, by JoJohanse:

- the loader (`source/loader`, here), built unchanged with
  `cargo build --release --target x86_64-pc-windows-gnu`, as `mandy-voice\mandy-voice.dll`;
- its settings, `mod/mandy-voice.ini`, unchanged, as `mandy-voice\mandy-voice.ini`;
- the 48,569 voice files (`audio/`), not in Sunline: the Mods page downloads them from the
  repository at that commit when the player asks, each checked against `checksums.sha256`
  (whose own SHA-256 is eff0139d…41e6).

`vicerpf.exe` (archive tool, MIT, by Ethan Aldrich) is built from https://github.com/0x000NULL/vicerpf
at commit `3fcd7f93028d3e6df10d2445b91c16e20fc8c748` with
`cargo build --release --target x86_64-pc-windows-gnu --bin vicerpf` after `vicerpf-no-webview.patch` and `vicerpf-arabic-trailer.patch`
(its gui window is left out on Windows, so it needs no WebView2Loader.dll; Sunline uses only the command line). The second lets
through the story000.rpf that the Arabic translation (enma/gta6-arabic) rewrites: its TOC's trailer, the digests
the game never reads, is one row short there, and vicerpf refused to rewrite it ("the trailer rows run past
their section"), so Mandy's voice could not be prepared on a translated game. It makes the story archives
with the voice in them (`mod pack`) into `mandy-voice\rpf\`; the game folder is not changed: at Play
the loader goes into the engine's mods folder with `rpf` linked beside it, and reads them from there.

The model swap the voice mod ships (`mandy-love.asi`) is not used: Protagonist Swap gives the look.
