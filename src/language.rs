//! Which language the subtitles are in: the game's, or the one that is chosen
//! in the settings. English is all there; any other has a folder of its own
//! next to it, and what isn't in there stays in English.

use std::path::Path;

use crate::clips::{Library, joaat};
use crate::menu::Texts;
use crate::talk::Talk;

/// What the setting can be, the way the file has it, and what the menu calls it.
pub const CHOICES: [(&str, &std::ffi::CStr); 7] = [
    ("auto", c"Same as the game"),
    ("en", c"English"),
    ("es", c"Spanish"),
    ("ru", c"Russian"),
    ("fr", c"French"),
    ("pt", c"Portuguese"),
    ("it", c"Italian"),
];
pub const ENGLISH: &str = "en";

/// The languages of the game, in the order that the studio's older games number
/// them in.
const OF_THE_GAME: [&str; 13] =
    ["en", "fr", "de", "it", "es", "pt", "pl", "ru", "ko", "zh-hant", "ja", "es-419", "zh-hans"];
/// Other names that they may go by.
const ALSO: [(&str, &[&str]); 6] = [
    ("en", &["en-us", "en-gb", "american"]),
    ("es", &["es-es"]),
    ("es-419", &["es-mx", "mx", "mex"]),
    ("pt", &["pt-br", "br"]),
    ("zh-hant", &["zh-tw", "cht"]),
    ("zh-hans", &["zh", "zh-cn", "chs"]),
];

/// What the game's native GET_CURRENT_LANGUAGE says: the hash of a short name
/// like "ru". (NativeQuit by 0xAuro found that out. Should it be a number like
/// in the older games, that counts too.)
pub fn of_the_game(answer: u32) -> Option<&'static str> {
    let by_name = |name: &str| joaat(name) == answer;
    let also =
        || ALSO.into_iter().find(|(_, names)| names.iter().any(|name| by_name(name))).map(|(language, _)| language);
    let numbered = || OF_THE_GAME.get(answer as usize).copied();
    OF_THE_GAME.into_iter().find(|name| by_name(name)).or_else(also).or_else(numbered)
}

/// The language of a name like "es-MX", as far as the game has it. It goes by
/// that name itself when it starts.
pub fn of_a_locale(name: &str) -> &'static str {
    let name = name.to_ascii_lowercase().replace('_', "-");
    let (language, place) = name.split_once('-').unwrap_or((&name, ""));
    match language {
        "es" if !matches!(place, "" | "es") => "es-419",
        "zh" if ["hant", "tw", "hk", "mo"].iter().any(|p| place.contains(p)) => "zh-hant",
        "zh" => "zh-hans",
        _ => OF_THE_GAME.into_iter().find(|&l| l == language).unwrap_or(ENGLISH),
    }
}

/// What to say when the game's own subtitles are off or only on for missions,
/// short enough for VISE's notes. The game calls the right choice On in English,
/// and Yes in the others.
pub fn subtitles_are_off(language: &str) -> [&'static str; 2] {
    match language.split('-').next() {
        Some("es") => {
            ["Subtitles Plus: los subtítulos del juego no están en Sí.", "Ponlos en Sí en los ajustes del juego."]
        }
        Some("fr") => {
            ["Subtitles Plus : sous-titres du jeu pas réglés sur Oui.", "Mettez-les sur Oui dans les réglages du jeu."]
        }
        Some("it") => {
            ["Subtitles Plus: i sottotitoli del gioco non sono su Sì.", "Mettili su Sì nelle impostazioni del gioco."]
        }
        Some("pt") => [
            "Subtitles Plus: as legendas do jogo não estão ativas.",
            "Ative todas as legendas nas configurações do jogo.",
        ],
        Some("ru") => ["Subtitles Plus: субтитры в игре включены не всегда.", "Выберите «Да» в настройках игры."],
        _ => ["Subtitles Plus: the game's subtitles aren't fully on.", "Set Subtitles to On in the game's settings."],
    }
}

/// What to say at the start.
pub fn it_runs(language: &str, version: &str) -> String {
    match language.split('-').next() {
        Some("es") => format!("Subtitles Plus {version} está activo. Ajustes: F4"),
        Some("fr") => format!("Subtitles Plus {version} est actif. Réglages : F4"),
        Some("it") => format!("Subtitles Plus {version} è attivo. Impostazioni: F4"),
        Some("pt") => format!("Subtitles Plus {version} está ativo. Ajustes: F4"),
        Some("ru") => format!("Subtitles Plus {version} работает. Настройки: F4"),
        _ => format!("Subtitles Plus {version} is running. Settings: F4"),
    }
}

/// What to say when there's a newer version.
pub fn there_is_a_new_one(language: &str, version: &str) -> String {
    match language.split('-').next() {
        Some("es") => format!("Ya salió Subtitles Plus {version}. Está en GitHub."),
        Some("fr") => format!("Subtitles Plus {version} est sorti. Voir GitHub."),
        Some("it") => format!("È uscito Subtitles Plus {version}. È su GitHub."),
        Some("pt") => format!("Saiu o Subtitles Plus {version}. Está no GitHub."),
        Some("ru") => format!("Вышла Subtitles Plus {version}. Она на GitHub."),
        _ => format!("Subtitles Plus {version} is out. Get it on GitHub."),
    }
}

/// What the subtitles say, in one language.
pub struct Words {
    pub library: Library,
    pub talk: Talk,
    /// The names that we give people ourselves, and what to show for them.
    names: Vec<(String, String)>,
    /// Our settings.
    pub menu: Texts,
}

impl Words {
    pub fn english(library: Library, talk: Talk) -> Self {
        Self { library, talk, names: Vec::new(), menu: Texts::default() }
    }

    /// The folder for a language, `None` if there is none. "es-419" makes do
    /// with "es".
    pub fn folder(dir: &Path, language: &str) -> Option<std::path::PathBuf> {
        let near = language.split('-').next().unwrap_or(language);
        [language, near].map(|name| dir.join(name)).into_iter().find(|folder| folder.is_dir())
    }

    /// These, with what a folder has put in the place of the English, and what
    /// is to be said about its files. One that is wrong counts as missing.
    pub fn translated(&self, folder: &Path) -> (Self, Vec<String>) {
        let mut notes = Vec::new();
        let mut read = |file: &str| match std::fs::read(folder.join(file)) {
            Ok(bytes) => String::from_utf8(bytes).map_err(|_| notes.push(format!("{file} isn't saved as UTF-8"))).ok(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                notes.push(format!("there is no {file} yet"));
                None
            }
            Err(e) => {
                notes.push(format!("{file}: {e}"));
                None
            }
        };
        let texts = ["subtitles.txt", "tv.txt", "street.txt", "police.txt", "names.txt", "menu.txt"].map(&mut read);
        let [radio, videos, street, police, names, menu] = texts;
        let mut library = self.library.clone();
        let mut talk = self.talk.clone();
        let mut wrong = Vec::new();
        if let Some(text) = radio {
            wrong.push(library.translate(&text, false));
        }
        if let Some(text) = videos {
            wrong.push(library.translate(&text, true));
        }
        if let Some(text) = street {
            wrong.push(talk.street.translate("street", &text));
        }
        if let Some(text) = police {
            wrong.push(talk.police.translate("police", &text));
        }
        notes.extend(wrong.into_iter().filter_map(Result::err).map(|e| e.to_string()));
        // Whoever reads Spanish needs no translation, and the file has the very words.
        if folder.file_name().is_some_and(|name| name == "es") {
            library.clips.iter_mut().flat_map(|c| &mut c.lines).for_each(|line| line.spoken = None);
        }
        let pairs = names.iter().flat_map(|text| text.lines()).filter(|line| !line.starts_with('#'));
        let names = pairs.filter_map(|line| line.split_once('\t'));
        let names = names.map(|(ours, theirs)| (ours.trim().to_owned(), crate::clips::plain(theirs)));
        let names = names.filter(|(_, theirs)| !theirs.is_empty()).collect();
        let menu = menu.map_or_else(Texts::default, |text| Texts::read(&text));
        (Self { library, talk, names, menu }, notes)
    }

    /// What to call somebody whose name is one of ours.
    pub fn name(&self, name: &str) -> String {
        self.names.iter().find(|(ours, _)| ours == name).map_or(name, |(_, theirs)| theirs).to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::talk::{Book, RADIO};

    #[test]
    fn knows_the_language_by_number_and_by_name() {
        // The hash that a Russian game gives.
        assert_eq!(of_the_game(0xcf07_9985), Some("ru"));
        for (name, language) in [("en", "en"), ("es", "es"), ("es-mx", "es-419"), ("pt", "pt"), ("zh-tw", "zh-hant")] {
            assert_eq!(of_the_game(joaat(name)), Some(language), "{name}");
        }
        assert_eq!((of_the_game(7), of_the_game(13), of_the_game(joaat("xx"))), (Some("ru"), None, None));
        for (name, language) in [
            ("en-US", "en"),
            ("es-ES", "es"),
            ("es-MX", "es-419"),
            ("es", "es"),
            ("ru-RU", "ru"),
            ("ru_ru", "ru"),
            ("pt-BR", "pt"),
            ("zh-CN", "zh-hans"),
            ("zh-Hant-HK", "zh-hant"),
            ("nl-NL", "en"),
            ("", "en"),
        ] {
            assert_eq!(of_a_locale(name), language, "{name}");
        }
        assert!(CHOICES[2..].iter().all(|(code, _)| OF_THE_GAME.contains(code)));
    }

    fn shipped() -> Words {
        let text = |name: &str| String::from_utf8(crate::shipped(name)).unwrap();
        let mut library = Library::read(&crate::shipped("fingerprints.bin"), &text("subtitles.txt")).unwrap();
        library.add_videos(&text("tv.txt")).unwrap();
        library.add_spoken(&text("spoken.txt")).unwrap();
        let police = Book::read("police", &crate::shipped("police.bin"), text("police.txt")).unwrap();
        Words::english(library, Talk { street: Book::default(), police })
    }

    /// A translation says as much as the English does, at the same time, and
    /// each line still fits into the game's box.
    #[test]
    fn the_translations_fit() {
        let english = shipped();
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let folders: Vec<_> = CHOICES[2..].iter().filter_map(|(code, _)| Words::folder(&data, code)).collect();
        assert!(!folders.is_empty());
        for folder in folders {
            let (words, notes) = english.translated(&folder);
            assert!(notes.iter().all(|note| note == "there is no street.txt yet"), "{folder:?}: {notes:?}");
            assert_eq!(words.library.fingerprints(), english.library.fingerprints());
            let mut same = 0;
            for (a, b) in english.library.clips.iter().zip(&words.library.clips) {
                let times = |clip: &crate::clips::Clip| clip.lines.iter().map(|l| (l.start, l.end)).collect::<Vec<_>>();
                assert_eq!((a.number, a.kind, a.packets, times(a)), (b.number, b.kind, b.packets, times(b)));
                same += a.lines.iter().zip(&b.lines).filter(|(a, b)| a.text == b.text).count();
                for line in &b.lines {
                    let who = line.who.map_or(0, |who| b.cast[usize::from(who)].0.len());
                    assert!(who + line.text.len() < 440, "clip {}: {}", b.number, line.text);
                }
            }
            let all: usize = words.library.clips.iter().map(|c| c.lines.len()).sum();
            // What is said in Spanish has its translation, but in Spanish, where it needs none.
            let spoken = words.library.clips.iter().flat_map(|c| &c.lines).filter(|l| l.spoken.is_some()).count();
            assert_eq!(spoken > 1600, !folder.ends_with("es"), "{folder:?}: {spoken}");
            // Songs stay as they're sung, and some stations speak Spanish anyway.
            assert!(same * 15 < all, "{same} of {all} lines are still in English");
            assert_ne!(words.name("Officer"), "Officer");
            assert_ne!(words.name("News"), "News");
            let labels = |words: &Words| words.library.clips.iter().map(|c| c.label()).collect::<Vec<_>>();
            assert!(labels(&words) == labels(&english), "{folder:?}");
            assert_eq!((words.name("Robyn"), english.name("Man")), ("Robyn".into(), "Man".into()));
        }
    }

    #[test]
    fn notes_fit_their_place() {
        for (code, _) in CHOICES {
            let [one, two] = subtitles_are_off(code).map(str::to_owned);
            for line in [one, two, it_runs(code, "1.10.12"), there_is_a_new_one(code, "1.10.12")] {
                assert!(line.chars().count() <= 57, "{code}: {line}");
            }
        }
        assert_ne!(subtitles_are_off("es-419"), subtitles_are_off("en"));
    }

    #[test]
    fn what_is_missing_stays_in_english() {
        use crate::clips::tests::fingerprints;
        let text = "@7\ttalk\tradio_wktt\t600\t\tAda=1\tA\n0\t900\tAda\tHi.\n@8\ttalk\tradio_wktt\t300\t\t\tB\n0\t900\t\tHo.\n";
        let library = Library::read(&fingerprints(&[(7, 600), (8, 300)]), text).unwrap();
        let police = crate::talk::tests::book(&[(80, 3, 6, 1, 40), (81, 3, 6, 2, 40)], "1\tCopy.\n2\tHold.\n");
        let english = Words::english(library, Talk { street: Book::default(), police });
        let dir = std::env::temp_dir().join(format!("subtitlesplus-language-{}", std::process::id()));
        let es = dir.join("es");
        std::fs::create_dir_all(&es).unwrap();
        assert_eq!(Words::folder(&dir, "es-419"), Some(es.clone()));
        assert_eq!(Words::folder(&dir, "ru"), None);
        let clip =
            |length: u32| format!("@7\ttalk\t*\t{length}\t\tEva=1\tZ\n0\t500\tEva\tHola.\n500\t900\tEva\tBien.\n");
        std::fs::write(es.join("subtitles.txt"), clip(600)).unwrap();
        std::fs::write(es.join("police.txt"), "2\tQuieto.\n1\t\n").unwrap();
        std::fs::write(es.join("names.txt"), "# Names\nMan\tHombre\nWoman\t\n").unwrap();
        let (words, notes) = english.translated(&es);
        assert_eq!(notes, ["there is no tv.txt yet", "there is no street.txt yet", "there is no menu.txt yet"]);
        let clips = &words.library.clips;
        let lines = |n: usize| clips[n].lines.iter().map(|l| &l.text[..]).collect::<Vec<_>>();
        assert_eq!((lines(0), lines(1)), (vec!["Hola.", "Bien."], vec!["Ho."]));
        // The rest of the clip is as it was.
        assert_eq!((&clips[0].cast[0].0[..], &clips[0].title[..], clips[0].stations.len()), ("Eva", "A", 1));
        assert_eq!(
            (words.talk.text(RADIO)[0].1.as_str(), words.talk.text(RADIO | 1)[0].1.as_str()),
            ("Copy.", "Quieto.")
        );
        assert_eq!((words.name("Man"), words.name("Woman")), ("Hombre".into(), "Woman".into()));
        assert_eq!(english.library.clips[0].lines[0].text, "Hi.");
        // A file for another version doesn't count, nor does a broken one.
        std::fs::write(es.join("subtitles.txt"), clip(601)).unwrap();
        std::fs::write(es.join("police.txt"), "x\tHola\n").unwrap();
        std::fs::write(es.join("tv.txt"), b"\xe8").unwrap();
        let (words, notes) = english.translated(&es);
        assert_eq!(words.library.clips[0].lines[0].text, "Hi.");
        assert_eq!(notes.len(), 5, "{notes:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
