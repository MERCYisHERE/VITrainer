Drop VISE menu language packs named <lang>.json into this folder.
In the VISE menu, use Settings > Reload Locale Files, then select your language.
Arabic (ar.json) uses logical UTF-8 text. The Windows menu uses system ICU for
joining and bidirectional display. Keep numbers, model names and hashes in reading order.
Without system ICU (for example on older Wine) or when built without the Windows SDK
icu.h header, text stays in logical order. Letters may appear disconnected or reversed.
Regional packs such as ar-SA.json, ar-EG.json and ar-AE.json remain separate choices.
