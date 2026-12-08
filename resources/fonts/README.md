# Certificate fonts

Embedded into PDF certificates (`src/support/certificate_pdf.rs`) so learner names in any
common script render instead of `?`.

| File | Source | Licence |
| --- | --- | --- |
| `NotoSans-Bold.ttf` | Noto Sans (google/fonts `ofl/notosans`), static wght=700 instance, hinting removed | SIL OFL 1.1 — `NotoSans-OFL.txt` |
| `NotoSansSC-Bold-subset.ttf` | Noto Sans SC (google/fonts `ofl/notosanssc`), wght=700, subset to GB2312 + kana + CJK punctuation | SIL OFL 1.1 — `NotoSansSC-OFL.txt` |

Regenerate with fontTools: `fonttools varLib.instancer` then `pyftsubset --no-hinting`.
