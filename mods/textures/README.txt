VISE Runtime Textures (mods/textures/)
=========================================
Drop .dgtex texture files built with scripts/stream-texture/stream_texture.py here (subfolders are scanned).
plugins/vise-textures.asi serves them through the game's DirectStorage texture-pool reads without changing any game file.

Workflow:
  stream_texture.py slots <model.zdr>                         list shader 0 texture slots
  stream_texture.py find --game <game> --key <hex>            find the pool holding a stock key
  stream_texture.py add --pool <pool.ttpf> --template <key> --png tex.png --name my_tex --out mods/textures/my_tex.dgtex
  stream_texture.py slot <model.zdr> --slot DiffuseTex --texture my_tex

See docs/custom-textures.md. Remove .dgtex files to undo; do not run texswap.asi alongside vise-textures.asi.
