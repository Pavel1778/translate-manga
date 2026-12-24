"""Offline zh -> en -> ru translation through Argos CTranslate2 packages.

Why not `argostranslate.translate`: that path pulls stanza for sentence splitting and
stanza loads an old pickle checkpoint that torch >= 2.6 refuses to read with its new
`weights_only=True` default. Loosening that default would mean executing pickle from a
model file, so this module talks to the CTranslate2 models directly instead: no pickle,
no stanza, no torch.

Quality: this is offline machine translation over a pivot language (zh->en->ru).
It is a **draft**, not a substitute for the LLM translations, and every caller must label
it as such (`provider=argos`, `quality=draft`).
"""
import os
import sentencepiece as spm

DEFAULT_DIR = os.path.expanduser("~/.local/share/argos-translate/packages")
PAIRS = ("translate-zh_en", "translate-en_ru")


def find_packages(packages_dir=None):
    """Locate the zh->en and en->ru package directories, newest version wins."""
    base = packages_dir or DEFAULT_DIR
    found = {}
    for prefix in PAIRS:
        candidates = sorted(path for path in os.listdir(base) if path.startswith(prefix)) \
            if os.path.isdir(base) else []
        if candidates:
            found[prefix] = os.path.join(base, candidates[-1])
    return found


class _Model:
    """One CTranslate2 model with its sentencepiece processor."""

    def __init__(self, directory, beam=2, max_decoding_length=128):
        import ctranslate2
        self.sp = spm.SentencePieceProcessor(model_file=os.path.join(directory, "sentencepiece.model"))
        self.engine = ctranslate2.Translator(os.path.join(directory, "model"),
                                             device="cpu", compute_type="int8")
        self.beam = beam
        self.max_decoding_length = max_decoding_length

    def __call__(self, text):
        tokens = self.sp.encode(text, out_type=str)
        result = self.engine.translate_batch([tokens], beam_size=self.beam,
                                             max_decoding_length=self.max_decoding_length)
        return self.sp.decode(result[0].hypotheses[0])


class OfflineMT:
    """Draft translator. `translate()` returns "" when the models are not installed."""

    def __init__(self, packages_dir=None, beam=2):
        self.packages_dir = packages_dir
        self.beam = beam
        self._models = None
        self._cache = {}
        self.load_error = None

    def available(self):
        return len(find_packages(self.packages_dir)) == len(PAIRS)

    def _load(self):
        if self._models is not None:
            return self._models
        found = find_packages(self.packages_dir)
        if len(found) != len(PAIRS):
            self.load_error = "argos packages are not installed"
            self._models = False
            return False
        try:
            self._models = (_Model(found["translate-zh_en"], self.beam),
                            _Model(found["translate-en_ru"], self.beam))
        except Exception as exc:                      # missing ctranslate2, broken model, ...
            self.load_error = f"{type(exc).__name__}: {exc}"
            self._models = False
        return self._models

    def translate(self, text):
        text = (text or "").strip()
        if not text:
            return ""
        if text in self._cache:
            return self._cache[text]
        models = self._load()
        if not models:
            return ""
        zh_en, en_ru = models
        try:
            english = zh_en(text)
            russian = en_ru(english)
        except Exception as exc:                      # never let one line kill a chapter
            self.load_error = f"{type(exc).__name__}: {exc}"
            return ""
        self._cache[text] = russian
        return russian

    def translate_batch(self, texts):
        return [self.translate(text) for text in texts]
