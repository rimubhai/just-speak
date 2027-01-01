//! The languages, and the files that hold them. Some files hold more than one.

/// What comes down: `name`.gz of this size in bytes, and its SHA-256.
#[derive(Debug, PartialEq)]
pub struct File {
    pub name: &'static str,
    pub size: u64,
    pub sum: &'static str,
}

#[derive(Debug, PartialEq)]
pub struct Language {
    /// As the model names it.
    pub code: &'static str,
    pub name: &'static str,
    /// Its name in the language itself.
    pub own: &'static str,
    file: usize,
}

/// What finding out the language needs, by the same kind of name.
pub const AUTO: &str = "auto";

/// Where the files are, at one lasting version.
pub const FROM: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models";

/// Tells speech from quiet. Every language needs it.
pub const QUIET: File = File {
    name: "silero_vad.onnx",
    size: 1936861,
    sum: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
};
/// Tells languages apart.
pub const WHICH: File = File {
    name: "tinylid.bin",
    size: 3877996,
    sum: "40237963d6012b31ac8a62a3efe887f0a1a1a07ed6dd99bf0b3e48b739029876",
};

#[rustfmt::skip]
pub const FILES: [File; 37] = [
    File { name: "en-ru-uk.tzf", size: 33400935, sum: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53" },
    File { name: "bn.tzf", size: 35834382, sum: "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791" },
    File { name: "nl-sv-no-da-is-af.tzf", size: 38278216, sum: "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234" },
    File { name: "ro-sq.tzf", size: 36809390, sum: "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91" },
    File { name: "am.tzf", size: 36730123, sum: "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827" },
    File { name: "ar.tzf", size: 31288180, sum: "ab77dcb6a17fd2b4b0d0ecf1534f6b1147ab28dbabcd6e5a4c4340bdd5eeb4e3" },
    File { name: "ka-hy.tzf", size: 36813389, sum: "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b" },
    File { name: "gu-bn-pa-si-or-as.tzf", size: 38290793, sum: "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d" },
    File { name: "tr-az.tzf", size: 31313496, sum: "8c24de3262e4615cb0734a32be7ebf9e48eaddf60d9a9bfd4f95d16bb0691a78" },
    File { name: "tt-ba.tzf", size: 37754681, sum: "3417ec872ce7cd9fff0935534a01d788d05b66d5c3e1b6c84f2b46d020442052" },
    File { name: "be.tzf", size: 36771925, sum: "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744" },
    File { name: "bg-sr-hr-bs-sl-mk.tzf", size: 36792910, sum: "5a0818f88129b4ca15a6e5684901329a056661d9b8b8025d69ac8bb242d9d189" },
    File { name: "my.tzf", size: 35838550, sum: "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce" },
    File { name: "yue.tzf", size: 39728127, sum: "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e" },
    File { name: "zh.tzf", size: 37248428, sum: "533cd1ccf30fc6f4e0308dfa81f80f0323bacc51a927c1850a24e7a8e176bb59" },
    File { name: "pl-cs-sk.tzf", size: 31813763, sum: "66ecf9a7b787e9dc77e8b1eb56357e38f309101ea8c531825b34961f8da891fd" },
    File { name: "hu-fi-et.tzf", size: 37774766, sum: "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353" },
    File { name: "fr-de.tzf", size: 32274593, sum: "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226" },
    File { name: "el.tzf", size: 35845004, sum: "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361" },
    File { name: "he.tzf", size: 37799563, sum: "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365" },
    File { name: "hi-mr-ur.tzf", size: 31845582, sum: "e3e961db0dfb0fc7508b70015280a1e7aae97d5a458840ca08b7d475e59a94ed" },
    File { name: "id-ms.tzf", size: 31307736, sum: "5f4dc3a9a59b4ffbac3dfcef3cbd487c1859cb3967f38c1400e7a85230ae7eac" },
    File { name: "en-es-it-pt.tzf", size: 32201841, sum: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20" },
    File { name: "ja.tzf", size: 38764152, sum: "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7" },
    File { name: "ta-te-kn-ml.tzf", size: 38749394, sum: "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853" },
    File { name: "kk-ky.tzf", size: 37766858, sum: "9af0bc3bb49824d7c5e02a9f81118b19d5d8984af75479a8ab18e8e0ccc7bd12" },
    File { name: "en-km.tzf", size: 30127841, sum: "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590" },
    File { name: "ko.tzf", size: 37771646, sum: "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0" },
    File { name: "ku.tzf", size: 36787158, sum: "142e1985f19571e75761fecd7d40d27d67f6c21090e4245cdebbb28205b08ae8" },
    File { name: "th-lo.tzf", size: 36804870, sum: "0293cfe94a3a344c308365e348570427d6436f7bcc737da961d69eedc4c2b7d8" },
    File { name: "lt-lv.tzf", size: 36807639, sum: "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991" },
    File { name: "mn.tzf", size: 36715471, sum: "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295" },
    File { name: "fa.tzf", size: 35815690, sum: "88dce8f9af55e337f325834222808017fe5764a35e5a8ac52375b4779808e71f" },
    File { name: "tg.tzf", size: 36742394, sum: "362f72d70df36b7c7dfeb78b440165d2c3035468dcb39eed0997aa371ebe2f69" },
    File { name: "tk.tzf", size: 36778359, sum: "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967" },
    File { name: "uz.tzf", size: 34192838, sum: "28593eb4d94907077162a508c3953913e25ee1ae7e1c49888812e86e4a955546" },
    File { name: "vi.tzf", size: 36794068, sum: "57435cb0ccc03aabd571b15fe550dcb5474f7abc75d4e7f541aaa7d5cf6d25fe" },
];

#[rustfmt::skip]
pub const ALL: [Language; 78] = [
    l("en", "English", "English", 0),
    l("bn", "Bengali", "বাংলা", 1),
    l("af", "Afrikaans", "Afrikaans", 2),
    l("sq", "Albanian", "Shqip", 3),
    l("am", "Amharic", "አማርኛ", 4),
    l("ar", "Arabic", "العربية", 5),
    l("hy", "Armenian", "Հայերեն", 6),
    l("as", "Assamese", "অসমীয়া", 7),
    l("az", "Azerbaijani", "Azərbaycanca", 8),
    l("ba", "Bashkir", "Башҡортса", 9),
    l("be", "Belarusian", "Беларуская", 10),
    l("bs", "Bosnian", "Bosanski", 11),
    l("bg", "Bulgarian", "Български", 11),
    l("my", "Burmese", "မြန်မာ", 12),
    l("yue", "Cantonese", "粵語", 13),
    l("zh-Hans", "Chinese (Simplified)", "简体中文", 14),
    l("zh-Hant", "Chinese (Traditional)", "繁體中文", 14),
    l("hr", "Croatian", "Hrvatski", 11),
    l("cs", "Czech", "Čeština", 15),
    l("da", "Danish", "Dansk", 2),
    l("nl", "Dutch", "Nederlands", 2),
    l("et", "Estonian", "Eesti", 16),
    l("fi", "Finnish", "Suomi", 16),
    l("fr", "French", "Français", 17),
    l("ka", "Georgian", "ქართული", 6),
    l("de", "German", "Deutsch", 17),
    l("el", "Greek", "Ελληνικά", 18),
    l("gu", "Gujarati", "ગુજરાતી", 7),
    l("he", "Hebrew", "עברית", 19),
    l("hi-Deva", "Hindi", "हिन्दी", 20),
    l("hu", "Hungarian", "Magyar", 16),
    l("is", "Icelandic", "Íslenska", 2),
    l("id", "Indonesian", "Bahasa Indonesia", 21),
    l("it", "Italian", "Italiano", 22),
    l("ja", "Japanese", "日本語", 23),
    l("kn", "Kannada", "ಕನ್ನಡ", 24),
    l("kk", "Kazakh", "Қазақша", 25),
    l("km", "Khmer", "ខ្មែរ", 26),
    l("ko", "Korean", "한국어", 27),
    l("ku-Kurmanji", "Kurdish (Kurmanji)", "Kurmancî", 28),
    l("ku-Sorani", "Kurdish (Sorani)", "سۆرانی", 28),
    l("ky", "Kyrgyz", "Кыргызча", 25),
    l("lo", "Lao", "ລາວ", 29),
    l("lv", "Latvian", "Latviešu", 30),
    l("lt", "Lithuanian", "Lietuvių", 30),
    l("mk", "Macedonian", "Македонски", 11),
    l("ms", "Malay", "Bahasa Melayu", 21),
    l("ml", "Malayalam", "മലയാളം", 24),
    l("mr-Deva", "Marathi", "मराठी", 20),
    l("mn", "Mongolian", "Монгол", 31),
    l("no-Bokmål", "Norwegian (Bokmål)", "Norsk bokmål", 2),
    l("no-Nynorsk", "Norwegian (Nynorsk)", "Norsk nynorsk", 2),
    l("or", "Odia", "ଓଡ଼ିଆ", 7),
    l("fa", "Persian", "فارسی", 32),
    l("pl", "Polish", "Polski", 15),
    l("pt", "Portuguese", "Português", 22),
    l("pa", "Punjabi", "ਪੰਜਾਬੀ", 7),
    l("ro", "Romanian", "Română", 3),
    l("ru", "Russian", "Русский", 0),
    l("sr", "Serbian (Cyrillic)", "Српски", 11),
    l("sr_latn", "Serbian (Latin)", "Srpski", 11),
    l("si", "Sinhala", "සිංහල", 7),
    l("sk", "Slovak", "Slovenčina", 15),
    l("sl", "Slovenian", "Slovenščina", 11),
    l("es", "Spanish", "Español", 22),
    l("sv", "Swedish", "Svenska", 2),
    l("tg", "Tajik", "Тоҷикӣ", 33),
    l("ta", "Tamil", "தமிழ்", 24),
    l("tt", "Tatar", "Татарча", 9),
    l("te", "Telugu", "తెలుగు", 24),
    l("th", "Thai", "ไทย", 29),
    l("tr", "Turkish", "Türkçe", 8),
    l("tk", "Turkmen", "Türkmençe", 34),
    l("uk", "Ukrainian", "Українська", 0),
    l("ur", "Urdu", "اردو", 20),
    l("uz-Latn", "Uzbek (Latin)", "Oʻzbekcha", 35),
    l("uz-Cyrl", "Uzbek (Cyrillic)", "Ўзбекча", 35),
    l("vi", "Vietnamese", "Tiếng Việt", 36),
];

const fn l(code: &'static str, name: &'static str, own: &'static str, file: usize) -> Language {
    Language {
        code,
        name,
        own,
        file,
    }
}

impl Language {
    pub fn file(&self) -> &'static File {
        &FILES[self.file]
    }
}

pub fn find(code: &str) -> Option<&'static Language> {
    ALL.iter().find(|one| one.code == code)
}

/// All that has to be there to hear this language, or to find out which.
pub fn needs(code: &str) -> Vec<&'static File> {
    match find(code) {
        Some(one) => vec![&QUIET, one.file()],
        None => vec![&QUIET, &WHICH],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_language_is_there_once_and_has_its_file() {
        for (i, one) in ALL.iter().enumerate() {
            assert_eq!(ALL.iter().position(|other| other.code == one.code), Some(i));
            // The file's name lists what is in it.
            let base = one.code.split(['-', '_']).next().unwrap();
            let name = one.file().name.trim_end_matches(".tzf");
            assert!(name.split('-').any(|part| part == base), "{base} in {name}");
        }
        assert!(FILES.iter().all(|file| file.sum.len() == 64));
    }
}
