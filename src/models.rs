use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};

const URL: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models";

/// A file that setup gets. The hash is that of the download, `<name>.gz`.
#[derive(Debug, PartialEq)]
pub struct Asset {
    pub name: &'static str,
    sha256: &'static str,
}

#[derive(Debug, PartialEq)]
pub struct Model {
    pub file: Asset,
    /// In the model's own order.
    langs: &'static [&'static str],
}

const fn model(name: &'static str, sha256: &'static str, langs: &'static [&'static str]) -> Model {
    Model {
        file: Asset { name, sha256 },
        langs,
    }
}

pub static VOICE_DETECTION: Asset = Asset {
    name: "silero_vad.onnx",
    sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
};

pub static DETECTOR: Asset = Asset {
    name: "tinylid.bin",
    sha256: "3c5a84e8ef21c8245f07a9fe1f3ea2c0bf1366b2a2db7ecc26668d491ecf8e79",
};

/// In order of preference.
#[rustfmt::skip]
static CATALOGUE: &[Model] = &[
    model("en-ru-uk.tzf", "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53", &["en", "ru", "uk"]),
    model("en-es-it-pt.tzf", "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20", &["en", "es", "it", "pt"]),
    model("bn.tzf", "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791", &["bn"]),
    model("am.tzf", "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827", &["am"]),
    model("ar.tzf", "5fe1ead077de58c3ad899b9ca8f25bf64797872ca8f8a380d41a8ed927e8cbb4", &["ar", "ar-EG", "ar-Levantine", "ar-Gulf", "ar-IQ", "ar-MA", "ar-DZ", "ar-TN", "ar-LY", "ar-SD", "ar-YE", "ar-MR"]),
    model("be.tzf", "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744", &["be"]),
    model("bg-sr-hr-bs-sl-mk.tzf", "633afa5ce0d5f8395bf340c40d74135e8c688e9039d7a29b2f3793ceb1fe55a9", &["bg", "sr", "sr_latn", "hr", "bs", "sl", "mk"]),
    model("el.tzf", "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361", &["el"]),
    model("en-km.tzf", "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590", &["en", "km"]),
    model("fa.tzf", "aaec798b1752cac92070a21f76ade1eb5773d118990345006f92891978a81514", &["fa"]),
    model("fr-de.tzf", "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226", &["fr", "de"]),
    model("gu-bn-pa-si-or-as.tzf", "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d", &["gu", "bn", "pa", "si", "or", "as"]),
    model("he.tzf", "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365", &["he"]),
    model("hi-mr-ur.tzf", "5f537351717b1770462a9d5b5c073e02a8f861b7610afcf517f7b7127cff3840", &["hi", "hi-Deva", "mr", "mr-Deva", "ur"]),
    model("hu-fi-et.tzf", "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353", &["hu", "fi", "et"]),
    model("id-ms.tzf", "6182c427226c7ac59e92690fb86cde8414eba8ecb41af1d048bfb19d0e552756", &["id", "ms"]),
    model("ja.tzf", "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7", &["ja", "ja-Hira", "ja-Kana"]),
    model("ka-hy.tzf", "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b", &["ka", "hy"]),
    model("kk-ky.tzf", "8cebf29c2f128fbbeed46a93681f47303dc80d0418a723671ba56fe2c2da1f06", &["kk", "ky"]),
    model("ko.tzf", "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0", &["ko"]),
    model("ku.tzf", "9036cad19914bbdef6e57e75632c397bfea8a38fa2c247ac07098deb73e4b04a", &["ku-Kurmanji", "ku-Sorani"]),
    model("lt-lv.tzf", "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991", &["lt", "lv"]),
    model("mn.tzf", "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295", &["mn"]),
    model("my.tzf", "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce", &["my"]),
    model("nl-sv-no-da-is-af.tzf", "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234", &["nl", "sv", "no-Bokmål", "no-Nynorsk", "da", "is", "af"]),
    model("pl-cs-sk.tzf", "571550b959e5214de3d8426db75cf108eda63bb532795200c32f0838fbb91849", &["pl", "cs", "sk"]),
    model("ro-sq.tzf", "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91", &["ro", "sq"]),
    model("ta-te-kn-ml.tzf", "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853", &["ta", "te", "kn", "ml"]),
    model("tg.tzf", "33eaf337b15c98673606e8865be06aa5847c329aed16fd623ac80cdf46592785", &["tg"]),
    model("th-lo.tzf", "eb8454822468b5d6b84846cd51ad92b1714278d435cefb818f8b43de68916e5c", &["th", "lo"]),
    model("tk.tzf", "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967", &["tk"]),
    model("tr-az.tzf", "84120b4649fa4d0d44888ef149d03cac9e4cdfd895d3dd17739f07cc63c85f67", &["tr", "az"]),
    model("tt-ba.tzf", "ef115fb5378a2dfed47504c39383fb64a57561fdc417044e1732a2959b7feb7c", &["tt", "ba"]),
    model("uz.tzf", "525696fb30a35ca5adb5615faec55553f451b9c2aa5401b33fa15bec2ae833b6", &["en", "uz-Latn", "uz-Latin-Russian", "uz-Cyrl"]),
    model("vi.tzf", "3181dd5e2382c447fb09e204b90dd43f5cf93d44dab32ee20bb2b162cee139bb", &["vi"]),
    model("yue.tzf", "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e", &["yue"]),
    model("zh.tzf", "5c381dab6ed388ac485c957835e3fe0d67edaebf00c98163b0666dabab478eea", &["zh-Hans", "zh-Hant"]),
];

impl Asset {
    pub fn path(&self, dir: &Path) -> PathBuf {
        dir.join(self.name)
    }
}

impl Model {
    /// The model's code for `lang`, found as tinyasr's `one_lang` finds it.
    fn code(&self, lang: &str) -> Option<&'static str> {
        let same = |a: &str, b: &str| {
            a.replace('_', "-")
                .eq_ignore_ascii_case(&b.replace('_', "-"))
        };
        let plain = |code: &str| same(code.split(['-', '_']).next().unwrap_or(code), lang);
        let mut codes = self.langs.iter().copied();
        codes
            .clone()
            .find(|c| same(c, lang))
            .or_else(|| codes.find(|c| plain(c)))
    }
}

/// Every language code, sorted.
pub fn codes() -> Vec<&'static str> {
    let mut codes: Vec<_> = CATALOGUE.iter().flat_map(|m| m.langs).copied().collect();
    codes.sort_unstable();
    codes.dedup();
    codes
}

/// Where the models are.
pub fn dir() -> Result<PathBuf, String> {
    let var = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(dir) = var("TINYASR_MIC_HOME") {
        return Ok(dir);
    }
    let home = |rest| std::env::home_dir().map(|h| h.join(rest));
    let data = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        home("Library/Application Support")
    } else {
        // The XDG specification says to ignore a relative path.
        var("XDG_DATA_HOME")
            .filter(|d| d.is_absolute())
            .or_else(|| home(".local/share"))
    };
    Ok(data
        .ok_or("no home directory: set TINYASR_MIC_HOME to a directory for the models")?
        .join("tinyasr-mic"))
}

fn models_of(lang: &str) -> Result<Vec<(&'static str, &'static Model)>, String> {
    let found: Vec<_> = CATALOGUE
        .iter()
        .filter_map(|m| Some((m.code(lang)?, m)))
        .collect();
    if found.is_empty() {
        return Err(format!("unknown language {lang:?}: see tinyasr-mic --help"));
    }
    Ok(found)
}

/// What setup must get for `langs`. The models come last: one that is there has what it needs.
pub fn for_setup(langs: &[String]) -> Result<Vec<&'static Asset>, String> {
    let mut files = vec![&VOICE_DETECTION, &DETECTOR];
    for lang in langs {
        let file = &models_of(lang)?[0].1.file;
        if !files.contains(&file) {
            files.push(file);
        }
    }
    Ok(files)
}

/// The candidate languages of a dictation, each with its model.
pub fn for_dictation(
    langs: &[String],
    dir: &Path,
) -> Result<Vec<(&'static str, &'static Model)>, String> {
    let installed = |m: &Model| m.file.path(dir).is_file();
    let mut candidates: Vec<(&str, &Model)> = Vec::new();
    let mut add = |code, model| {
        if !candidates.iter().any(|(c, _)| *c == code) {
            candidates.push((code, model));
        }
    };
    if langs.is_empty() {
        for model in CATALOGUE.iter().filter(|m| installed(m)) {
            model.langs.iter().for_each(|code| add(code, model));
        }
        if candidates.is_empty() {
            return Err("no model installed: run tinyasr-mic setup en".into());
        }
    } else {
        // An unknown language is reported before a missing model.
        let found = langs
            .iter()
            .map(|l| models_of(l))
            .collect::<Result<Vec<_>, _>>()?;
        for (lang, models) in langs.iter().zip(found) {
            let (code, model) = models
                .into_iter()
                .find(|(_, m)| installed(m))
                .ok_or(format!("no model for {lang}: run tinyasr-mic setup {lang}"))?;
            add(code, model);
        }
    }
    for file in [&VOICE_DETECTION, &DETECTOR] {
        if !file.path(dir).is_file() {
            let lang = langs.first().map_or(candidates[0].0, String::as_str);
            return Err(format!(
                "{} is missing: run tinyasr-mic setup {lang}",
                file.name
            ));
        }
    }
    Ok(candidates)
}

pub fn download(file: &Asset, dir: &Path, progress: impl FnMut(u64)) -> Result<(), String> {
    let url = format!("{URL}/{}.gz", file.name);
    let gz = fetch(&url, Duration::from_secs(30), progress).map_err(|e| {
        format!(
            "cannot download {}: {e}. Check the network and run the setup again",
            file.name
        )
    })?;
    install(file, &gz, dir)
}

/// Tries 3 times, each from the start. `timeout` is for the connection and for each read.
fn fetch(
    url: &str,
    timeout: Duration,
    mut progress: impl FnMut(u64),
) -> Result<Vec<u8>, ureq::Error> {
    let mut attempt = || {
        let mut response = ureq::get(url)
            .config()
            .timeout_connect(Some(timeout))
            .timeout_per_read(Some(timeout))
            .build()
            .call()?;
        let size = response.body().content_length();
        let mut body = response.body_mut().as_reader();
        let mut data = Vec::new();
        while (&mut body).take(1 << 20).read_to_end(&mut data)? > 0 {
            if let Some(size @ 1..) = size {
                progress(data.len() as u64 * 100 / size);
            }
        }
        Ok(data)
    };
    let mut tries = 1;
    loop {
        match attempt() {
            Err(e) if tries < 3 && !matches!(e, ureq::Error::StatusCode(_)) => tries += 1,
            result => return result,
        }
    }
}

/// The file appears under its name only when it is whole.
fn install(file: &Asset, gz: &[u8], dir: &Path) -> Result<(), String> {
    let hash: String = Sha256::digest(gz)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if hash != file.sha256 {
        return Err(format!(
            "the download of {} is damaged: run the setup again",
            file.name
        ));
    }
    // The process id keeps two setups at the same time apart.
    let part = dir.join(format!("{}.{}.part", file.name, std::process::id()));
    let write = || -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let mut out = File::create(&part)?;
        io::copy(&mut GzDecoder::new(gz), &mut out)?;
        out.sync_all()?;
        fs::rename(&part, file.path(dir))
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("cannot write {} in {}: {e}", file.name, dir.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn strings(langs: &[&str]) -> Vec<String> {
        langs.iter().map(|l| l.to_string()).collect()
    }

    /// An empty directory of its own for each test.
    fn empty_dir(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tinyasr-mic-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn matches_codes() {
        for (lang, code, name) in [
            ("en", "en", "en-ru-uk.tzf"),
            ("IT", "it", "en-es-it-pt.tzf"),
            ("zh", "zh-Hans", "zh.tzf"),
            ("ZH_hant", "zh-Hant", "zh.tzf"),
            ("no", "no-Bokmål", "nl-sv-no-da-is-af.tzf"),
            ("sr-Latn", "sr_latn", "bg-sr-hr-bs-sl-mk.tzf"),
            ("ar", "ar", "ar.tzf"),
        ] {
            let (found, model) = models_of(lang).unwrap()[0];
            assert_eq!((found, model.file.name), (code, name), "{lang}");
        }
        for lang in ["", "xx", "e", "en-GB", "en,it", "Latn"] {
            let error = models_of(lang).unwrap_err();
            assert!(error.starts_with("unknown language"), "{error}");
        }
    }

    #[test]
    fn setup_files() {
        let names = |langs| {
            let files = for_setup(&strings(langs))?;
            Ok(files.iter().map(|f| f.name).collect::<Vec<_>>())
        };
        assert_eq!(
            names(&["en", "it", "ru"]),
            Ok(vec![
                "silero_vad.onnx",
                "tinylid.bin",
                "en-ru-uk.tzf",
                "en-es-it-pt.tzf"
            ])
        );
        assert_eq!(
            names(&["en", "xx"]),
            Err("unknown language \"xx\": see tinyasr-mic --help".to_string())
        );
    }

    #[test]
    fn chooses_models() {
        let dir = empty_dir("choose");
        let choose = |langs| {
            let found = for_dictation(&strings(langs), &dir)?;
            Ok(found.iter().map(|(c, m)| (*c, m.file.name)).collect())
        };
        let error = |e: &str| Err::<Vec<_>, _>(e.to_string());
        let (first, second) = ("en-ru-uk.tzf", "en-es-it-pt.tzf");

        assert_eq!(
            choose(&[]),
            error("no model installed: run tinyasr-mic setup en")
        );
        assert_eq!(
            choose(&["it"]),
            error("no model for it: run tinyasr-mic setup it")
        );
        assert_eq!(
            choose(&["it", "xx"]),
            error("unknown language \"xx\": see tinyasr-mic --help")
        );

        fs::write(dir.join(second), "").unwrap();
        for name in ["silero_vad.onnx", "tinylid.bin"] {
            for (langs, lang) in [(&["it"][..], "it"), (&[], "en")] {
                assert_eq!(
                    choose(langs),
                    error(&format!("{name} is missing: run tinyasr-mic setup {lang}"))
                );
            }
            fs::write(dir.join(name), "").unwrap();
        }
        assert_eq!(
            choose(&["en", "IT", "it"]),
            Ok(vec![("en", second), ("it", second)])
        );
        fs::write(dir.join(first), "").unwrap();
        assert_eq!(choose(&["en"]), Ok(vec![("en", first)]));
        assert_eq!(
            choose(&[]),
            Ok(vec![
                ("en", first),
                ("ru", first),
                ("uk", first),
                ("es", second),
                ("it", second),
                ("pt", second)
            ])
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn installs_only_the_right_file() {
        let dir = empty_dir("install");
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), Default::default());
        gz.write_all(b"hello").unwrap();
        let gz = gz.finish().unwrap();
        let hash: String = Sha256::digest(&gz)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let right = Asset {
            name: "file",
            sha256: hash.leak(),
        };

        assert!(install(&right, &gz[1..], &dir).is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);

        install(&right, &gz, &dir).unwrap();
        assert_eq!(fs::read(dir.join("file")).unwrap(), b"hello");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Fetches from a local server that gives one of `replies` to each connection, then closes it,
    /// or keeps it open if the reply is empty. Also returns how many connections came.
    fn fetch_from(replies: &'static [&'static str]) -> (Result<Vec<u8>, ureq::Error>, usize) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", server.local_addr().unwrap());
        let count = Arc::new(AtomicUsize::new(0));
        let served = count.clone();
        std::thread::spawn(move || {
            let mut open = Vec::new();
            for reply in replies {
                let (mut client, _) = server.accept().unwrap();
                served.fetch_add(1, Ordering::SeqCst);
                let _ = client.read(&mut [0; 4096]);
                let _ = client.write_all(reply.as_bytes());
                if reply.is_empty() {
                    open.push(client);
                }
            }
            // Keeps the silent connections open until the test ends.
            std::thread::park();
        });
        let result = fetch(&url, Duration::from_millis(200), |_| ());
        (result, count.load(Ordering::SeqCst))
    }

    #[test]
    fn retries_a_failed_download() {
        const WHOLE: &str = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello";
        const CUT: &str = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhe";
        const MISSING: &str = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
        const SILENT: &str = "";

        let (result, connections) = fetch_from(&[CUT, SILENT, WHOLE]);
        assert_eq!((result.unwrap(), connections), (b"hello".to_vec(), 3));

        let (result, connections) = fetch_from(&[CUT, CUT, CUT, WHOLE]);
        assert!(result.is_err());
        assert_eq!(connections, 3);

        let (result, connections) = fetch_from(&[MISSING, WHOLE]);
        assert!(matches!(result, Err(ureq::Error::StatusCode(404))));
        assert_eq!(connections, 1);
    }
}
